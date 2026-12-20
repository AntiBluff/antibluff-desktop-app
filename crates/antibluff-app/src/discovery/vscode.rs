//! VS Code / Cursor IDE extension discovery from each editor's `extensions/` directory.

use std::fs;
use std::path::{Path, PathBuf};

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};
use serde_json::Value;

use super::registry::{SeenSpecs, add_item, blank_item};

/// Extension roots per editor, as `(label, root)`. VS Code (and its forks) keep installed
/// extensions in `~/.vscode*/extensions`, each unpacked `.vsix` in its own
/// `<publisher>.<name>-<version>` folder. Cursor is a VS Code fork and installs the same
/// packages into `~/.cursor/extensions`, so its extensions are scanned as VS Code
/// extensions too — one spec dedupes a package installed in both editors.
pub(super) fn candidate_vscode_extension_roots() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let Some(home) = dirs::home_dir() else {
        return out;
    };
    out.push(("VS Code".to_string(), home.join(".vscode/extensions")));
    out.push((
        "VS Code Insiders".to_string(),
        home.join(".vscode-insiders/extensions"),
    ));
    out.push(("Cursor".to_string(), home.join(".cursor/extensions")));
    out
}

/// One inventory item per installed extension. The spec is the registry coordinate
/// (`vscode:<publisher>.<name>@<version>`), which the engine resolves to the full `.vsix`
/// from the Visual Studio Marketplace with an Open VSX fallback — the same way installed
/// npm, Obsidian, and Insomnia packages map to their registry specs. The install folder is
/// the location listed in inventory; the same extension under several editors merges into
/// one row.
pub(super) fn discover_vscode_extensions_in_root(
    root_label: &str,
    ext_root: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let Ok(entries) = fs::read_dir(ext_root) else {
        return;
    };
    let source_label = format!("{} extensions", root_label);
    for entry in entries.filter_map(Result::ok).take(500) {
        let dir = entry.path();
        let dir_name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        // `extensions.json`, `.obsolete`, and partial downloads are not extension folders.
        if !dir.is_dir() || dir_name.starts_with('.') {
            continue;
        }
        progress(&dir, items.len());
        let Some((publisher, ext_name, version, display)) =
            read_installed_extension(&dir, &dir_name)
        else {
            continue;
        };
        let spec = format!("vscode:{}.{}@{}", publisher, ext_name, version);
        let location = ItemLocation::new(
            dir.to_string_lossy().to_string(),
            source_label.clone(),
            version.clone(),
        );
        add_item(
            items,
            seen,
            spec.clone(),
            blank_item(DiscoveredKind::VscodeExtension, display, version, spec),
            Some(location),
        );
    }
}

/// Publisher from an install folder named `<publisher>.<name>-<version>`, accepted only when
/// the name after the first dot matches the `package.json` name. A folder whose first dot
/// sits inside the version (`no-publisher-1.0.0`) is rejected.
fn publisher_from_dir_name(dir_name: &str, ext_name: &str) -> Option<String> {
    let (candidate, rest) = dir_name.split_once('.')?;
    if candidate.is_empty() || !rest.starts_with(&format!("{}-", ext_name)) {
        return None;
    }
    Some(candidate.to_string())
}

