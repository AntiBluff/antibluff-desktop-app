//! Unit tests for target resolution, on-disk detection, and folder targeting.

use super::super::targets::{
    item_target_keys, on_device_target, target_is_on_disk, target_matches_item,
    targets_under_folder,
};
use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};

/// A minimal item of `kind` whose first install location is `path`.
fn item(kind: DiscoveredKind, spec: &str, path: &str) -> DiscoveredItem {
    DiscoveredItem {
        kind,
        name: "x".into(),
        version: "1.0.0".into(),
        source_label: "test".into(),
        location_path: path.into(),
        scan_spec: spec.into(),
        last_verdict: None,
        last_risk_score: None,
        last_scanned_at: None,
        content_hash: None,
        findings: Vec::new(),
        locations: vec![ItemLocation::new(path, "test", "1.0.0")],
    }
}

#[test]
fn an_installed_package_targets_its_on_disk_copy() {
    let dir = tempfile_dir();
    let npm = item(DiscoveredKind::NpmPackage, "npm:lodash@4.17.21", &dir);
    assert_eq!(on_device_target(&npm), format!("npm:{dir}"));

    let pypi = item(DiscoveredKind::PyPiPackage, "pypi:requests==2.31.0", &dir);
    assert_eq!(on_device_target(&pypi), format!("pypi:{dir}"));

    let vscode = item(
        DiscoveredKind::VscodeExtension,
        "vscode:ms-python.python",
        &dir,
    );
    assert_eq!(on_device_target(&vscode), format!("vscode:{dir}"));

    let brew = item(DiscoveredKind::HomebrewPackage, "brew:jq", &dir);
    assert_eq!(on_device_target(&brew), format!("brew:{dir}"));

    let comfy = item(
        DiscoveredKind::ComfyUiPlugin,
        "comfyui:kijai/ComfyUI-KJNodes",
        &dir,
    );
    assert_eq!(on_device_target(&comfy), format!("comfyui:{dir}"));
    assert!(target_is_on_disk(&format!("comfyui:{dir}")));
}

#[test]
fn a_missing_location_falls_back_to_the_registry_spec() {
    let missing = item(
        DiscoveredKind::NpmPackage,
        "npm:lodash@4.17.21",
        "/definitely/not/installed",
    );
    assert_eq!(on_device_target(&missing), "npm:lodash@4.17.21");
    let declared_only = item(DiscoveredKind::NpmPackage, "npm:lodash@4.17.21", "");
    assert_eq!(on_device_target(&declared_only), "npm:lodash@4.17.21");
}

#[test]
fn on_disk_targets_are_recognised_by_prefix_and_by_bare_path() {
    let dir = tempfile_dir();
    let prefixed = format!("npm:{dir}");
    assert!(target_is_on_disk(&prefixed));
    assert!(target_is_on_disk(&dir));
    assert!(
        !target_is_on_disk("npm:lodash@4.17.21"),
        "a registry spec is not on disk"
    );
    assert!(!target_is_on_disk(&format!("npm:{dir}/missing")));
    assert!(!target_is_on_disk("not-a-target-:::"));
}

#[test]
fn a_report_applies_to_the_item_it_was_scanned_for() {
    let dir = tempfile_dir();
    let npm = item(DiscoveredKind::NpmPackage, "npm:lodash@4.17.21", &dir);
    let on_device = on_device_target(&npm);
    assert!(target_matches_item(&on_device, &npm));
    assert!(target_matches_item("npm:lodash@4.17.21", &npm));
    assert!(target_matches_item(&dir, &npm));
    assert!(!target_matches_item("npm:underscore@1.0.0", &npm));
}

#[test]
fn every_target_spelling_a_job_can_use_finds_the_item() {
    let dir = tempfile_dir();
    let mut multi = item(DiscoveredKind::NpmPackage, "npm:lodash@4.17.21", &dir);
    multi.locations.push(ItemLocation::new(
        format!("{dir}/venv-copy"),
        "test",
        "4.17.21",
    ));
    let keys = item_target_keys(&multi);
    // The spec, the install path, the on-device target, and the extra copy.
    assert!(keys.contains(&"npm:lodash@4.17.21".to_string()));
    assert!(keys.contains(&dir));
    assert!(keys.contains(&format!("npm:{dir}")));
    assert!(keys.contains(&format!("{dir}/venv-copy")));
    for key in &keys {
        assert!(target_matches_item(key, &multi), "key {key} must match");
    }
}

#[test]
fn a_folder_scan_targets_the_items_inside_it() {
    let root = tempfile_dir();
    let inside = format!("{root}/node_modules/lodash");
    let sibling = format!("{root}-2/node_modules/lodash");
    // The on-device target needs the copy to exist on disk.
    std::fs::create_dir_all(&inside).unwrap();
    let items = vec![
        item(DiscoveredKind::NpmPackage, "npm:lodash@4.17.21", &inside),
        item(DiscoveredKind::NpmPackage, "npm:lodash@4.17.21", &sibling),
        // A registry-only item has nothing on disk under the folder.
        item(DiscoveredKind::NpmPackage, "npm:underscore@1.0.0", ""),
    ];
    let targets = targets_under_folder(&items, &root);
    assert_eq!(targets, vec![format!("npm:{inside}")]);
}

/// A real temp directory; held for the process lifetime, which is fine for tests.
fn tempfile_dir() -> String {
    let dir = std::env::temp_dir().join(format!(
        "hz-app-targets-{}-{:x}",
        std::process::id(),
        chrono::Utc::now().timestamp_subsec_nanos()
    ));
    let _ = std::fs::create_dir_all(&dir);
    dir.to_string_lossy().to_string()
}
