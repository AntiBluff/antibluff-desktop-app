use std::fs;

use super::global::global_npm_dirs;
use super::manifest::usable_dep_version;
use super::walk::discover_npm_under;
use crate::discovery::registry::SeenSpecs;
use crate::discovery::test_util::{scratch_dir, write_pkg};

#[test]
fn accepts_only_exact_pins() {
    assert_eq!(usable_dep_version("1.2.3"), Some("1.2.3"));
    assert_eq!(usable_dep_version("=1.2.3"), Some("1.2.3"));
    assert_eq!(usable_dep_version(" 1.2.3 "), Some("1.2.3"));
}

#[test]
fn rejects_ranges_and_wildcards() {
    for r in [
        "^5.0.0",
        "~1.2.3",
        ">=1.0.0",
        "<2.0.0",
        "1.2.x",
        "1.x",
        "*",
        "latest",
        "1.0.0 || 2.0.0",
        "1.0.0 - 2.0.0",
        "npm:other@1.0.0",
        "github:a/b",
        "file:../x",
        "workspace:*",
        "",
    ] {
        assert_eq!(usable_dep_version(r), None, "should reject {r:?}");
    }
}

#[test]
fn nvm_versions_dir_is_not_treated_as_node_modules() {
    let home = scratch_dir("nvm");
    let version_modules = home.join(".nvm/versions/node/v20.1.0/lib/node_modules/http-server");
    write_pkg(&version_modules, "http-server", "14.1.1");

    let dirs = global_npm_dirs(Some(&home));
    let versions_root = home.join(".nvm/versions/node");
    assert!(
        dirs.iter()
            .any(|path| path.ends_with("v20.1.0/lib/node_modules")),
        "expected the version's lib/node_modules, got {dirs:?}"
    );
    assert!(
        dirs.iter().all(|path| path != &versions_root),
        "the nvm versions directory is not a node_modules root"
    );

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn nested_project_node_modules_are_discovered() {
    let watched = scratch_dir("nested");
    let pkg = watched.join("Desktop/demo/node_modules/left-pad");
    write_pkg(&pkg, "left-pad", "1.3.0");
    let scoped = watched.join("Desktop/demo/node_modules/@scope/pkg");
    write_pkg(&scoped, "@scope/pkg", "2.0.0");

    let mut items = Vec::new();
    let mut seen = SeenSpecs::new();
    discover_npm_under(&watched, true, &mut items, &mut seen, &mut |_, _| {});

    let specs: Vec<_> = items.iter().map(|item| item.scan_spec.as_str()).collect();
    assert!(
        specs.contains(&"npm:left-pad@1.3.0"),
        "missing nested package, got {specs:?}"
    );
    assert!(
        specs.contains(&"npm:@scope/pkg@2.0.0"),
        "missing scoped package, got {specs:?}"
    );

    let _ = fs::remove_dir_all(&watched);
}

#[test]
fn manifest_only_deps_emit_exact_pins_and_skip_ranges() {
    let watched = scratch_dir("manifest");
    let project = watched.join("apps/web");
    fs::create_dir_all(&project).unwrap();
    fs::write(
        project.join("package.json"),
        r#"{"dependencies":{"express":"^4.18.2","left-pad":"1.3.0"},"devDependencies":{"typescript":"~5.4.0","prettier":"=3.2.5"},"optionalDependencies":{"fsevents":"github:user/fsevents"}}"#,
    )
    .unwrap();

    let mut items = Vec::new();
    let mut seen = SeenSpecs::new();
    discover_npm_under(&watched, true, &mut items, &mut seen, &mut |_, _| {});

    let specs: Vec<_> = items.iter().map(|item| item.scan_spec.as_str()).collect();
    // Exact pins (`1.3.0`, `=3.2.5`) are scanned; a manifest *range* does not tell us the
    // resolved version and must not be scanned as its floor (which both scans the wrong
    // version and causes "version not found" failures for never-published floors).
    assert!(specs.contains(&"npm:left-pad@1.3.0"), "{specs:?}");
    assert!(specs.contains(&"npm:prettier@3.2.5"), "{specs:?}");
    assert!(
        !specs.iter().any(|s| s.starts_with("npm:express@")),
        "caret range must not be scanned as a floor: {specs:?}"
    );
    assert!(
        !specs.iter().any(|s| s.starts_with("npm:typescript@")),
        "tilde range must not be scanned as a floor: {specs:?}"
    );
    assert!(
        specs.iter().all(|spec| !spec.contains("fsevents")),
        "git deps are not install specs, got {specs:?}"
    );

    let _ = fs::remove_dir_all(&watched);
}

#[test]
fn same_spec_in_two_projects_is_one_item_with_two_locations() {
    let watched = scratch_dir("locations");
    let a = watched.join("Desktop/app-a/node_modules/left-pad");
    let b = watched.join("Desktop/app-b/node_modules/left-pad");
    write_pkg(&a, "left-pad", "1.3.0");
    write_pkg(&b, "left-pad", "1.3.0");
    // A manifest-only declaration of the same spec must not add a location.
    let c = watched.join("Desktop/app-c");
    fs::create_dir_all(&c).unwrap();
    fs::write(
        c.join("package.json"),
        r#"{"dependencies":{"left-pad":"1.3.0"}}"#,
    )
    .unwrap();

    let mut items = Vec::new();
    let mut seen = SeenSpecs::new();
    discover_npm_under(&watched, true, &mut items, &mut seen, &mut |_, _| {});

    let left_pads: Vec<_> = items
        .iter()
        .filter(|item| item.scan_spec == "npm:left-pad@1.3.0")
        .collect();
    assert_eq!(left_pads.len(), 1, "one inventory row per spec: {items:?}");
    let item = left_pads[0];
    assert_eq!(item.locations.len(), 2, "{:?}", item.locations);
    assert_eq!(item.location_path, item.locations[0].path);
    assert_eq!(item.source_label, item.locations[0].source_label);
    let mut paths: Vec<_> = item.locations.iter().map(|l| l.path.as_str()).collect();
    paths.sort_unstable();
    let mut expected = [
        a.to_string_lossy().to_string(),
        b.to_string_lossy().to_string(),
    ];
    expected.sort();
    assert_eq!(
        paths,
        expected.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert!(
        item.locations
            .iter()
            .all(|l| l.installed_version == "1.3.0")
    );

    let _ = fs::remove_dir_all(&watched);
}
