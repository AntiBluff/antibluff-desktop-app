use super::store::{remove_mark_from, upsert_mark_in, write_safe_marks_to};
use super::*;
use crate::{FindingDto, ScanJobResponseDto, ScanOptionsDto, ScanReportDto};
use chrono::Utc;
use uuid::Uuid;

/// A minimal safe mark covering `hash`.
fn mark(hash: &str) -> SafeMark {
    SafeMark {
        content_hash: hash.to_string(),
        ecosystem: "pypi".to_string(),
        name: "seaborn".to_string(),
        version: "0.13.2".to_string(),
        marked_at: Utc::now(),
        prior_verdict: None,
        prior_risk_score: None,
    }
}

/// A completed seaborn report with one install-hook finding at `hash`'s score/verdict.
fn report(hash: &str, verdict: &str, score: u32) -> ScanReportDto {
    ScanReportDto {
        scanned_at: Utc::now(),
        resolved_name: "seaborn".to_string(),
        resolved_version: "0.13.2".to_string(),
        archive_sha256: hash.to_string(),
        files_scanned: 3,
        risk_score: score,
        verdict: verdict.to_string(),
        findings: vec![FindingDto {
            rule_id: "install-hook".to_string(),
            title: "Install hook".to_string(),
            description: "Runs a command during install.".to_string(),
            severity: "CRITICAL".to_string(),
            confidence: "HIGH".to_string(),
            category: "install_hook_execution".to_string(),
            engine: "manifest-audit".to_string(),
            file_path: Some("setup.py".to_string()),
            start_line: Some(12),
            end_line: Some(14),
            evidence_snippet: Some("os.system('curl')".to_string()),
            cve_ids: Vec::new(),
            remediation: None,
        }],
        engine_version: "test-engine".to_string(),
        cache_hit: false,
        usage: None,
    }
}

/// A completed job DTO wrapping `reports`.
fn job(reports: Vec<ScanReportDto>) -> ScanJobResponseDto {
    ScanJobResponseDto {
        id: Uuid::nil(),
        trigger_source: "test".to_string(),
        targets: vec!["pypi:seaborn==0.13.2".to_string()],
        options: ScanOptionsDto::default(),
        status: "completed".to_string(),
        current_stage: "completed".to_string(),
        progress_pct: 100,
        current_item: None,
        overall_verdict: Some("MALICIOUS_OR_CRITICAL".to_string()),
        max_risk_score: 100,
        allow_installation: false,
        reports,
        error_message: None,
        created_at: Utc::now(),
        completed_at: Some(Utc::now()),
    }
}

#[test]
fn upsert_replaces_the_same_hash_and_normalizes_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("safe_marks.json");
    let hash = "ab".repeat(32);
    let mut marks = Vec::new();
    let mut first = mark(&hash.to_ascii_uppercase());
    first.version = "0.13.1".to_string();
    upsert_mark_in(&mut marks, &first).unwrap();
    let mut second = mark(&hash);
    second.version = "0.13.2".to_string();
    upsert_mark_in(&mut marks, &second).unwrap();
    write_safe_marks_to(&path, &marks).unwrap();

    let loaded = load_safe_marks_from(&path);
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].content_hash, hash);
    assert_eq!(loaded[0].version, "0.13.2");
    assert!(safe_marks_contain(&loaded, &hash.to_ascii_uppercase()));
}

#[test]
fn remove_drops_only_the_marked_hash_and_returns_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("safe_marks.json");
    let hash = "ab".repeat(32);
    let other = "ef".repeat(32);
    let mut marks = Vec::new();
    upsert_mark_in(&mut marks, &mark(&hash)).unwrap();
    upsert_mark_in(&mut marks, &mark(&other)).unwrap();
    write_safe_marks_to(&path, &marks).unwrap();

    // Removing is case-insensitive like every other lookup.
    let removed = remove_mark_from(&mut marks, &hash.to_ascii_uppercase()).unwrap();
    write_safe_marks_to(&path, &marks).unwrap();
    let remaining = load_safe_marks_from(&path);
    assert_eq!(removed.content_hash, hash);
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].content_hash, other);

    // A second removal finds nothing, and an empty hash never matched.
    assert!(remove_mark_from(&mut marks, &hash).is_none());
    assert!(remove_mark_from(&mut marks, "").is_none());
}

