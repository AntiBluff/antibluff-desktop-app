use super::{
    InventorySummary, VerdictCategory, batch_count_label, batch_progress_pct, item_category,
    open_findings, parse_batch_item, scanning_line, share_pct, split_batch_item,
};
use antibluff_ipc::{DiscoveredItem, DiscoveredKind, FindingDto, ItemLocation};

/// A HIGH static finding, with every field the DTO carries filled in.
fn finding() -> FindingDto {
    FindingDto {
        rule_id: "T".into(),
        title: "t".into(),
        description: String::new(),
        severity: "HIGH".into(),
        confidence: "High".into(),
        category: "behavioral".into(),
        engine: "static".into(),
        file_path: None,
        start_line: None,
        end_line: None,
        evidence_snippet: None,
        cve_ids: Vec::new(),
        remediation: None,
    }
}

/// A one-location npm item whose last verdict is `verdict`, carrying
/// `findings` findings.
fn item(verdict: Option<&str>, findings: usize) -> DiscoveredItem {
    DiscoveredItem {
        kind: DiscoveredKind::NpmPackage,
        name: "x".into(),
        version: "1".into(),
        source_label: "test".into(),
        location_path: "/tmp/x".into(),
        scan_spec: "npm:x@1".into(),
        last_verdict: verdict.map(str::to_string),
        last_risk_score: None,
        last_scanned_at: None,
        content_hash: None,
        findings: (0..findings).map(|_| finding()).collect(),
        locations: vec![ItemLocation::new("/tmp/x", "test", "1")],
    }
}

#[test]
fn every_verdict_has_one_category_and_blocked_is_not_suspicious() {
    assert_eq!(
        item_category(&item(Some("MALICIOUS_OR_CRITICAL"), 1)),
        Some(VerdictCategory::Blocked)
    );
    assert_eq!(
        item_category(&item(Some("SUSPICIOUS"), 1)),
        Some(VerdictCategory::Suspicious)
    );
    assert_eq!(
        item_category(&item(Some("LOW_RISK"), 1)),
        Some(VerdictCategory::LowRisk)
    );
    assert_eq!(
        item_category(&item(Some("MARKED_SAFE"), 1)),
        Some(VerdictCategory::Clean)
    );
    assert_eq!(item_category(&item(Some("SCAN_FAILED"), 0)), None);
    assert_eq!(item_category(&item(None, 0)), None);
    assert!(VerdictCategory::Blocked.needs_attention());
    assert!(VerdictCategory::Suspicious.needs_attention());
    assert!(!VerdictCategory::LowRisk.needs_attention());
}

#[test]
fn marked_safe_findings_are_not_open() {
    assert_eq!(open_findings(&item(Some("MARKED_SAFE"), 3)), 0);
    assert_eq!(open_findings(&item(Some("LOW_RISK"), 3)), 3);
}

#[test]
fn summary_counts_agree_with_each_other() {
    let items = vec![
        item(Some("CLEAN"), 0),
        item(Some("MARKED_SAFE"), 2),
        item(Some("LOW_RISK"), 2),
        item(Some("SUSPICIOUS"), 4),
        item(Some("MALICIOUS_OR_CRITICAL"), 3),
        item(Some("SCAN_FAILED"), 0),
        item(None, 0),
    ];
    let s = InventorySummary::of(&items);
    assert_eq!(s.total, 7);
    assert_eq!(s.scanned, 5);
    assert_eq!(s.failed, 1);
    assert_eq!(s.unscanned(), 2);
    assert_eq!((s.clean, s.low_risk, s.suspicious, s.blocked), (2, 1, 1, 1));
    assert_eq!(s.attention(), 2);
    assert_eq!(s.findings, 9, "marked-safe findings are closed");
    assert_eq!(s.items_with_findings, 3);
    assert_eq!(s.scanned, s.clean + s.low_risk + s.suspicious + s.blocked);
}

#[test]
fn coverage_reaches_100_only_when_nothing_is_unscanned() {
    let coverage = |scanned, total| {
        InventorySummary {
            total,
            scanned,
            ..InventorySummary::default()
        }
        .coverage_pct()
    };
    // 15,137 of 15,253 is 99.2%: 116 items are still unscanned.
    assert_eq!(coverage(15_137, 15_253), 99);
    assert_eq!(share_pct(116, 15_253), 1, "the Unscanned card beside it");
    assert_eq!(coverage(15_252, 15_253), 99);
    assert_eq!(coverage(15_253, 15_253), 100);
    assert_eq!(coverage(50, 100), 50);
    assert_eq!(coverage(0, 100), 0);
    assert_eq!(coverage(0, 0), 0);
}

#[test]
fn scanning_line_names_the_package() {
    assert_eq!(
        batch_count_label("373 / 15,253".to_string(), "home_scan"),
        "373 / 15,253"
    );
    assert_eq!(
        scanning_line("home_scan", "is-number@7.0.0"),
        "Scanning is-number@7.0.0"
    );
}

#[test]
fn share_rounds_up_and_caps() {
    assert_eq!(share_pct(0, 100), 0);
    assert_eq!(share_pct(2, 3037), 1);
    assert_eq!(share_pct(50, 100), 50);
    assert_eq!(share_pct(5, 0), 0);
    assert_eq!(share_pct(7, 3), 100);
}

#[test]
fn batch_counter_and_its_percent_round_the_same_way() {
    // 12,896 / 15,172 is 84.998%. Truncating that is 84. The activity card
    // prints the counter and this percent together, so both round up to 85.
    assert_eq!(share_pct(12_896, 15_172), 85);
    assert_eq!(batch_progress_pct(12_896, 15_172), 85);
    assert_eq!(
        parse_batch_item("12896/15172 · msw@1.3.2"),
        Some((12_896, 15_172, "msw@1.3.2"))
    );
    let (count, name) = split_batch_item("12896/15172 · msw@1.3.2");
    assert_eq!(count.as_deref(), Some("12,896 / 15,172"));
    assert_eq!(name, "msw@1.3.2");
}
