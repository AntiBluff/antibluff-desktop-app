//! Figma desktop plugin discovery from `settings.json`'s `localFileExtensions`.

use std::fs;
use std::path::{Path, PathBuf};

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};
use serde_json::Value;

use super::registry::{SeenSpecs, add_item, blank_item};

/// `settings.json` for the Figma desktop app, per platform.
pub(super) fn candidate_figma_settings_files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Some(home) = dirs::home_dir() else {
        return out;
    };
    #[cfg(target_os = "macos")]
    {
        out.push(home.join("Library/Application Support/Figma/settings.json"));
    }
    #[cfg(target_os = "linux")]
    {
        out.push(home.join(".config/Figma/settings.json"));
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(roaming) = dirs::data_dir() {
            out.push(roaming.join("Figma\\settings.json"));
        }
        let _ = &home;
    }
    out
}

/// Figma desktop's `settings.json` lists plugins imported from disk under `localFileExtensions`
/// (each entry carries the `manifest.json` path). Those are the only Figma plugins whose code
/// is on this machine; published Community plugins are fetched by Figma on demand and never
/// written to disk in a scannable form.
pub(super) fn discover_figma_local_plugins(
    settings: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let Ok(txt) = fs::read_to_string(settings) else {
        return;
    };
    let Ok(doc) = serde_json::from_str::<Value>(&txt) else {
        return;
    };
    for manifest_path in figma_local_manifest_paths(&doc) {
        let manifest_path = PathBuf::from(manifest_path);
        let plugin_dir = if manifest_path.is_dir() {
            manifest_path.clone()
        } else {
            match manifest_path.parent() {
                Some(p) => p.to_path_buf(),
                None => continue,
            }
        };
        let manifest_file = if manifest_path.is_dir() {
            manifest_path.join("manifest.json")
        } else {
            manifest_path.clone()
        };
        if !plugin_dir.is_dir() {
            continue;
        }
        progress(&plugin_dir, items.len());
        let manifest: Option<Value> = fs::read_to_string(&manifest_file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        let dir_name = plugin_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("figma-plugin")
            .to_string();
        let name = manifest
            .as_ref()
            .and_then(|m| m.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or(&dir_name)
            .to_string();
        let plugin_id = manifest.as_ref().and_then(|m| m.get("id")).and_then(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        });
        let version = "local".to_string();
        // Local folder scan: the engine sniffs the manifest shape into the Figma ecosystem and
        // runs the full code analysis, which the `figma:<id>` registry path cannot.
        let spec = plugin_dir.to_string_lossy().to_string();
        let location = ItemLocation::new(spec.clone(), "Figma local plugin", version.clone());
        let display = match plugin_id {
            Some(id) => format!("{} ({})", name, id),
            None => name,
        };
        add_item(
            items,
            seen,
            spec.clone(),
            blank_item(DiscoveredKind::FigmaPlugin, display, version, spec),
            Some(location),
        );
    }
}

/// `localFileExtensions` entries are objects with a `manifestFileId`/`manifestPath`/`path`
/// (the key has changed across Figma releases), or plain path strings.
fn figma_local_manifest_paths(settings: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let Some(list) = settings
        .get("localFileExtensions")
        .and_then(|v| v.as_array())
    else {
        return out;
    };
    for entry in list {
        let path = match entry {
            Value::String(s) => Some(s.clone()),
            Value::Object(map) => [
                "manifestPath",
                "path",
                "manifestFileId",
                "localPath",
                "dirPath",
            ]
            .iter()
            .find_map(|k| map.get(*k).and_then(|v| v.as_str()).map(str::to_string)),
            _ => None,
        };
        if let Some(path) = path
            && (path.starts_with('/') || path.contains(":\\") || path.starts_with('~'))
        {
            let path = match (path.strip_prefix("~/"), dirs::home_dir()) {
                (Some(rest), Some(home)) => home.join(rest).to_string_lossy().to_string(),
                _ => path,
            };
            if !out.contains(&path) {
                out.push(path);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::test_util::scratch_dir;

    #[test]
    fn figma_local_plugins_come_from_settings() {
        let root = scratch_dir("figma");
        let plugin = root.join("my-figma-plugin");
        fs::create_dir_all(&plugin).unwrap();
        fs::write(
            plugin.join("manifest.json"),
            r#"{"name":"Grid Helper","id":"1234567890123456789","api":"1.0.0","main":"code.js","editorType":["figma"]}"#,
        )
        .unwrap();
        fs::write(plugin.join("code.js"), "figma.closePlugin();\n").unwrap();
        let settings = root.join("settings.json");
        fs::write(
            &settings,
            format!(
                r#"{{"localFileExtensions":[{{"manifestPath":"{}"}},"{}","relative/ignored"],"other":1}}"#,
                plugin.join("manifest.json").display(),
                plugin.display()
            ),
        )
        .unwrap();

        let mut items = Vec::new();
        let mut seen = SeenSpecs::new();
        discover_figma_local_plugins(&settings, &mut items, &mut seen, &mut |_, _| {});

        assert_eq!(
            items.len(),
            1,
            "same folder listed twice is one item: {items:?}"
        );
        assert_eq!(items[0].kind, DiscoveredKind::FigmaPlugin);
        assert_eq!(items[0].scan_spec, plugin.to_string_lossy());
        assert_eq!(items[0].name, "Grid Helper (1234567890123456789)");

        // The empty list Figma writes by default yields nothing.
        let mut none = Vec::new();
        let mut seen = SeenSpecs::new();
        fs::write(&settings, r#"{"localFileExtensions":[]}"#).unwrap();
        discover_figma_local_plugins(&settings, &mut none, &mut seen, &mut |_, _| {});
        assert!(none.is_empty());

        let _ = fs::remove_dir_all(&root);
    }
}
