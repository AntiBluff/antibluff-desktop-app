//! Insomnia plugin discovery from the app's `plugins/` directory.

use std::fs;
use std::path::{Path, PathBuf};

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};
use serde_json::Value;

use super::registry::{SeenSpecs, add_item, blank_item};

/// Insomnia's `plugins/` directory per platform, including Flatpak and Snap layouts.
pub(super) fn candidate_insomnia_plugin_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Some(home) = dirs::home_dir() else {
        return out;
    };
    #[cfg(target_os = "macos")]
    {
        out.push(home.join("Library/Application Support/Insomnia/plugins"));
    }
    #[cfg(target_os = "linux")]
    {
        out.push(home.join(".config/Insomnia/plugins"));
        out.push(home.join(".var/app/rest.insomnia.Insomnia/config/Insomnia/plugins"));
        out.push(home.join("snap/insomnia/current/.config/Insomnia/plugins"));
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(roaming) = dirs::data_dir() {
            out.push(roaming.join("Insomnia\\plugins"));
        }
        let _ = &home;
    }
    out
}

/// Each `<plugins>/<dir>/package.json` with an `insomnia` block is a plugin. The spec is the
/// npm coordinate (`insomnia:<name>@<version>`), which the engine resolves through the npm
/// registry; the install directory is compared with the npm tree-hash profile.
pub(super) fn discover_insomnia_plugins(
    plugins_dir: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let Ok(entries) = fs::read_dir(plugins_dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok).take(200) {
        let plugin_dir = entry.path();
        let dir_name = plugin_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if !plugin_dir.is_dir() || dir_name.starts_with('.') {
            continue;
        }
        progress(&plugin_dir, items.len());
        let Ok(txt) = fs::read_to_string(plugin_dir.join("package.json")) else {
            continue;
        };
        let Ok(doc) = serde_json::from_str::<Value>(&txt) else {
            continue;
        };
        let Some(name) = doc.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let version = doc
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let display = doc
            .get("insomnia")
            .and_then(|i| i.get("displayName").or_else(|| i.get("name")))
            .and_then(|v| v.as_str())
            .filter(|d| !d.is_empty() && *d != name)
            .map(|d| format!("{} ({})", d, name))
            .unwrap_or_else(|| name.to_string());
        let spec = format!("insomnia:{}@{}", name, version);
        let location = ItemLocation::new(
            plugin_dir.to_string_lossy().to_string(),
            "Insomnia plugin",
            version.to_string(),
        );
        add_item(
            items,
            seen,
            spec.clone(),
            blank_item(
                DiscoveredKind::InsomniaPlugin,
                display,
                version.to_string(),
                spec,
            ),
            Some(location),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::test_util::scratch_dir;

    #[test]
    fn insomnia_plugins_use_npm_coordinates() {
        let plugins = scratch_dir("insomnia");
        let dir = plugins.join("insomnia-plugin-xdebug");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("package.json"),
            r#"{"name":"insomnia-plugin-xdebug","version":"1.0.3","insomnia":{"name":"xdebug","displayName":"XDebug Session"}}"#,
        )
        .unwrap();
        // A non-plugin directory (no package.json) is ignored.
        fs::create_dir_all(plugins.join("scratch")).unwrap();

        let mut items = Vec::new();
        let mut seen = SeenSpecs::new();
        discover_insomnia_plugins(&plugins, &mut items, &mut seen, &mut |_, _| {});

        assert_eq!(items.len(), 1, "{items:?}");
        assert_eq!(items[0].kind, DiscoveredKind::InsomniaPlugin);
        assert_eq!(items[0].scan_spec, "insomnia:insomnia-plugin-xdebug@1.0.3");
        assert_eq!(items[0].name, "XDebug Session (insomnia-plugin-xdebug)");

        let _ = fs::remove_dir_all(&plugins);
    }
}
