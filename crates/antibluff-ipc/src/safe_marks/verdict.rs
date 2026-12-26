//! Verdict reconciliation against safe marks and finding-severity helpers.

use super::SafeMark;
use super::store::safe_marks_contain;
use crate::{FindingDto, ScanJobResponseDto, ScanReportDto};

/// A marked hash is no longer a block. Findings stay on the report so the
/// desktop can still explain the original decision.
pub fn reconcile_with_safe_marks(job: &mut ScanJobResponseDto, marks: &[SafeMark]) {
    if marks.is_empty() {
        return;
    }
    let mut changed = false;
    for report in &mut job.reports {
        if safe_marks_contain(marks, &report.archive_sha256) {
            report.verdict = "MARKED_SAFE".to_string();
            report.risk_score = 0;
            changed = true;
        }
    }
    if !changed {
        return;
    }
    let (score, verdict, allow) = summarize_reports(&job.reports, job.options.block_on_suspicious);
    job.max_risk_score = score;
    job.overall_verdict = Some(verdict);
    job.allow_installation = allow;
}

/// Recompute a job's max score, worst verdict, and install gate from its reports.
/// `MARKED_SAFE` ranks with `CLEAN`, but a marked-only job presents as `MARKED_SAFE`.
fn summarize_reports(reports: &[ScanReportDto], block_on_suspicious: bool) -> (u32, String, bool) {
    let mut max_score = 0u32;
    let mut worst = "CLEAN";
    let mut worst_rank = 0u8;
    let mut saw_marked = false;
    let mut allow = true;
    for report in reports {
        max_score = max_score.max(report.risk_score);
        if report.verdict == "MARKED_SAFE" {
            saw_marked = true;
        }
        let rank = verdict_rank(&report.verdict);
        if rank > worst_rank {
            worst_rank = rank;
            worst = report.verdict.as_str();
        }
        if !verdict_allows(&report.verdict, block_on_suspicious) {
            allow = false;
        }
    }
    if worst_rank == 0 && saw_marked {
        worst = "MARKED_SAFE";
    }
    (max_score, worst.to_string(), allow)
}

/// `MALICIOUS_OR_CRITICAL=3 > SUSPICIOUS=2 > LOW_RISK=1`; `CLEAN` and `MARKED_SAFE` tie at 0.
#[must_use]
pub fn verdict_rank(verdict: &str) -> u8 {
    match verdict {
        "MALICIOUS_OR_CRITICAL" => 3,
        "SUSPICIOUS" => 2,
        "LOW_RISK" => 1,
        _ => 0,
    }
}

/// Whether a report with this verdict lets an install go ahead.
#[must_use]
pub fn verdict_allows(verdict: &str, block_on_suspicious: bool) -> bool {
    match verdict {
        "MALICIOUS_OR_CRITICAL" => false,
        "SUSPICIOUS" => !block_on_suspicious,
        _ => true,
    }
}

/// Best-effort verdict for an item whose safe mark was undone but whose mark
/// predates the stored prior verdict: the worst finding severity picks the
/// band. A later scan recomputes the engine's exact verdict and score.
#[must_use]
pub fn verdict_from_findings(findings: &[FindingDto]) -> (String, u32) {
    match findings
        .iter()
        .map(|finding| severity_rank(&finding.severity))
        .max()
    {
        None => ("CLEAN".to_string(), 0),
        Some(rank) if rank >= 4 => ("SUSPICIOUS".to_string(), 50),
        Some(_) => ("LOW_RISK".to_string(), 20),
    }
}

/// The finding the UI leads with: highest severity in the list.
#[must_use]
pub fn primary_finding(findings: &[FindingDto]) -> Option<&FindingDto> {
    findings
        .iter()
        .max_by_key(|finding| severity_rank(&finding.severity))
}

/// `CRITICAL=5` through `LOW=2`; anything unrecognized ranks lowest.
fn severity_rank(severity: &str) -> u8 {
    if severity.eq_ignore_ascii_case("CRITICAL") {
        5
    } else if severity.eq_ignore_ascii_case("HIGH") {
        4
    } else if severity.eq_ignore_ascii_case("MEDIUM") || severity.eq_ignore_ascii_case("MODERATE") {
        3
    } else if severity.eq_ignore_ascii_case("LOW") {
        2
    } else {
        1
    }
}
