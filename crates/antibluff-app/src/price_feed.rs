//! Live model prices, tracked from the public pricepertoken.com cache
//! ([`antibluff_ipc::PRICE_FEED_URL`]).
//!
//! The cadence mirrors the update check's: a refresh runs at every open and
//! once inside the daily audit's headless run, and the guard is the snapshot's
//! own age — anything younger than [`MAX_AGE_HOURS`] is not refetched. The
//! snapshot lands in `~/.antibluff/prices-cache.json` (temp file, then rename,
//! the rule `state.json` writes follow), and the app reads it at startup, so
//! an offline Mac still prices at the last tracked numbers: cost is never
//! stored, dollars are recomputed at read time, and a stale price only makes
//! the estimate coarser, never silently exact — the Usage card keeps marking
//! every not-yours price ≈.
//!
//! Nothing here can fail a scan: a fetch that fails (offline, the feed down,
//! a shape that changed) leaves the cached snapshot in place and a line in the
//! log.

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

use antibluff_ipc::{APP_NAME_SLUG, LivePrices, PRICE_FEED_URL, antibluff_home_dir};

use crate::state::SharedAppState;

/// How old a cached snapshot may be before a refresh is owed. Prices move
/// about as often as releases do, so the same once-a-day rhythm suffices.
const MAX_AGE_HOURS: i64 = 24;

/// The disk cache: the feed's rows beside the moment they were fetched.
#[derive(Serialize, Deserialize)]
struct PriceCache {
    /// RFC 3339 fetch time of the snapshot.
    fetched_at: String,
    /// The feed's rows, exactly as fetched, for the next load to re-parse.
    feed: serde_json::Value,
}

/// `~/.antibluff/prices-cache.json`.
fn cache_path() -> PathBuf {
    antibluff_home_dir().join("prices-cache.json")
}

/// Read the cached snapshot, when one exists and still parses.
pub fn load_cached() -> Option<LivePrices> {
    load_cached_at(&cache_path())
}

/// The same, at an explicit path, so the tests can round-trip a throwaway file.
fn load_cached_at(path: &Path) -> Option<LivePrices> {
    let text = std::fs::read_to_string(path).ok()?;
    let cache: PriceCache = serde_json::from_str(&text).ok()?;
    let rows = match cache.feed {
        serde_json::Value::Object(rows) => rows,
        _ => return None,
    };
    Some(LivePrices::from_rows(cache.fetched_at, rows))
}

/// Write the cache atomically — temp file, then rename — the rule `state.json`
/// writes follow, at an explicit path for the tests.
fn store_at(path: &Path, cache: &PriceCache) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(cache)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// True when a refresh is owed: nothing cached, the cached snapshot older
/// than [`MAX_AGE_HOURS`], or a timestamp that does not parse (refetched
/// rather than trusted).
fn snapshot_stale(fetched_at: Option<&str>, now: DateTime<Utc>) -> bool {
    let Some(fetched_at) = fetched_at else {
        return true;
    };
    match DateTime::parse_from_rfc3339(fetched_at) {
        Ok(at) => {
            now.signed_duration_since(at.with_timezone(&Utc))
                .num_hours()
                >= MAX_AGE_HOURS
        }
        Err(_) => true,
    }
}

/// Fetch the feed once, cache the snapshot, and return it parsed. A snapshot
/// that prices nothing is returned but not cached — an empty feed is more
/// likely a shape change than a market collapse, and the next refresh
/// retries rather than pinning it for a day.
pub fn fetch_and_cache(now: DateTime<Utc>) -> Result<LivePrices> {
    let body = fetch_feed_body()?;
    let rows: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&body).context("pricepertoken.com sent an unexpected shape")?;
    let fetched_at = now.to_rfc3339();
    let prices = LivePrices::from_rows(fetched_at.clone(), rows.clone());
    if !prices.is_empty() {
        store_at(
            &cache_path(),
            &PriceCache {
                fetched_at,
                feed: serde_json::Value::Object(rows),
            },
        )?;
    }
    Ok(prices)
}

