//! Applying finished scan jobs onto inventory items, activity logs, recent scans, and usage.

use chrono::Utc;

use antibluff_ipc::{
    DiscoveredItem, InterceptionLogEntry, SCAN_FAILED_VERDICT, ScanJobResponseDto, load_safe_marks,
    reconcile_with_safe_marks, verdict_allows,
};

use crate::state::{self, SharedAppState};

use super::super::progress::upsert_recent;
use super::super::records::sync_item_records_of;
use super::super::targets::target_matches_item;

/// Record a finished job everywhere a scan verdict lands: safe marks reconciled, the
/// banner set, the matching inventory items updated, activity-log rows prepended, and
/// the recent list and usage ledger refreshed.
pub(super) fn note_completed_job(
    state: &SharedAppState,
    trigger_source: &str,
    targets: &[String],
    grouped: bool,
    job: &mut ScanJobResponseDto,
) {
    let marks = load_safe_marks();
    reconcile_with_safe_marks(job, &marks);
    let verdict_str = if job.status == "failed" {
        job.error_message
            .clone()
            .unwrap_or_else(|| "failed".to_string())
    } else {
        job.overall_verdict
            .clone()
            .unwrap_or_else(|| "CLEAN".to_string())
    };
    let findings_cnt: usize = job.reports.iter().map(|report| report.findings.len()).sum();
    let target_summary = if grouped {
        format!("{} items", targets.len())
    } else {
        targets.join(", ")
    };
    if job.status == "completed" && !job.allow_installation {
        state::update_os_dock_from_bg(None, Some("!"));
    } else {
        state::update_os_dock_from_bg(None, None);
    }
    if let Ok(mut guard) = state.lock() {
        // Same label as the inventory chip for this verdict.
        guard.status_banner = if job.status == "failed" {
            format!("Scan failed for {target_summary}: {verdict_str}")
        } else {
            format!(
                "Scan complete for {target_summary}: {} · risk {}/100 · {}",
                crate::views::ui::verdict_meta(&verdict_str).1,
                job.max_risk_score,
                crate::views::ui::plural(findings_cnt, "finding", "findings"),
            )
        };
        if job.status == "failed" {
            mark_scan_failed(&mut guard.discovered_items, targets);
        } else {
            apply_registry_report(&mut guard.discovered_items, targets, job, &verdict_str);
        }
        sync_item_records_of(&mut guard, targets);
        for entry in log_entries(trigger_source, target_summary, verdict_str, grouped, job) {
            guard.interception_log.insert(0, entry);
        }
        if guard.interception_log.len() > 200 {
            guard.interception_log.truncate(200);
        }
        upsert_recent(&mut guard, job.clone());
    }

    // The usage ledger: one row per scanned package, cache hits included (they carry zero
    // spend, which keeps the scan count honest). Failed jobs have no reports to record.
    if job.status == "completed" {
        let now = Utc::now();
        let per_target = has_report_per_target(job);
        let joined = (!per_target).then(|| job.targets.join(", "));
        for (position, report) in job.reports.iter().enumerate() {
            let target = if per_target {
                job.targets.get(position).map_or("", String::as_str)
            } else {
                joined.as_deref().unwrap_or("")
            };
            crate::usage_db::record(target, report, now);
        }
    }

    // Keep the usage card current: the totals are read from state on every render.
    let Ok(mut guard) = state.lock() else {
        return;
    };
    guard.usage_totals = crate::usage_db::totals();
    guard.last_spending_scan = crate::usage_db::last_spending_row();
    guard.usage_history = crate::usage_db::history();
}

/// Activity-log entries for a finished job, oldest first. A grouped job gets one entry per
/// target, as it would have if each target had been its own job.
#[must_use]
pub(in crate::scan_runtime) fn log_entries(
    trigger_source: &str,
    target_summary: String,
    verdict: String,
    grouped: bool,
    job: &ScanJobResponseDto,
) -> Vec<InterceptionLogEntry> {
    let timestamp = Utc::now();
    if grouped && has_report_per_target(job) {
        return job
            .targets
            .iter()
            .zip(&job.reports)
            .map(|(target, report)| InterceptionLogEntry {
                timestamp,
                source: trigger_source.to_string(),
                target: target.clone(),
                verdict: report.verdict.clone(),
                risk_score: report.risk_score,
                allowed: verdict_allows(&report.verdict, job.options.block_on_suspicious),
                findings_count: report.findings.len(),
            })
            .collect();
    }
    vec![InterceptionLogEntry {
        timestamp,
        source: trigger_source.to_string(),
        target: target_summary,
        verdict,
        risk_score: job.max_risk_score,
        allowed: job.status == "completed" && job.allow_installation,
        findings_count: job.reports.iter().map(|report| report.findings.len()).sum(),
    }]
}

/// The engine scans a job's targets in order and returns one report for each, so in a
/// finished multi-target job `reports[i]` belongs to `targets[i]`.
fn has_report_per_target(job: &ScanJobResponseDto) -> bool {
    job.targets.len() > 1 && job.reports.len() == job.targets.len()
}

/// Apply a scan (on-device target, registry spec, or folder target) to the matching inventory
/// items: the item's verdict, score, hash, and findings come from the report.
pub(in crate::scan_runtime) fn apply_registry_report(
    items: &mut [DiscoveredItem],
    targets: &[String],
    job: &ScanJobResponseDto,
    fallback_verdict: &str,
) {
    let report_per_target = has_report_per_target(job);
    for item in items {
        if !targets
            .iter()
            .any(|target| target_matches_item(target, item))
        {
            continue;
        }
        // Two versions of one package in the same job share a name, so the report is taken by
        // the target's position when the job has one report per target.
        let by_position = report_per_target
            .then(|| {
                job.targets
                    .iter()
                    .position(|t| target_matches_item(t, item))
            })
            .flatten()
            .and_then(|index| job.reports.get(index));
        let report = by_position
            .or_else(|| {
                job.reports
                    .iter()
                    .find(|report| report.resolved_name.eq_ignore_ascii_case(&item.name))
            })
            .or_else(|| job.reports.first());
        let Some(report) = report else {
            item.last_verdict = Some(fallback_verdict.to_string());
            item.last_risk_score = Some(job.max_risk_score);
            item.last_scanned_at = Some(job.completed_at.unwrap_or_else(Utc::now));
            continue;
        };
        item.last_verdict = Some(report.verdict.clone());
        item.last_risk_score = Some(report.risk_score);
        item.last_scanned_at = Some(report.scanned_at);
        if !report.archive_sha256.is_empty() {
            item.content_hash = Some(report.archive_sha256.clone());
        }
        item.findings = report.findings.clone();
    }
}

/// Record that a scan for `targets` ended without a report.
///
/// Items are otherwise indistinguishable from "never scanned", so a batch's progress counter
/// (which advances past failures) and the inventory's scanned count drift apart. A verdict from
/// an earlier successful scan is kept: a transient fetch error does not invalidate it.
pub(in crate::scan_runtime) fn mark_scan_failed(items: &mut [DiscoveredItem], targets: &[String]) {
    for item in items {
        if !targets
            .iter()
            .any(|target| target_matches_item(target, item))
        {
            continue;
        }
        if item.last_verdict.is_none() {
            item.last_verdict = Some(SCAN_FAILED_VERDICT.to_string());
            item.last_risk_score = None;
        }
    }
}
