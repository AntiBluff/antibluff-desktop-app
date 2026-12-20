use std::fs;

use antibluff_ipc::DiscoveredKind;

use super::discover_cursor_plugins;
use crate::discovery::registry::SeenSpecs;
use crate::discovery::test_util::scratch_dir;

#[test]
fn cursor_local_and_cached_plugins_become_folder_specs() {
    let root = scratch_dir("cursor-plugins");
    let local = root.join("local").join("dodo-agent-plugin");
    fs::create_dir_all(local.join(".cursor-plugin")).unwrap();
    fs::write(
        local.join(".cursor-plugin").join("plugin.json"),
        r#"{"name":"dodopayments","displayName":"Dodo Payments","version":"0.5.0","description":"Dodo Payments tools"}"#,
    )
    .unwrap();

    // A marketplace cache checkout: cache/<market>/<plugin>/<sha>.
    let sha = "e4856d5f871fb9c347db2ce8e5a96f6513393d11";
    let cached = root
        .join("cache")
        .join("cursor-public")
        .join("sanity")
        .join(sha);
    fs::create_dir_all(cached.join(".cursor-plugin")).unwrap();
    fs::write(
        cached.join(".cursor-plugin").join("plugin.json"),
        r#"{"name":"sanity","version":"1.0.0"}"#,
    )
    .unwrap();

    // Neither a Cursor manifest nor an agent-plugins bundle: not a plugin.
    let plain = root.join("local").join("notes");
    fs::create_dir_all(&plain).unwrap();
    fs::write(plain.join("readme.md"), "hi").unwrap();

    let mut items = Vec::new();
    let mut seen = SeenSpecs::new();
    discover_cursor_plugins(&root, &mut items, &mut seen, &mut |_, _| {});

    assert_eq!(items.len(), 2, "{items:?}");
    let dodo = items
        .iter()
        .find(|i| i.scan_spec == local.to_string_lossy())
        .expect("local plugin row");
    assert_eq!(dodo.kind, DiscoveredKind::CursorPlugin);
    assert_eq!(dodo.name, "Dodo Payments");
    assert_eq!(dodo.version, "0.5.0");
    assert_eq!(dodo.source_label, "Cursor plugin (local)");
    let sanity = items
        .iter()
        .find(|i| i.scan_spec == cached.to_string_lossy())
        .expect("cache plugin row");
    assert_eq!(sanity.kind, DiscoveredKind::CursorPlugin);
    assert_eq!(sanity.name, "sanity");
    assert_eq!(sanity.source_label, "Cursor plugin (cache)");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn an_agent_plugins_bundle_without_cursor_dir_is_a_plugin() {
    let root = scratch_dir("cursor-agent-plugins");
    let bundle = root.join("local").join("standalone-bundle");
    fs::create_dir_all(&bundle).unwrap();
    fs::write(
        bundle.join("plugin.json"),
        r#"{"$schema":"https://agent-plugins.org/schemas/1.0.0/plugin.schema.json","name":"standalone","version":"0.1.0","mcpServers":{"api":{"command":"npx"}}}"#,
    )
    .unwrap();

    let mut items = Vec::new();
    let mut seen = SeenSpecs::new();
    discover_cursor_plugins(&root, &mut items, &mut seen, &mut |_, _| {});

    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0].kind, DiscoveredKind::CursorPlugin);
    assert_eq!(items[0].version, "0.1.0");
    assert_eq!(items[0].scan_spec, bundle.to_string_lossy().to_string());

    let _ = fs::remove_dir_all(&root);
}