/// One blocking GET of the feed, off any UI thread.
fn fetch_feed_body() -> Result<String> {
    let client = Client::builder()
        .user_agent(format!("{APP_NAME_SLUG}-app"))
        .timeout(Duration::from_secs(30))
        .build()
        .context("Failed to build the price-feed client")?;
    let response = client
        .get(PRICE_FEED_URL)
        .send()
        .context("pricepertoken.com is unreachable")?;
    let response = response
        .error_for_status()
        .context("pricepertoken.com refused the request")?;
    response.text().context("The price feed was unreadable")
}

/// The open-time refresh: the state hub already holds the cached snapshot
/// (loaded at startup, and a stale one still approximates until the network
/// answers), so only a fetch is owed — at most once per day, judged by the
/// snapshot's own age. A failure keeps the cache; only the log knows.
pub fn spawn_startup_refresh(state: SharedAppState) {
    std::thread::spawn(move || {
        let cached_at = {
            let Ok(guard) = state.lock() else {
                return;
            };
            guard
                .live_prices
                .as_ref()
                .map(|prices| prices.fetched_at.clone())
        };
        if !snapshot_stale(cached_at.as_deref(), Utc::now()) {
            return;
        }
        match fetch_and_cache(Utc::now()) {
            Ok(prices) => {
                if let Ok(mut guard) = state.lock() {
                    guard.live_prices = Some(prices);
                }
            }
            Err(err) => tracing::debug!("the price refresh was skipped: {err:#}"),
        }
    });
}

/// The daily audit's once-a-day refresh, so a Mac that is always closed at
/// open time still keeps the cache young; the next open reads it. A failure
/// is the caller's to log — the audit itself must not fail for it.
pub fn refresh_for_scheduled_audit() -> Result<()> {
    let cached_at = load_cached().map(|prices| prices.fetched_at);
    if !snapshot_stale(cached_at.as_deref(), Utc::now()) {
        return Ok(());
    }
    fetch_and_cache(Utc::now()).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    /// A feed body small enough to round-trip through the cache file.
    const BODY: &str = r#"{"openai-gpt-4o-mini": [
        {"provider_name": "OpenAI", "provider_slug": "openai",
         "input_price_per_1m": 0.15, "output_price_per_1m": 0.6}
    ]}"#;

    /// A fixed moment on 2026-11-27 10:00 UTC.
    fn at(day: u32, hour: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, day, hour, 0, 0)
            .single()
            .unwrap()
    }

    #[test]
    fn a_fresh_snapshot_is_not_owed_a_refetch() {
        let now = at(27, 10);
        assert!(snapshot_stale(None, now));
        assert!(snapshot_stale(Some("not-a-time"), now));
        assert!(snapshot_stale(Some("2026-11-26T09:00:00Z"), now));
        // 24h exactly is stale; an hour short of it is not.
        assert!(snapshot_stale(Some("2026-11-26T10:00:00Z"), now));
        assert!(!snapshot_stale(Some("2026-11-26T11:00:01Z"), now));
        assert!(!snapshot_stale(Some("2026-11-27T09:59:00Z"), now));
    }

    #[test]
    fn the_cache_round_trips_through_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prices-cache.json");
        assert!(load_cached_at(&path).is_none(), "nothing cached yet");

        let now = at(27, 10);
        let rows: serde_json::Map<String, serde_json::Value> = serde_json::from_str(BODY).unwrap();
        let prices = LivePrices::from_rows(now.to_rfc3339(), rows.clone());
        store_at(
            &path,
            &PriceCache {
                fetched_at: now.to_rfc3339(),
                feed: serde_json::Value::Object(rows),
            },
        )
        .unwrap();

        let loaded = load_cached_at(&path).unwrap();
        assert_eq!(loaded, prices);
        let price = loaded.price("openai/gpt-4o-mini").unwrap();
        assert!((price.price_in - 0.15).abs() < 1e-12);
        assert_eq!(price.label, "OpenAI");
    }

    #[test]
    fn a_corrupt_cache_loads_as_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prices-cache.json");
        std::fs::write(&path, "{not json").unwrap();
        assert!(load_cached_at(&path).is_none());
        // A cache whose feed half is not an object is equally unusable.
        std::fs::write(
            &path,
            r#"{"fetched_at": "2026-11-27T10:00:00Z", "feed": [1, 2]}"#,
        )
        .unwrap();
        assert!(load_cached_at(&path).is_none());
    }
}
