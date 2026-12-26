//! Tests for multi-job session verdict aggregation.

use super::super::engine::SessionAccumulator;
use super::{job, report};

fn completed_job(
    target: &str,
    name: &str,
    verdict: &str,
    score: u32,
    allow: bool,
) -> antibluff_ipc::ScanJobResponseDto {
    let mut j = job(vec![target.to_string()], "cli_intercept:npm", "completed");
    j.overall_verdict = Some(verdict.to_string());
    j.max_risk_score = score;
    j.allow_installation = allow;
    j.reports = vec![report(name, verdict, score)];
    j
}

#[test]
fn malicious_job_followed_by_clean_job_stays_blocked_with_all_reports() {
    let mut acc = SessionAccumulator::new();
    acc.record_job(completed_job(
        "npm:bad-pkg@1.0.0",
        "bad-pkg",
        "MALICIOUS_OR_CRITICAL",
        95,
        false,
    ));
    acc.record_job(completed_job(
        "npm:good-pkg@1.0.0",
        "good-pkg",
        "CLEAN",
        0,
        true,
    ));

    assert!(!acc.allows_installation());
    let merged = acc.finish().expect("aggregated job");
    assert_eq!(merged.status, "completed");
    assert!(!merged.allow_installation);
    assert_eq!(
        merged.overall_verdict.as_deref(),
        Some("MALICIOUS_OR_CRITICAL")
    );
    assert_eq!(merged.max_risk_score, 95);
    assert_eq!(
        merged.targets,
        vec!["npm:bad-pkg@1.0.0", "npm:good-pkg@1.0.0"]
    );
    assert_eq!(merged.reports.len(), 2);
    assert_eq!(merged.reports[0].findings.len(), 1);
    assert_eq!(merged.reports[1].findings.len(), 0);
}

#[test]
fn clean_job_followed_by_suspicious_job_blocks_and_preserves_findings() {
    let mut acc = SessionAccumulator::new();
    acc.record_job(completed_job(
        "pypi:good-pkg==1.0.0",
        "good-pkg",
        "CLEAN",
        0,
        true,
    ));
    acc.record_job(completed_job(
        "pypi:sketchy==1.0.0",
        "sketchy",
        "SUSPICIOUS",
        55,
        false,
    ));

    assert!(!acc.allows_installation());
    let merged = acc.finish().expect("aggregated job");
    assert_eq!(merged.status, "completed");
    assert!(!merged.allow_installation);
    assert_eq!(merged.overall_verdict.as_deref(), Some("SUSPICIOUS"));
    assert_eq!(merged.max_risk_score, 55);
    assert_eq!(merged.reports.len(), 2);
}

#[test]
fn failure_before_or_after_clean_job_fails_closed() {
    let mut acc_fail_first = SessionAccumulator::new();
    acc_fail_first.record_failure("registry timeout".to_string());
    acc_fail_first.record_job(completed_job(
        "npm:good-pkg@1.0.0",
        "good-pkg",
        "CLEAN",
        0,
        true,
    ));
    assert!(!acc_fail_first.allows_installation());
    let merged = acc_fail_first.finish().expect("aggregated failed job");
    assert_eq!(merged.status, "failed");
    assert!(!merged.allow_installation);
    assert_eq!(merged.error_message.as_deref(), Some("registry timeout"));

    let mut acc_fail_second = SessionAccumulator::new();
    acc_fail_second.record_job(completed_job(
        "npm:bad-pkg@1.0.0",
        "bad-pkg",
        "MALICIOUS_OR_CRITICAL",
        90,
        false,
    ));
    let mut failed = job(
        vec!["npm:missing@9.9.9".into()],
        "cli_intercept:npm",
        "failed",
    );
    failed.allow_installation = false;
    failed.error_message = Some("package not found".to_string());
    acc_fail_second.record_job(failed);

    assert!(!acc_fail_second.allows_installation());
    let merged = acc_fail_second.finish().expect("aggregated failed job");
    assert_eq!(merged.status, "failed");
    assert!(!merged.allow_installation);
    assert_eq!(merged.max_risk_score, 90);
    assert_eq!(merged.reports.len(), 1);
    assert_eq!(merged.error_message.as_deref(), Some("package not found"));
}

#[test]
fn low_risk_and_marked_safe_with_clean_allow_installation() {
    let mut acc = SessionAccumulator::new();
    acc.record_job(completed_job(
        "npm:clean-a@1.0.0",
        "clean-a",
        "CLEAN",
        0,
        true,
    ));
    acc.record_job(completed_job(
        "npm:low-b@1.0.0",
        "low-b",
        "LOW_RISK",
        15,
        true,
    ));
    assert!(acc.allows_installation());
    let merged = acc.finish().expect("aggregated job");
    assert_eq!(merged.overall_verdict.as_deref(), Some("LOW_RISK"));
    assert_eq!(merged.max_risk_score, 15);
    assert!(merged.allow_installation);

    let mut marked = SessionAccumulator::new();
    marked.record_job(completed_job(
        "npm:trusted@1.0.0",
        "trusted",
        "MARKED_SAFE",
        0,
        true,
    ));
    marked.record_job(completed_job("npm:clean@1.0.0", "clean", "CLEAN", 0, true));
    assert!(marked.allows_installation());
    let merged = marked.finish().expect("aggregated marked job");
    assert_eq!(merged.overall_verdict.as_deref(), Some("MARKED_SAFE"));
    assert!(merged.allow_installation);
}

#[test]
fn only_failures_returns_err() {
    let mut acc = SessionAccumulator::new();
    acc.record_failure("offline".to_string());
    assert!(!acc.allows_installation());
    let err = acc.finish().expect_err("should error");
    assert!(err.to_string().contains("offline"));
}
