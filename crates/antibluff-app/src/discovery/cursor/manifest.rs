//! Cursor and Agent Plugins (`plugin.json`) manifest parsing and classification.

use std::fs;
use std::path::Path;

use serde_json::Value;

/// `(display_name, version)` from the plugin's manifest: `.cursor-plugin/plugin.json` when
/// Cursor wrote its own shape, else a root `plugin.json` with the agent-plugins bundle
/// shape. `None` when the folder carries neither (skills folders, caches, unrelated trees).
pub(super) fn cursor_plugin_identity(plugin_dir: &Path) -> Option<(String, String)> {
    let cursor_manifest = plugin_dir.join(".cursor-plugin").join("plugin.json");
    if let Some(identity) = read_plugin_manifest(&cursor_manifest) {
        return Some(identity);
    }
    let root_manifest = plugin_dir.join("plugin.json");
    let txt = fs::read_to_string(&root_manifest).ok()?;
    let doc: Value = serde_json::from_str(&txt).ok()?;
    if is_agent_plugin_manifest(&doc) {
        return parse_plugin_manifest(&doc);
    }
    None
}

/// Reads and parses `(display_name, version)` from a plugin manifest file.
fn read_plugin_manifest(manifest: &Path) -> Option<(String, String)> {
    let txt = fs::read_to_string(manifest).ok()?;
    let doc: Value = serde_json::from_str(&txt).ok()?;
    parse_plugin_manifest(&doc)
}

/// `(display_name, version)` from a parsed plugin manifest, falling back to `name` and `local`.
fn parse_plugin_manifest(doc: &Value) -> Option<(String, String)> {
    let name = doc
        .get("displayName")
        .or_else(|| doc.get("name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|n| !n.is_empty())?
        .to_string();
    let version = doc
        .get("version")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or("local")
        .to_string();
    Some((name, version))
}

/// Whether a root `plugin.json` has the Agent Plugins (agent-plugins.org) shape Cursor
/// loads. Mirrors the engine's classifier: the standard's `$schema` identifier, or a plugin
/// `name` plus Cursor/Agent-Plugins component keys (`mcpServers`, `skills`, `rules`,
/// `agents`, `commands`, `hooks`, `variables`) in a document that is not an npm
/// `package.json`.
fn is_agent_plugin_manifest(doc: &Value) -> bool {
    let Some(obj) = doc.as_object() else {
        return false;
    };
    if obj
        .get("$schema")
        .and_then(Value::as_str)
        .is_some_and(|s| s.contains("agent-plugins.org"))
    {
        return true;
    }
    if !obj.get("name").is_some_and(Value::is_string) {
        return false;
    }
    const NPM_KEYS: [&str; 5] = [
        "dependencies",
        "devDependencies",
        "scripts",
        "engines",
        "main",
    ];
    if NPM_KEYS.iter().any(|key| obj.contains_key(*key)) {
        return false;
    }
    const PLUGIN_KEYS: [&str; 7] = [
        "mcpServers",
        "skills",
        "rules",
        "agents",
        "commands",
        "hooks",
        "variables",
    ];
    PLUGIN_KEYS.iter().any(|key| obj.contains_key(*key))
}
