//! Live prices tracked from the public `pricepertoken.com` cache.

use super::normalize::normalize;
use super::vendors::first_party;
use serde::Deserialize;

/// The public price feed the app tracks list prices from: one JSON object
/// mapping `vendor-model-slug` keys (`openai-gpt-4o-mini`) to every provider
/// currently serving that model, each with its own USD-per-1M price. The app
/// fetches it at most once a day and caches the snapshot on disk; this crate
/// only parses and matches it.
pub const PRICE_FEED_URL: &str = "https://pricepertoken.com/endpoints-cache.json";

/// One model's price as the feed resolves it, and where the number came from.
#[derive(Debug, Clone, PartialEq)]
pub struct LivePrice {
    /// USD per 1M prompt/input tokens.
    pub price_in: f64,
    /// USD per 1M completion/output tokens.
    pub price_out: f64,
    /// Short human name for the number's source, e.g. "OpenAI" or
    /// "cheapest of 5 providers".
    pub label: String,
    /// Where the number came from, the same shape the catalog's notes take,
    /// e.g. "pricepertoken.com 2026-11-27 · OpenAI".
    pub note: String,
}

/// A parsed snapshot of the price feed: one resolved price per model key.
///
/// The feed's keys are `vendor-model` slugs, so a key's model half is
/// whatever follows some dash — `meta-llama-llama-3.2-1b-instruct` splits into
/// vendor `meta-llama` and model `llama-3.2-1b-instruct`. Matching tries
/// every split; a key's model half qualifies when it is the configured name,
/// or a dash-boundary prefix of it (`gpt-4o-mini` never prices as `gpt-4o`),
/// and the longest qualifying half wins. Per key the vendor's own row is
/// preferred — a list price — with the cheapest complete row standing in when
/// the vendor itself is absent, an approximation the UI still marks ≈.
#[derive(Debug, Clone, PartialEq)]
pub struct LivePrices {
    /// RFC 3339 moment the snapshot was fetched; stamps the disk cache and
    /// the per-model notes.
    pub fetched_at: String,
    /// `(feed key, resolved price)` per model, sorted by key so equal-length
    /// matches resolve deterministically to the alphabetically first vendor.
    entries: Vec<(String, LivePrice)>,
}

/// One provider's row in the feed, deserialized leniently: the feed is a
/// third-party file, so unknown fields are ignored and a row that lists no
/// complete price is simply unusable, never fatal.
#[derive(Debug, Deserialize)]
struct FeedProviderDto {
    #[serde(default)]
    provider_name: String,
    #[serde(default)]
    provider_slug: String,
    input_price_per_1m: Option<f64>,
    output_price_per_1m: Option<f64>,
}

impl FeedProviderDto {
    /// The row lists both halves of a price, at plausible values.
    fn usable(&self) -> bool {
        [self.input_price_per_1m, self.output_price_per_1m]
            .into_iter()
            .all(|half| half.is_some_and(|price| price.is_finite() && price >= 0.0))
    }

    /// The row's two prices summed — the cheapest-row comparison.
    fn price_sum(&self) -> f64 {
        self.input_price_per_1m.unwrap_or(0.0) + self.output_price_per_1m.unwrap_or(0.0)
    }
}

impl LivePrices {
    /// Parse a fetched snapshot from the feed's JSON body. A body that is not
    /// a JSON object is an error; keys that are not arrays, and rows that do
    /// not parse or do not price, are skipped — the models that still
    /// describe themselves fully still price.
    pub fn parse(fetched_at: impl Into<String>, body: &str) -> anyhow::Result<Self> {
        let rows: serde_json::Map<String, serde_json::Value> = serde_json::from_str(body)
            .map_err(|err| anyhow::anyhow!("the price feed is unreadable: {err}"))?;
        Ok(Self::from_rows(fetched_at, rows))
    }

    /// The same, from rows already parsed out of the disk cache.
    #[must_use]
    pub fn from_rows(
        fetched_at: impl Into<String>,
        rows: serde_json::Map<String, serde_json::Value>,
    ) -> Self {
        let fetched_at = fetched_at.into();
        let mut entries = Vec::with_capacity(rows.len());
        for (key, row) in rows {
            let serde_json::Value::Array(providers) = row else {
                continue;
            };
            let parsed: Vec<FeedProviderDto> = providers
                .into_iter()
                .filter_map(|item| serde_json::from_value(item).ok())
                .collect();
            if let Some(price) = resolve_feed_price(&key, &parsed, &fetched_at) {
                entries.push((key, price));
            }
        }
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        Self {
            fetched_at,
            entries,
        }
    }

    /// How many models the snapshot prices.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when the snapshot prices nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The tracked price for a configured model name, when the snapshot
    /// carries one. See the type's docs for the matching rule; a name the
    /// snapshot does not know returns `None` for the catalog to answer.
    #[must_use]
    pub fn price(&self, model: &str) -> Option<&LivePrice> {
        let name = normalize(model);
        if name.is_empty() {
            return None;
        }
        // Longest qualifying model half wins; entries are sorted by key, so an
        // equal-length tie resolves to the alphabetically first vendor.
        let mut best: Option<(usize, &LivePrice)> = None;
        for (key, price) in &self.entries {
            for (at, _) in key.match_indices('-') {
                let part = &key[at + 1..];
                if name_starts_at_dash_boundary(&name, part)
                    && best.is_none_or(|(len, _)| part.len() > len)
                {
                    best = Some((part.len(), price));
                }
            }
        }
        best.map(|(_, price)| price)
    }
}

/// Whether `name` is `part`, or `part` followed by another dash-separated
/// segment — the approximation rule that prices `gpt-4o-mini-2024-07-18` as
/// GPT-4o mini while never pricing the mini as its parent `gpt-4o`.
fn name_starts_at_dash_boundary(name: &str, part: &str) -> bool {
    name.get(..part.len()) == Some(part)
        && (name.len() == part.len() || name.as_bytes()[part.len()] == b'-')
}

/// The price one feed row resolves to: the vendor's own row when the feed
/// carries one — a list price, as the built-in catalog holds — else the
/// cheapest complete row, labelled as the approximation it is. `None` when
/// no row lists both halves of a price.
fn resolve_feed_price(
    key: &str,
    providers: &[FeedProviderDto],
    fetched_at: &str,
) -> Option<LivePrice> {
    let usable: Vec<&FeedProviderDto> = providers.iter().filter(|row| row.usable()).collect();
    let row = usable
        .iter()
        .copied()
        .find(|row| first_party(key, &row.provider_slug))
        .or_else(|| {
            usable
                .iter()
                .copied()
                .min_by(|a, b| a.price_sum().total_cmp(&b.price_sum()))
        })?;
    let label = if first_party(key, &row.provider_slug) {
        let name = row.provider_name.trim();
        let slug = row.provider_slug.trim();
        if !name.is_empty() {
            name.to_string()
        } else if !slug.is_empty() {
            slug.to_string()
        } else {
            "the price feed".to_string()
        }
    } else {
        format!("cheapest of {} providers", usable.len())
    };
    let day = fetched_at.get(..10).unwrap_or(fetched_at);
    Some(LivePrice {
        price_in: row.input_price_per_1m.unwrap_or(0.0),
        price_out: row.output_price_per_1m.unwrap_or(0.0),
        note: format!("pricepertoken.com {day} · {label}"),
        label,
    })
}
