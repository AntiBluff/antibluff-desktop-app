//! Unit tests for the finding window's pure helpers: advisory prose and title
//! splitting, list stepping, confidence mapping, and install counts.

use super::places::{places_summary, unique_review_locations};
use super::vm::{
    ReviewLocation, confidence_percent, finding_list_label, plain_text, stepped_index,
};

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};

/// One review location at `path` with the tests' shared source label.
fn place(path: &str) -> ReviewLocation {
    ReviewLocation {
        path: path.to_string(),
        source_label: "Project node_modules".to_string(),
    }
}

#[test]
fn advisory_markdown_reads_as_prose() {
    let raw = "node-tar: DoS via unlimited input — ### Summary A **Decompression/parse DoS** \
               vulnerability in `node-tar` allows an attacker. ### Details The `node-tar` library";
    assert_eq!(
        plain_text(raw),
        "node-tar: DoS via unlimited input — Summary A Decompression/parse DoS vulnerability \
         in node-tar allows an attacker. Details The node-tar library"
    );
    assert_eq!(plain_text("plain words stay"), "plain words stay");
}

#[test]
fn arrows_step_through_the_issue_list_and_stop_at_the_ends() {
    assert_eq!(stepped_index(0, 32, -1), None);
    assert_eq!(stepped_index(0, 32, 1), Some(1));
    assert_eq!(stepped_index(4, 32, -1), Some(3));
    assert_eq!(stepped_index(31, 32, 1), None);
    assert_eq!(stepped_index(0, 0, 1), None);
    assert_eq!(stepped_index(0, 1, 1), None);
}

#[test]
fn confidence_labels_become_percentages() {
    assert_eq!(confidence_percent("HIGH"), Some(90));
    assert_eq!(confidence_percent("medium"), Some(70));
    assert_eq!(confidence_percent("LOW"), Some(40));
    assert_eq!(confidence_percent("82%"), Some(82));
    assert_eq!(confidence_percent(""), None);
}

#[test]
fn advisory_titles_split_into_id_and_package() {
    let (id, package) =
        finding_list_label("GHSA-23hp-3jrh-7fpw in tar@6.2.1 (bundled/declared dependency)");
    assert_eq!(id, "GHSA-23hp-3jrh-7fpw");
    assert_eq!(package, "tar@6.2.1");
}

#[test]
fn prose_titles_stay_on_one_line() {
    let (title, package) =
        finding_list_label("Hollow npm Stub / Placeholder Package (Zero Code Files)");
    assert_eq!(
        title,
        "Hollow npm Stub / Placeholder Package (Zero Code Files)"
    );
    assert_eq!(package, "");
}

#[test]
fn duplicate_install_paths_count_once() {
    let path = "/Users/me/news_lp/node_modules/lodash";
    let item = DiscoveredItem {
        kind: DiscoveredKind::NpmPackage,
        name: "lodash".into(),
        version: "4.17.21".into(),
        source_label: "Project node_modules".into(),
        location_path: path.into(),
        scan_spec: "npm:lodash@4.17.21".into(),
        last_verdict: None,
        last_risk_score: None,
        last_scanned_at: None,
        content_hash: None,
        findings: Vec::new(),
        locations: vec![
            ItemLocation::new(path, "Project node_modules", "4.17.21"),
            ItemLocation::new(path, "Project node_modules", "4.17.21"),
            ItemLocation::new(
                "/Users/me/.yarn/global/node_modules/lodash",
                "Global npm",
                "4.17.21",
            ),
        ],
    };
    let locations = unique_review_locations(&item);
    assert_eq!(locations.len(), 2);
    assert_eq!(places_summary(&locations), "2 installs");
}

#[test]
fn several_installs_are_counted_without_paths() {
    let locations = vec![
        place("/Users/me/news_lp/node_modules/lodash"),
        place("/Users/me/avatarai.web/frontend/node_modules/lodash"),
        place("/Users/me/.yarn/global/node_modules/lodash"),
    ];
    assert_eq!(places_summary(&locations), "3 installs");
    assert_eq!(
        places_summary(&[place("/Users/me/news_lp/node_modules/lodash")]),
        "news_lp"
    );
}