#[test]
fn the_prior_verdict_round_trips_through_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("safe_marks.json");
    let hash = "cd".repeat(32);
    let mut marked = mark(&hash);
    marked.prior_verdict = Some("SUSPICIOUS".to_string());
    marked.prior_risk_score = Some(40);
    let mut marks = Vec::new();
    upsert_mark_in(&mut marks, &marked).unwrap();
    write_safe_marks_to(&path, &marks).unwrap();

    let loaded = load_safe_marks_from(&path);
    assert_eq!(loaded[0].prior_verdict.as_deref(), Some("SUSPICIOUS"));
    assert_eq!(loaded[0].prior_risk_score, Some(40));

    // A store written before the undo feature stored no verdict: the mark
    // still parses, and the undo falls back to the retained findings.
    let legacy = r#"[{
        "content_hash": "efefefefefefefefefefefefefefefefefefefefefefefefefefefefefefef",
        "ecosystem": "pypi",
        "name": "seaborn",
        "version": "0.13.2",
        "marked_at": "2025-01-01T00:00:00Z"
    }]"#;
    let legacy: Vec<SafeMark> = serde_json::from_str(legacy).unwrap();
    assert_eq!(legacy[0].prior_verdict, None);
    assert_eq!(legacy[0].prior_risk_score, None);
}

#[test]
fn an_undone_mark_falls_back_to_the_findings_band() {
    let hash = "cd".repeat(32);
    let mut mixed = job(vec![report(&hash, "MALICIOUS_OR_CRITICAL", 90)]);
    reconcile_with_safe_marks(&mut mixed, &[mark(&hash)]);
    assert_eq!(mixed.overall_verdict.as_deref(), Some("MARKED_SAFE"));
    assert!(mixed.allow_installation);

    // A legacy mark stored no prior verdict: the undo derives the band from
    // the retained findings — the fixture's CRITICAL finding reads suspicious.
    let findings = mixed.reports[0].findings.clone();
    assert_eq!(
        verdict_from_findings(&findings),
        ("SUSPICIOUS".to_string(), 50)
    );
    // A lower-severity finding lands in the low-risk band, and a finding-free
    // item reads clean.
    let mut low = findings[0].clone();
    low.severity = "MEDIUM".to_string();
    assert_eq!(verdict_from_findings(&[low]), ("LOW_RISK".to_string(), 20));
    assert_eq!(verdict_from_findings(&[]), ("CLEAN".to_string(), 0));
}

#[test]
fn marked_hash_is_allowed_and_a_different_hash_still_blocks() {
    let hash = "cd".repeat(32);
    let other = "ef".repeat(32);
    let mut mixed = job(vec![
        report(&hash, "MALICIOUS_OR_CRITICAL", 90),
        report(&other, "MALICIOUS_OR_CRITICAL", 80),
    ]);
    reconcile_with_safe_marks(&mut mixed, &[mark(&hash)]);
    assert_eq!(mixed.reports[0].verdict, "MARKED_SAFE");
    assert_eq!(mixed.reports[0].risk_score, 0);
    assert_eq!(mixed.reports[0].findings.len(), 1);
    assert_eq!(mixed.reports[1].verdict, "MALICIOUS_OR_CRITICAL");
    assert!(!mixed.allow_installation);
    assert_eq!(
        mixed.overall_verdict.as_deref(),
        Some("MALICIOUS_OR_CRITICAL")
    );

    let mut only = job(vec![report(&hash, "SUSPICIOUS", 40)]);
    reconcile_with_safe_marks(&mut only, &[mark(&hash)]);
    assert_eq!(only.overall_verdict.as_deref(), Some("MARKED_SAFE"));
    assert_eq!(only.max_risk_score, 0);
    assert!(only.allow_installation);
}
