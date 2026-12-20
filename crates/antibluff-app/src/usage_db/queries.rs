//! Recording individual scan usage rows and querying totals and recent rows.

use antibluff_ipc::{ModelUsageDto, ScanReportDto};
use rusqlite::params;
use std::path::Path;

use super::store::{db_path, open};

/// One scanned package's usage, as read back for the usage card's recent list. Only the
/// fields the card consumes are selected; the ledger itself stores the full row.
#[derive(Debug, Clone)]
pub struct UsageRow {
    pub resolved_name: String,
    pub resolved_version: String,
    pub verdict: String,
    pub cache_hit: bool,
    pub jev_requests: u64,
    pub llm_requests: u64,
    pub cpu_ms: u64,
    pub wall_ms: u64,
}

/// Aggregate spend over every recorded audit.
#[derive(Debug, Clone, Default)]
pub struct UsageTotals {
    pub scans: u64,
    pub cache_hits: u64,
    pub jev_requests: u64,
    pub jev_input_tokens: u64,
    pub jev_output_tokens: u64,
    pub llm_requests: u64,
    pub llm_input_tokens: u64,
    pub llm_output_tokens: u64,
    pub cpu_ms: u64,
}

/// Record one report's usage. Called for every report a job produces, cache hits included
/// (they carry zero spend and zero CPU, which keeps the scan counts honest). A failed
/// ledger write must never fail the scan; it is logged instead.
pub fn record(target: &str, report: &ScanReportDto, recorded_at: chrono::DateTime<chrono::Utc>) {
    let Some(path) = db_path() else {
        return;
    };
    if let Err(err) = record_at(&path, target, report, recorded_at) {
        tracing::warn!("could not write the usage ledger: {err:#}");
    }
}

/// Insert one scan's usage row, zeroing the model columns a channel did not use.
pub(super) fn record_at(
    path: &Path,
    target: &str,
    report: &ScanReportDto,
    recorded_at: chrono::DateTime<chrono::Utc>,
) -> anyhow::Result<()> {
    let conn = open(path)?;
    let usage = report.usage.as_ref();
    let (jev_model, jev_req, jev_in, jev_out) = model_columns(usage.and_then(|u| u.jev.as_ref()));
    let (llm_model, llm_req, llm_in, llm_out) = model_columns(usage.and_then(|u| u.llm.as_ref()));
    let (cpu_ms, wall_ms) = usage.map_or((0, 0), |u| (u.cpu_ms, u.wall_ms));
    conn.execute(
        "INSERT INTO scan_usage (
            recorded_at, target, resolved_name, resolved_version, engine_version,
            verdict, risk_score, cache_hit,
            jev_model, jev_requests, jev_input_tokens, jev_output_tokens,
            llm_model, llm_requests, llm_input_tokens, llm_output_tokens,
            cpu_ms, wall_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        params![
            recorded_at.to_rfc3339(),
            target,
            report.resolved_name,
            report.resolved_version,
            report.engine_version,
            report.verdict,
            report.risk_score,
            report.cache_hit as i64,
            jev_model,
            jev_req,
            jev_in,
            jev_out,
            llm_model,
            llm_req,
            llm_in,
            llm_out,
            cpu_ms,
            wall_ms,
        ],
    )?;
    Ok(())
}

/// Extract the model name and spend counters, or zeros when the channel was unused.
fn model_columns(spend: Option<&ModelUsageDto>) -> (Option<&str>, u64, u64, u64) {
    spend.map_or((None, 0, 0, 0), |spend| {
        (
            Some(spend.model.as_str()),
            spend.requests,
            spend.input_tokens,
            spend.output_tokens,
        )
    })
}

/// Totals over the whole ledger.
#[must_use]
pub fn totals() -> UsageTotals {
    let Some(path) = db_path() else {
        return UsageTotals::default();
    };
    totals_at(&path).unwrap_or_default()
}

/// Sum the whole ledger; an absent file reads as all zeros.
fn totals_at(path: &Path) -> anyhow::Result<UsageTotals> {
    if !path.exists() {
        return Ok(UsageTotals::default());
    }
    let conn = open(path)?;
    let mut stmt = conn.prepare(
        "SELECT COUNT(*),
                COALESCE(SUM(cache_hit), 0),
                COALESCE(SUM(jev_requests), 0),
                COALESCE(SUM(jev_input_tokens), 0),
                COALESCE(SUM(jev_output_tokens), 0),
                COALESCE(SUM(llm_requests), 0),
                COALESCE(SUM(llm_input_tokens), 0),
                COALESCE(SUM(llm_output_tokens), 0),
                COALESCE(SUM(cpu_ms), 0)
         FROM scan_usage",
    )?;
    stmt.query_row([], |row| {
        Ok(UsageTotals {
            scans: row.get::<_, i64>(0)? as u64,
            cache_hits: row.get::<_, i64>(1)? as u64,
            jev_requests: row.get::<_, i64>(2)? as u64,
            jev_input_tokens: row.get::<_, i64>(3)? as u64,
            jev_output_tokens: row.get::<_, i64>(4)? as u64,
            llm_requests: row.get::<_, i64>(5)? as u64,
            llm_input_tokens: row.get::<_, i64>(6)? as u64,
            llm_output_tokens: row.get::<_, i64>(7)? as u64,
            cpu_ms: row.get::<_, i64>(8)? as u64,
        })
    })
    .map_err(Into::into)
}

/// The most recent rows, newest first, for the usage card's recent list.
#[must_use]
pub fn recent(limit: usize) -> Vec<UsageRow> {
    let Some(path) = db_path() else {
        return Vec::new();
    };
    recent_at(&path, limit).unwrap_or_default()
}

/// Read up to `limit` rows, newest first; an absent file reads as empty. Only the
/// columns the usage card consumes are selected and mapped.
fn recent_at(path: &Path, limit: usize) -> anyhow::Result<Vec<UsageRow>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let conn = open(path)?;
    let mut stmt = conn.prepare(
        "SELECT resolved_name, resolved_version, verdict, cache_hit,
                jev_requests, llm_requests, cpu_ms, wall_ms
         FROM scan_usage ORDER BY id DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map(params![limit as i64], |row| {
        Ok(UsageRow {
            resolved_name: row.get(0)?,
            resolved_version: row.get(1)?,
            verdict: row.get(2)?,
            cache_hit: row.get::<_, i64>(3)? != 0,
            jev_requests: row.get::<_, i64>(4)? as u64,
            llm_requests: row.get::<_, i64>(5)? as u64,
            cpu_ms: row.get::<_, i64>(6)? as u64,
            wall_ms: row.get::<_, i64>(7)? as u64,
        })
    })?;
    Ok(rows.flatten().collect())
}

/// The latest row that actually spent something (a fresh pipeline run), for the "last audit"
/// line. `None` when nothing has been scanned yet.
#[must_use]
pub fn last_spending_row() -> Option<UsageRow> {
    recent(50).into_iter().find(|row| {
        !row.cache_hit && (row.jev_requests > 0 || row.llm_requests > 0 || row.cpu_ms > 0)
    })
}
