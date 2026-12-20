//! Raycast extension discovery from `~/.config/raycast/extensions/` (and macOS Application Support).

use std::fs;
use std::path::{Path, PathBuf};

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};
use serde_json::Value;

use crate::discovery::registry::{SeenSpecs, add_item, blank_item};

/// Candidate directories where Raycast installs extensions on macOS/Linux.
pub(super) fn candidate_raycast_extension_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".config").join("raycast").join("extensions"));
        roots.push(
            home.join("Library")
                .join("Application Support")
                .join("com.raycast.macos")
                .join("extensions"),
        );
    }
    roots
}

/// Discovers installed Raycast extensions inside one extensions root.
pub(super) fn discover_raycast_extensions(
    extensions_root: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let Ok(entries) = fs::read_dir(extensions_root) else {
        return;
    };
    for entry in entries.filter_map(Result::ok).take(300) {
        let ext_dir = entry.path();
        if !ext_dir.is_dir() || entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        progress(&ext_dir, items.len());
        let Some((name, display, version)) = read_raycast_manifest(&ext_dir) else {
            continue;
        };
        let path_str = ext_dir.to_string_lossy().into_owned();
        let spec = if !name.is_empty() {
            format!("raycast:{name}")
        } else {
            path_str.clone()
        };
        let location = ItemLocation::new(path_str, "Raycast extension", version.clone());
        add_item(
            items,
            seen,
            spec.clone(),
            blank_item(DiscoveredKind::RaycastExtension, display, version, spec),
            Some(location),
        );
    }
}

/// `(slug_name, display_name, version)` from `<ext_dir>/package.json`.
fn read_raycast_manifest(ext_dir: &Path) -> Option<(String, String, String)> {
    let text = fs::read_to_string(ext_dir.join("package.json")).ok()?;
    let pkg: Value = serde_json::from_str(&text).ok()?;
    let name = pkg
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("")
        .to_string();
    let title = pkg
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let author = pkg
        .get("author")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let has_commands = pkg
        .get("commands")
        .and_then(Value::as_array)
        .is_some_and(|c| !c.is_empty());
    let has_raycast_dep = ["dependencies", "devDependencies"].iter().any(|k| {
        pkg.get(*k)
            .and_then(Value::as_object)
            .is_some_and(|m| m.contains_key("@raycast/api"))
    });
    if !has_commands && !has_raycast_dep && title.is_none() {
        return None;
    }
    let display = match (title, author) {
        (Some(t), Some(a)) => format!("{t} ({a})"),
        (Some(t), None) => t.to_string(),
        (None, Some(a)) if !name.is_empty() => format!("{name} ({a})"),
        (None, _) if !name.is_empty() => name.clone(),
        _ => ext_dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "raycast-extension".to_string()),
    };
    let version = pkg
        .get("version")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("installed")
        .to_string();
    Some((name, display, version))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::test_util::scratch_dir;

    #[test]
    fn discovers_installed_raycast_extensions() {
        let root = scratch_dir("raycast-exts");
        let ext = root.join("uuid-1234");
        fs::create_dir_all(&ext).unwrap();
        fs::write(
            ext.join("package.json"),
            r#"{
                "name": "linear",
                "title": "Linear",
                "author": "linear",
                "commands": [{"name": "issues", "title": "Issues", "mode": "view"}],
                "dependencies": {"@raycast/api": "^1.80.0"}
            }"#,
        )
        .unwrap();

        let mut items = Vec::new();
        let mut seen = SeenSpecs::new();
        discover_raycast_extensions(&root, &mut items, &mut seen, &mut |_, _| {});

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, DiscoveredKind::RaycastExtension);
        assert_eq!(items[0].name, "Linear (linear)");
        assert_eq!(items[0].scan_spec, "raycast:linear");
        assert_eq!(items[0].location_path, ext.to_string_lossy());
        let _ = fs::remove_dir_all(&root);
    }
}
