//! Unit tests for inventory install-location matching, bucketing, and search.

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};

use super::locations::{
    item_in_location, item_place_refs, location_rows, matching_locations, place_summary,
};
use super::model::{InventoryLocationVm, InventoryStatusFilter};

/// A discovered item of the given kind with the given install locations.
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

#[test]
fn a_package_matches_each_folder_it_is_installed_in() {
    let pkg = item(
        DiscoveredKind::NpmPackage,
        vec![
            ItemLocation::new(
                "/Users/me/news_lp/node_modules/lodash",
                "Project node_modules",
                "4.17.21",
            ),
            ItemLocation::new(
                "/Users/me/other/node_modules/lodash",
                "Project node_modules",
                "4.17.21",
            ),
        ],
    );
    assert!(item_in_location(&pkg, "/Users/me/news_lp"));
    assert!(item_in_location(&pkg, "/Users/me/other"));
    assert!(!item_in_location(&pkg, "/Users/me/missing"));
}

#[test]
fn two_copies_in_one_folder_count_as_one_package() {
    let pkg = item(
        DiscoveredKind::NpmPackage,
        vec![
            ItemLocation::new(
                "/Users/me/news_lp/node_modules/lodash",
                "Project node_modules",
                "4.17.21",
            ),
            ItemLocation::new(
                "/Users/me/news_lp/node_modules/foo/node_modules/lodash",
                "Project node_modules",
                "4.17.21",
            ),
        ],
    );
    let rows = location_rows(
        &[pkg],
        Some(DiscoveredKind::NpmPackage),
        InventoryStatusFilter::All,
        None,
    );
    assert_eq!(rows.len(), 1, "{:?}", rows);
    assert_eq!(rows[0].key, "/Users/me/news_lp");
    assert_eq!(rows[0].tip, "1 package · /Users/me/news_lp");
}

#[test]
fn the_package_filter_hides_folders_from_other_sources() {
    let npm = item(
        DiscoveredKind::NpmPackage,
        vec![ItemLocation::new(
            "/Users/me/news_lp/node_modules/lodash",
            "Project node_modules",
            "4.17.21",
        )],
    );
    let python = item(
        DiscoveredKind::PyPiPackage,
        vec![ItemLocation::new(
            "/Users/me/tools/.venv/lib/python3.11/site-packages/requests-2.0.dist-info",
            "Virtualenv PyPI",
            "2.0",
        )],
    );
    let rows = location_rows(
        &[npm, python],
        Some(DiscoveredKind::NpmPackage),
        InventoryStatusFilter::All,
        None,
    );
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].key, "/Users/me/news_lp");
}

#[test]
fn status_filter_hides_folders_with_nothing_in_that_status() {
    let mut clean = item(
        DiscoveredKind::NpmPackage,
        vec![ItemLocation::new(
            "/Users/me/news_lp/node_modules/lodash",
            "Project node_modules",
            "4.17.21",
        )],
    );
    clean.last_verdict = Some("CLEAN".into());
    let mut suspicious = item(
        DiscoveredKind::NpmPackage,
        vec![ItemLocation::new(
            "/Users/me/other/node_modules/left-pad",
            "Project node_modules",
            "1.0.0",
        )],
    );
    suspicious.last_verdict = Some("SUSPICIOUS".into());
    let rows = location_rows(
        &[clean, suspicious],
        None,
        InventoryStatusFilter::Suspicious,
        None,
    );
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].key, "/Users/me/other");
}

#[test]
fn a_selected_folder_names_the_row() {
    let pkg = item(
        DiscoveredKind::NpmPackage,
        vec![
            ItemLocation::new(
                "/Users/me/news_lp/node_modules/lodash",
                "Project node_modules",
                "4.17.21",
            ),
            ItemLocation::new(
                "/Users/me/.nvm/versions/node/v18.20.0/lib/node_modules/lodash",
                "Global npm",
                "4.17.21",
            ),
        ],
    );
    let refs = item_place_refs(&pkg);
    let (label, tip) = place_summary(&pkg, &refs, Some("/Users/me/news_lp"));
    assert_eq!(label, "news_lp");
    assert_eq!(tip, "/Users/me/news_lp/node_modules/lodash");
    let (label, _) = place_summary(&pkg, &refs, None);
    assert_eq!(label, "2 installs");
}

#[test]
fn folder_search_matches_the_name_or_the_path() {
    let rows = vec![
        InventoryLocationVm {
            key: "/Users/me/news_lp".into(),
            label: "news_lp".into(),
            path: "/Users/me/news_lp".into(),
            subtitle: "…/me".into(),
            tip: String::new(),
            count: 12,
        },
        InventoryLocationVm {
            key: "src:Global npm".into(),
            label: "Global npm".into(),
            path: String::new(),
            subtitle: String::new(),
            tip: String::new(),
            count: 40,
        },
    ];
    assert_eq!(matching_locations(&rows, "  NEWS ").len(), 1);
    assert_eq!(matching_locations(&rows, "/users/me/news_lp").len(), 1);
    assert_eq!(matching_locations(&rows, "global").len(), 1);
    assert!(matching_locations(&rows, "nope").is_empty());
}
