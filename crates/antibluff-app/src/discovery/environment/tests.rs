use antibluff_ipc::DiscoveredKind;

use super::INVENTORY_SOURCES;

/// Every kind a walk can yield has a home in the source list, so every row
/// the home page counts is a row the inventory can show.
#[test]
fn every_discovered_kind_has_an_inventory_source() {
    assert_eq!(
        INVENTORY_SOURCES.len(),
        DiscoveredKind::ALL.len(),
        "a new kind must be listed in INVENTORY_SOURCES"
    );
    for kind in DiscoveredKind::ALL {
        assert!(
            INVENTORY_SOURCES
                .iter()
                .any(|(_, source_kind)| *source_kind == kind),
            "{kind:?} has no inventory source"
        );
    }
}

#[test]
fn discover_environment_skips_disabled_watched_folder_sources() {
    use antibluff_ipc::InventorySettings;
    use tempfile::tempdir;

    let dir = tempdir().unwrap();
    let pkg_dir = dir.path().join("node_modules/left-pad");
    std::fs::create_dir_all(&pkg_dir).unwrap();
    std::fs::write(
        pkg_dir.join("package.json"),
        r#"{"name":"left-pad","version":"1.3.0"}"#,
    )
    .unwrap();

    let mut only_npm = InventorySettings::default();
    for kind in DiscoveredKind::ALL {
        if kind != DiscoveredKind::NpmPackage {
            only_npm.set_enabled(kind, false);
        }
    }
    let watched = [dir.path().to_string_lossy().into_owned()];
    let found = super::discover_environment(&watched, &only_npm);
    assert!(
        found
            .iter()
            .any(|item| item.kind == DiscoveredKind::NpmPackage && item.name == "left-pad")
    );
    assert!(found.iter().all(|item| item.kind == DiscoveredKind::NpmPackage));

    let mut none_enabled = InventorySettings::default();
    for kind in DiscoveredKind::ALL {
        none_enabled.set_enabled(kind, false);
    }
    let empty = super::discover_environment(&watched, &none_enabled);
    assert!(empty.is_empty());
}