/// `(publisher, name, version, display)` from an installed extension folder's
/// `package.json`. A folder without a usable `name`/`version`/`publisher` triple (theme
/// leftovers, partial installs) is not scannable through the registry and is skipped.
fn read_installed_extension(
    dir: &Path,
    dir_name: &str,
) -> Option<(String, String, String, String)> {
    let txt = fs::read_to_string(dir.join("package.json")).ok()?;
    let doc: Value = serde_json::from_str(&txt).ok()?;
    let ext_name = doc.get("name").and_then(|v| v.as_str())?.trim().to_string();
    let version = doc
        .get("version")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|v| !v.is_empty())?
        .to_string();
    // Cursor/VS Code record the publisher in `package.json`; older installs only carry it
    // in the folder name (`<publisher>.<name>-<version>`).
    let publisher = doc
        .get("publisher")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .or_else(|| publisher_from_dir_name(dir_name, &ext_name))?;
    if ext_name.is_empty() || publisher.is_empty() {
        return None;
    }
    let display_name = doc
        .get("displayName")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|d| !d.is_empty() && *d != ext_name);
    let display = match display_name {
        Some(d) => format!("{} ({}.{})", d, publisher, ext_name),
        None => format!("{}.{}", publisher, ext_name),
    };
    Some((publisher, ext_name, version, display))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::test_util::scratch_dir;

    #[test]
    fn installed_extensions_map_to_vscode_registry_specs() {
        let root = scratch_dir("vscode");
        let ext = root.join("aaron-bond.better-comments-3.2.0");
        fs::create_dir_all(&ext).unwrap();
        fs::write(
            ext.join("package.json"),
            r#"{"name":"better-comments","publisher":"aaron-bond","version":"3.2.0","displayName":"Better Comments","engines":{"vscode":"^1.0.0"}}"#,
        )
        .unwrap();
        // A folder without a package.json is not an extension.
        fs::create_dir_all(root.join(".obsolete")).unwrap();
        fs::write(root.join("extensions.json"), "[]").unwrap();

        let mut items = Vec::new();
        let mut seen = SeenSpecs::new();
        discover_vscode_extensions_in_root("VS Code", &root, &mut items, &mut seen, &mut |_, _| {});

        assert_eq!(items.len(), 1, "{items:?}");
        let item = &items[0];
        assert_eq!(item.kind, DiscoveredKind::VscodeExtension);
        assert_eq!(item.scan_spec, "vscode:aaron-bond.better-comments@3.2.0");
        assert_eq!(item.name, "Better Comments (aaron-bond.better-comments)");
        assert_eq!(item.version, "3.2.0");
        assert_eq!(item.source_label, "VS Code extensions");
        assert_eq!(item.locations.len(), 1);

        // The same extension installed under Cursor is the same registry spec: one row,
        // both places listed on it.
        let cursor_root = scratch_dir("cursor-exts");
        let cursor_ext = cursor_root.join("aaron-bond.better-comments-3.2.0-universal");
        fs::create_dir_all(&cursor_ext).unwrap();
        fs::write(
            cursor_ext.join("package.json"),
            r#"{"name":"better-comments","publisher":"aaron-bond","version":"3.2.0","displayName":"Better Comments"}"#,
        )
        .unwrap();
        discover_vscode_extensions_in_root(
            "Cursor",
            &cursor_root,
            &mut items,
            &mut seen,
            &mut |_, _| {},
        );

        assert_eq!(items.len(), 1, "same spec merges into one row: {items:?}");
        let merged = &items[0];
        assert_eq!(merged.kind, DiscoveredKind::VscodeExtension);
        assert_eq!(merged.source_label, "VS Code extensions");
        assert_eq!(merged.locations.len(), 2, "{merged:?}");
        assert!(
            merged
                .locations
                .iter()
                .any(|l| l.source_label == "Cursor extensions")
        );

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&cursor_root);
    }

    #[test]
    fn extensions_without_a_publisher_are_skipped() {
        let root = scratch_dir("vscode-nopub");
        let ext = root.join("no-publisher-1.0.0");
        fs::create_dir_all(&ext).unwrap();
        fs::write(
            ext.join("package.json"),
            r#"{"name":"no-publisher","version":"1.0.0"}"#,
        )
        .unwrap();

        let mut items = Vec::new();
        let mut seen = SeenSpecs::new();
        discover_vscode_extensions_in_root("VS Code", &root, &mut items, &mut seen, &mut |_, _| {});

        assert!(items.is_empty(), "{items:?}");
        let _ = fs::remove_dir_all(&root);
    }
}
