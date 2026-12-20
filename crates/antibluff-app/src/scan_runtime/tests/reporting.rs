//! Tests for report application, failure marking, activity-log entries, and record persistence.

use antibluff_ipc::SCAN_FAILED_VERDICT;

use super::super::{
    engine::{apply_registry_report, log_entries, mark_scan_failed},
    records::{sync_item_records, sync_item_records_of},
};
use super::{item, job, report, runtime_with};

#[test]
fn failed_job_marks_targets_without_erasing_earlier_verdicts() {
    let mut items = vec![
        item("brew:mongodb-community", "mongodb-community", &["/opt/a"]),
        item("brew:proj", "proj", &["/opt/b"]),
        item("brew:other", "other", &["/opt/c"]),
    ];
    items[1].last_verdict = Some("CLEAN".to_string());
    items[1].last_risk_score = Some(0);

    mark_scan_failed(
        &mut items,
        &[
            "brew:mongodb-community".to_string(),
            "brew:proj".to_string(),
        ],
    );

    assert_eq!(items[0].last_verdict.as_deref(), Some(SCAN_FAILED_VERDICT));
    assert_eq!(items[0].last_risk_score, None);
    assert_eq!(items[1].last_verdict.as_deref(), Some("CLEAN"), "kept");
    assert_eq!(items[2].last_verdict, None, "untargeted spec untouched");

    let summary = crate::views::ui::InventorySummary::of(&items);
    assert_eq!((summary.scanned, summary.failed), (1, 1));
    assert_eq!(summary.unscanned(), 2, "a failed item is still unscanned");
    assert_eq!(
        crate::views::inventory::coverage_subtitle(3, summary.scanned, summary.failed),
        "3 items on this Mac · 1 scanned · 1 failed"
    );
    assert_eq!(
        crate::views::inventory::coverage_subtitle(3, 2, 0),
        "3 items on this Mac · 2 scanned"
    );

    // A later successful scan replaces the failure marker.
    let job = job(
        vec!["brew:mongodb-community".into()],
        "home_scan",
        "completed",
    );
    apply_registry_report(
        &mut items,
        &["brew:mongodb-community".to_string()],
        &job,
        "CLEAN",
    );
    assert_ne!(items[0].last_verdict.as_deref(), Some(SCAN_FAILED_VERDICT));
}

#[test]
fn a_registry_report_updates_only_the_matching_item() {
    let mut items = vec![
        item("npm:foo@1.0.0", "foo", &["/tmp/x/node_modules/foo"]),
        item("npm:bar@1.0.0", "bar", &["/tmp/x/node_modules/bar"]),
    ];
    let mut j = job(vec!["npm:foo@1.0.0".into()], "manual", "completed");
    j.reports = vec![report("foo", "LOW_RISK", 12)];
    apply_registry_report(&mut items, &["npm:foo@1.0.0".to_string()], &j, "LOW_RISK");
    assert_eq!(items[0].last_verdict.as_deref(), Some("LOW_RISK"));
    assert_eq!(items[0].last_risk_score, Some(12));
    assert_eq!(items[1].last_verdict, None, "other specs untouched");
}

#[test]
fn a_grouped_job_gives_each_item_the_report_of_its_own_target() {
    // Two versions of one package share a name, so the name cannot pick the report.
    let mut items = vec![
        item("npm:left-pad@1.3.0", "left-pad", &["/opt/one"]),
        item("npm:left-pad@1.0.0", "left-pad", &["/opt/two"]),
        item("npm:other@2.0.0", "other", &["/opt/three"]),
    ];
    let targets = vec![
        "npm:left-pad@1.0.0".to_string(),
        "npm:other@2.0.0".to_string(),
        "npm:left-pad@1.3.0".to_string(),
    ];
    let mut done = job(targets.clone(), "home_scan", "completed");
    done.reports = vec![
        report("left-pad", "MALICIOUS_OR_CRITICAL", 90),
        report("other", "SUSPICIOUS", 40),
        report("left-pad", "CLEAN", 0),
    ];
    done.overall_verdict = Some("MALICIOUS_OR_CRITICAL".to_string());
    done.max_risk_score = 90;
    done.allow_installation = false;

    apply_registry_report(&mut items, &targets, &done, "MALICIOUS_OR_CRITICAL");

    assert_eq!(items[0].last_verdict.as_deref(), Some("CLEAN"));
    assert_eq!(items[0].last_risk_score, Some(0));
    assert!(items[0].findings.is_empty());
    assert_eq!(
        items[1].last_verdict.as_deref(),
        Some("MALICIOUS_OR_CRITICAL")
    );
    assert_eq!(items[1].last_risk_score, Some(90));
    assert_eq!(items[2].last_verdict.as_deref(), Some("SUSPICIOUS"));

    // The activity log reads as if each target had been its own job. With suspicious
    // packages allowed, only the malicious one is blocked, not the whole group.
    done.options.block_on_suspicious = false;
    let entries = log_entries(
        "home_scan",
        "3 items".to_string(),
        "MALICIOUS_OR_CRITICAL".to_string(),
        true,
        &done,
    );
    let rows: Vec<(&str, &str, u32, bool, usize)> = entries
        .iter()
        .map(|e| {
            (
                e.target.as_str(),
                e.verdict.as_str(),
                e.risk_score,
                e.allowed,
                e.findings_count,
            )
        })
        .collect();
    assert_eq!(
        rows,
        vec![
            ("npm:left-pad@1.0.0", "MALICIOUS_OR_CRITICAL", 90, false, 1),
            ("npm:other@2.0.0", "SUSPICIOUS", 40, true, 1),
            ("npm:left-pad@1.3.0", "CLEAN", 0, true, 0),
        ]
    );

    // A job that is not a group keeps its single entry for the whole job.
    let whole = log_entries(
        "shim",
        targets.join(", "),
        "MALICIOUS_OR_CRITICAL".to_string(),
        false,
        &done,
    );
    assert_eq!(whole.len(), 1);
    assert_eq!(whole[0].risk_score, 90);
    assert!(!whole[0].allowed);
    assert_eq!(whole[0].findings_count, 2);
}

#[test]
fn a_finished_job_saves_the_records_of_its_own_items_only() {
    let mut scanned = item("npm:a@1", "a", &["/opt/a"]);
    scanned.last_verdict = Some("CLEAN".to_string());
    // Changed in memory by something else, and not part of this job.
    let mut other = item("npm:b@1", "b", &["/opt/b"]);
    other.last_verdict = Some("SUSPICIOUS".to_string());
    // Reached through an install location rather than its spec.
    let mut by_location = item("npm:c@1", "c", &["/opt/c", "/opt/c-copy"]);
    by_location.last_verdict = Some("LOW_RISK".to_string());
    let mut guard = runtime_with(Vec::new());
    guard.discovered_items = vec![scanned, other, by_location];

    sync_item_records_of(
        &mut guard,
        &["npm:a@1".to_string(), "/opt/c-copy".to_string()],
    );

    let mut saved: Vec<&str> = guard.item_records.keys().map(String::as_str).collect();
    saved.sort_unstable();
    assert_eq!(saved, vec!["/opt/a", "/opt/c", "npm:a@1", "npm:c@1"]);
    assert_eq!(
        guard.item_records["npm:a@1"].last_verdict.as_deref(),
        Some("CLEAN")
    );
    assert_eq!(
        guard.item_records["npm:c@1"].last_verdict.as_deref(),
        Some("LOW_RISK")
    );

    // The whole-inventory save still covers everything.
    sync_item_records(&mut guard);
    assert_eq!(guard.item_records.len(), 6);
}
