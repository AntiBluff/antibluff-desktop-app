//! Cursor Agent Plugin discovery from `~/.cursor/plugins/` (`local/` and marketplace `cache/`).

mod manifest;

#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};

use crate::discovery::registry::{SeenSpecs, add_item, blank_item};
use manifest::cursor_plugin_identity;

/// Cursor installs Agent Plugins under `~/.cursor/plugins/`: `local/<dir>` for plugins
/// imported from disk and `cache/<marketplace>/<dir>` for marketplace checkouts. There is
/// no registry coordinate for a pinned checkout, so the scanned target is the installed
/// folder itself — the engine sniffs `.cursor-plugin/plugin.json` (or an agent-plugins
/// root `plugin.json`) into the Cursor ecosystem and runs the full code analysis on the
/// exact tree the editor loads.
pub(super) fn cursor_plugins_root() -> Option<PathBuf> {
    dirs::home_dir().map(|home| home.join(".cursor").join("plugins"))
}

/// Plugin folders under both `local/` and the marketplace `cache/` tree.
pub(super) fn discover_cursor_plugins(
    plugins_root: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    // `local/<dir>`: each child folder is one plugin tree.
    discover_cursor_plugin_dirs(
        &plugins_root.join("local"),
        "Cursor plugin (local)",
        items,
        seen,
        progress,
    );

    // `cache/<marketplace>/<plugin>/<sha>`: marketplace checkouts, three levels deep.
    // Every directory is probed for a plugin manifest, so a shallower or deeper layout
    // still finds its plugin trees; folders without a manifest are skipped.
    scan_cache_tree(&plugins_root.join("cache"), 0, items, seen, progress);
}

/// Recursively probes the `cache/` tree up to three levels for plugin folders, so
/// shallower or deeper marketplace layouts still yield their plugins.
fn scan_cache_tree(
    dir: &Path,
    depth: u8,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok).take(200) {
        let candidate = entry.path();
        if !candidate.is_dir() || entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        add_cursor_plugin(&candidate, "Cursor plugin (cache)", items, seen, progress);
        scan_cache_tree(&candidate, depth + 1, items, seen, progress);
    }
}

/// Adds each child directory of `root` that carries a plugin manifest.
fn discover_cursor_plugin_dirs(
    root: &Path,
    source_label: &str,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.filter_map(Result::ok).take(200) {
        let plugin_dir = entry.path();
        if !plugin_dir.is_dir() || entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        add_cursor_plugin(&plugin_dir, source_label, items, seen, progress);
    }
}

/// One inventory item per plugin folder. The spec is the folder path, the same local-scan
/// shape Figma plugins use.
fn add_cursor_plugin(
    plugin_dir: &Path,
    source_label: &str,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    progress(plugin_dir, items.len());
    let Some((name, version)) = cursor_plugin_identity(plugin_dir) else {
        return;
    };
    let spec = plugin_dir.to_string_lossy().into_owned();
    let location = ItemLocation::new(spec.clone(), source_label, version.clone());
    add_item(
        items,
        seen,
        spec.clone(),
        blank_item(DiscoveredKind::CursorPlugin, name, version, spec),
        Some(location),
    );
}
