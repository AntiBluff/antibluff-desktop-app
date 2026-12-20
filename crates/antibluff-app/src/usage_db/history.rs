//! Per-day usage history bucketing and verdict mix queries.

use rusqlite::params;
use std::collections::BTreeMap;
use std::path::Path;

use super::store::{db_path, open};

/// How many local days the usage charts cover, today included.
pub const HISTORY_DAYS: usize = 30;

/// One local day of the ledger, for the usage charts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageDay {
    pub date: chrono::NaiveDate,
    pub scans: u64,
    pub cache_hits: u64,
    pub cpu_ms: u64,
    /// Input tokens billed that day, Jev and the generative model together.
    pub input_tokens: u64,
    /// Output tokens billed that day, Jev and the generative model together.
    pub output_tokens: u64,
}

impl UsageDay {
    /// A zeroed bucket for `date`.
    #[must_use]
    pub fn empty(date: chrono::NaiveDate) -> Self {
        Self {
            date,
            scans: 0,
            cache_hits: 0,
            cpu_ms: 0,
            input_tokens: 0,
            output_tokens: 0,
        }
    }
}

/// What the usage section draws beyond the totals.
#[derive(Debug, Clone, Default)]
pub struct UsageHistory {
    /// The days that recorded at least one audit, oldest first, no earlier than
    /// [`HISTORY_DAYS`] before the read. The view lays them on its own window
    /// ending today, so a day rolling over needs no re-read.
    pub days: Vec<UsageDay>,
    /// Audits per raw verdict over the whole ledger.
    pub verdicts: Vec<(String, u64)>,
}

/// Per-day activity for the last [`HISTORY_DAYS`] days and the verdict mix.
#[must_use]
pub fn history() -> UsageHistory {
    let Some(path) = db_path() else {
        return UsageHistory::default();
    };
    history_at(&path, chrono::Local::now().date_naive()).unwrap_or_default()
}

/// Bucket the window's rows into local days and count the verdict mix over the
/// whole ledger.
pub(super) fn history_at(path: &Path, today: chrono::NaiveDate) -> anyhow::Result<UsageHistory> {
    if !path.exists() {
        return Ok(UsageHistory::default());
    }
    let conn = open(path)?;
    let first = today - chrono::Duration::days(HISTORY_DAYS as i64 - 1);
    // `recorded_at` is RFC 3339 in UTC, so it sorts as text. Start a day early:
    // a local day can begin before the same UTC date does.
    let cutoff = (first - chrono::Duration::days(1))
        .format("%Y-%m-%dT00:00:00")
        .to_string();
    let mut days: BTreeMap<chrono::NaiveDate, UsageDay> = BTreeMap::new();
    let mut stmt = conn.prepare(
        "SELECT recorded_at, cache_hit, cpu_ms,
                jev_input_tokens + llm_input_tokens,
                jev_output_tokens + llm_output_tokens
         FROM scan_usage WHERE recorded_at >= ?1",
    )?;
    let rows = stmt.query_map(params![cutoff], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)? != 0,
            row.get::<_, i64>(2)? as u64,
            row.get::<_, i64>(3)? as u64,
            row.get::<_, i64>(4)? as u64,
        ))
    })?;
    for (recorded_at, cache_hit, cpu_ms, input_tokens, output_tokens) in rows.flatten() {
        let Ok(at) = chrono::DateTime::parse_from_rfc3339(&recorded_at) else {
            continue;
        };
        let date = at.with_timezone(&chrono::Local).date_naive();
        if date < first || date > today {
            continue;
        }
        let day = days.entry(date).or_insert_with(|| UsageDay::empty(date));
        day.scans += 1;
        day.cache_hits += cache_hit as u64;
        day.cpu_ms += cpu_ms;
        day.input_tokens += input_tokens;
        day.output_tokens += output_tokens;
    }

    let mut stmt =
        conn.prepare("SELECT verdict, COUNT(*) FROM scan_usage GROUP BY verdict ORDER BY verdict")?;
    let verdicts = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as u64))
        })?
        .flatten()
        .collect();

    Ok(UsageHistory {
        days: days.into_values().collect(),
        verdicts,
    })
}
