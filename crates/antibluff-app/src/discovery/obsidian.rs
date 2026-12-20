//! Obsidian community-plugin discovery from each vault's `.obsidian/plugins/`.

use std::fs;
use std::path::{Path, PathBuf};

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};
use serde_json::Value;

use super::registry::{SeenSpecs, add_item, blank_item};

/// Vault paths from Obsidian's `obsidian.json` (`{"vaults":{"<id>":{"path":"...",...}}}`).
pub(super) fn obsidian_vaults(home: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for config in candidate_obsidian_config_files(home) {
        let Ok(txt) = fs::read_to_string(&config) else {
            continue;
        };
        let Ok(doc) = serde_json::from_str::<Value>(&txt) else {
            continue;
        };
        let Some(vaults) = doc.get("vaults").and_then(|v| v.as_object()) else {
            continue;
        };
        for vault in vaults.values() {
            if let Some(path) = vault.get("path").and_then(|p| p.as_str()) {
                let path = PathBuf::from(path);
                if path.is_dir() && !out.contains(&path) {
                    out.push(path);
                }
            }
        }
    }
    out
}

/// `obsidian.json` config locations per platform, including Flatpak and Snap layouts.
fn candidate_obsidian_config_files(home: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(target_os = "macos")]
    {
        out.push(home.join("Library/Application Support/obsidian/obsidian.json"));
    }
    #[cfg(target_os = "linux")]
    {
        out.push(home.join(".config/obsidian/obsidian.json"));
        out.push(home.join(".var/app/md.obsidian.Obsidian/config/obsidian/obsidian.json"));
        out.push(home.join("snap/obsidian/current/.config/obsidian/obsidian.json"));
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(roaming) = dirs::data_dir() {
            out.push(roaming.join("obsidian\\obsidian.json"));
        }
        let _ = home;
    }
    out
}

/// One inventory item per `.obsidian/plugins/<id>/manifest.json`. The plugin id is what the
/// community registry keys on, so the spec is `obsidian:<id>@<version>` and the vault
/// plugin directory is the install location listed in inventory.
pub(super) fn discover_obsidian_vault(
    vault: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let plugins_dir = vault.join(".obsidian/plugins");
    let Ok(entries) = fs::read_dir(&plugins_dir) else {
        return;
    };
    let vault_name = vault
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("vault")
        .to_string();
    let source_label = format!("Obsidian vault \"{}\"", vault_name);
    for entry in entries.filter_map(Result::ok).take(500) {
        let plugin_dir = entry.path();
        if !plugin_dir.is_dir() {
            continue;
        }
        progress(&plugin_dir, items.len());
        let Ok(txt) = fs::read_to_string(plugin_dir.join("manifest.json")) else {
            continue;
        };
        let Ok(doc) = serde_json::from_str::<Value>(&txt) else {
            continue;
        };
        let dir_name = plugin_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let id = doc
            .get("id")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| dir_name.clone());
        if id.is_empty() {
            continue;
        }
        let name = doc
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or(&id)
            .to_string();
        let version = doc
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();
        let spec = format!("obsidian:{}@{}", id, version);
        let location = ItemLocation::new(
            plugin_dir.to_string_lossy().to_string(),
            source_label.clone(),
            version.clone(),
        );
        let display = if name == id {
            name
        } else {
            format!("{} ({})", name, id)
        };
        add_item(
            items,
            seen,
            spec.clone(),
            blank_item(DiscoveredKind::ObsidianPlugin, display, version, spec),
            Some(location),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::test_util::scratch_dir;

    #[test]
    fn obsidian_vault_plugins_become_registry_specs() {
        let vault = scratch_dir("obsidian");
        let dataview = vault.join(".obsidian/plugins/dataview");
        fs::create_dir_all(&dataview).unwrap();
        fs::write(
            dataview.join("manifest.json"),
            r#"{"id":"dataview","name":"Dataview","version":"0.5.64","minAppVersion":"0.13.11","isDesktopOnly":false}"#,
        )
        .unwrap();
        fs::write(dataview.join("main.js"), "// bundle").unwrap();
        fs::write(dataview.join("data.json"), "{}").unwrap();
        // A folder without a manifest is not a plugin.
        fs::create_dir_all(vault.join(".obsidian/plugins/.DS_Store_dir")).unwrap();

        let mut items = Vec::new();
        let mut seen = SeenSpecs::new();
        discover_obsidian_vault(&vault, &mut items, &mut seen, &mut |_, _| {});

        assert_eq!(items.len(), 1, "{items:?}");
        let item = &items[0];
        assert_eq!(item.kind, DiscoveredKind::ObsidianPlugin);
        assert_eq!(item.scan_spec, "obsidian:dataview@0.5.64");
        assert_eq!(item.name, "Dataview (dataview)");
        assert_eq!(item.version, "0.5.64");
        assert_eq!(item.locations.len(), 1);
        assert_eq!(item.locations[0].path, dataview.to_string_lossy());
        assert!(item.source_label.contains("Obsidian vault"));

        let _ = fs::remove_dir_all(&vault);
    }
}
