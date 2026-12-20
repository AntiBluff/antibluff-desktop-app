//! Unit tests for inventory filtering, status counts, and sorting.

use super::filters::{location_rows, sort_inventory_items, status_option_counts};
use super::model::{
    InventorySort, InventoryStatusFilter, SOURCES, STATUS_FILTERS, default_inventory_source,
};
use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};
use chrono::{Duration, TimeZone, Utc};

fn item(kind: DiscoveredKind, locations: Vec<ItemLocation>) -> DiscoveredItem {
    DiscoveredItem {
        kind,
        name: "lodash".into(),
        version: "4.17.21".into(),
        source_label: locations
            .first()
            .map(|loc| loc.source_label.clone())
            .unwrap_or_default(),
        location_path: locations
            .first()
            .map(|loc| loc.path.clone())
            .unwrap_or_default(),
        scan_spec: "npm:lodash@4.17.21".into(),
        last_verdict: None,
        last_risk_score: None,
        last_scanned_at: None,
        content_hash: None,
        findings: Vec::new(),
        locations,
    }
}

fn named(name: &str, version: &str) -> DiscoveredItem {
    let mut pkg = item(DiscoveredKind::NpmPackage, vec![]);
    pkg.name = name.into();
    pkg.version = version.into();
    pkg
}

#[test]
fn not_scanned_matches_rows_without_a_verdict_and_only_those() {
    let never = item(
        DiscoveredKind::NpmPackage,
        vec![ItemLocation::new(
            "/Users/me/news_lp/node_modules/lodash",
            "Project node_modules",
            "4.17.21",
        )],
    );
    let mut failed = item(
        DiscoveredKind::NpmPackage,
        vec![ItemLocation::new(
            "/Users/me/other/node_modules/left-pad",
            "Project node_modules",
            "1.0.0",
        )],
    );
    failed.last_verdict = Some(antibluff_ipc::SCAN_FAILED_VERDICT.into());
    let mut clean = item(
        DiscoveredKind::NpmPackage,
        vec![ItemLocation::new(
            "/Users/me/clean/node_modules/right-pad",
            "Project node_modules",
            "1.0.0",
        )],
    );
    clean.last_verdict = Some("CLEAN".into());

    let not_scanned = InventoryStatusFilter::NotScanned;
    assert!(not_scanned.matches(&never));
    assert!(not_scanned.matches(&failed));
    assert!(!not_scanned.matches(&clean));
    assert!(!InventoryStatusFilter::Clean.matches(&never));
    assert!(!InventoryStatusFilter::LowRisk.matches(&failed));
    assert!(!InventoryStatusFilter::Attention.matches(&failed));

    let items = [never, failed, clean];
    let counts = status_option_counts(&items, None, None);
    let not_scanned_index = STATUS_FILTERS
        .iter()
        .position(|(label, _)| *label == "Not scanned")
        .expect("the Not scanned option exists");
    assert_eq!(counts[not_scanned_index], 2);

    let rows = location_rows(&items, None, not_scanned, None);
    let keys: Vec<&String> = rows.iter().map(|row| &row.key).collect();
    assert_eq!(keys, ["/Users/me/news_lp", "/Users/me/other"]);

    assert_eq!(not_scanned.as_key(), "not_scanned");
    assert_eq!(
        InventoryStatusFilter::from_key("not_scanned"),
        InventoryStatusFilter::NotScanned
    );
}

#[test]
fn sources_are_listed_alphabetically_and_extensions_is_first() {
    let labels: Vec<String> = SOURCES
        .iter()
        .map(|(label, _)| label.to_ascii_lowercase())
        .collect();
    let mut sorted = labels.clone();
    sorted.sort();
    assert_eq!(labels, sorted);
    assert_eq!(default_inventory_source(), DiscoveredKind::BrowserExtension);
    assert_ne!(SOURCES[0].1, DiscoveredKind::NpmPackage);
}

#[test]
fn name_sort_is_case_insensitive_and_breaks_ties_on_version() {
    let items = [
        named("Beta", "1.0"),
        named("alpha", "2.0"),
        named("Alpha", "1.0"),
        named("beta", "0.1"),
    ];
    let mut asc: Vec<&DiscoveredItem> = items.iter().collect();
    sort_inventory_items(&mut asc, InventorySort::NameAsc);
    let asc_order: Vec<String> = asc
        .iter()
        .map(|item| format!("{} {}", item.name, item.version))
        .collect();
    assert_eq!(
        asc_order,
        vec!["Alpha 1.0", "alpha 2.0", "beta 0.1", "Beta 1.0"]
    );

    let mut desc: Vec<&DiscoveredItem> = items.iter().collect();
    sort_inventory_items(&mut desc, InventorySort::NameDesc);
    let desc_order: Vec<String> = desc
        .iter()
        .map(|item| format!("{} {}", item.name, item.version))
        .collect();
    assert_eq!(desc_order, asc_order.into_iter().rev().collect::<Vec<_>>());
    assert_eq!(
        InventorySort::from_key("name_desc"),
        InventorySort::NameDesc
    );
    assert_eq!(
        InventorySort::from_key("scanned_desc"),
        InventorySort::ScannedDesc
    );
    assert_eq!(
        InventorySort::from_key("scanned_asc"),
        InventorySort::ScannedAsc
    );
    assert_eq!(InventorySort::from_key("").as_key(), "name_asc");
}

#[test]
fn last_scanned_sort_orders_timestamps_with_unscanned_last() {
    let base = Utc.with_ymd_and_hms(2026, 12, 8, 12, 0, 0).unwrap();
    let mut oldest = named("zeta", "1.0");
    oldest.last_scanned_at = Some(base - Duration::hours(5));
    let mut newest = named("beta", "1.0");
    newest.last_scanned_at = Some(base - Duration::minutes(2));
    let mut same_time = named("alpha", "1.0");
    same_time.last_scanned_at = newest.last_scanned_at;
    let never_b = named("delta", "1.0");
    let never_a = named("charlie", "1.0");

    let items = [oldest, newest, same_time, never_b, never_a];

    let mut desc: Vec<&DiscoveredItem> = items.iter().collect();
    sort_inventory_items(&mut desc, InventorySort::ScannedDesc);
    let desc_names: Vec<&str> = desc.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(
        desc_names,
        vec!["alpha", "beta", "zeta", "charlie", "delta"]
    );

    let mut asc: Vec<&DiscoveredItem> = items.iter().collect();
    sort_inventory_items(&mut asc, InventorySort::ScannedAsc);
    let asc_names: Vec<&str> = asc.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(asc_names, vec!["zeta", "alpha", "beta", "charlie", "delta"]);

    assert_eq!(
        InventorySort::NameAsc.toggle_scanned(),
        InventorySort::ScannedDesc
    );
    assert_eq!(
        InventorySort::ScannedDesc.toggle_scanned(),
        InventorySort::ScannedAsc
    );
    assert_eq!(
        InventorySort::ScannedAsc.toggle_scanned(),
        InventorySort::ScannedDesc
    );
    assert_eq!(
        InventorySort::ScannedDesc.toggle_name(),
        InventorySort::NameAsc
    );
}
