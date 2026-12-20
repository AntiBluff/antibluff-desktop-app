//! Watched-folder walks and `node_modules` directory scanning for npm packages.

use std::fs;
use std::path::Path;

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};
use serde_json::Value;
use walkdir::WalkDir;

use super::manifest::discover_from_package_json;
use crate::discovery::registry::{SeenSpecs, add_item, blank_item};

/// Top-level packages read from one `node_modules` directory.
/// Large app trees (about 1k hoisted packages) must fit; this only stops a runaway directory.
pub(in crate::discovery) const NPM_DIR_CAP: usize = 8192;

/// How far under a watched folder to look for project `node_modules`.
/// `$HOME/Desktop/<group>/<project>/node_modules` is depth 4 from the home directory.
const WATCHED_NPM_MAX_DEPTH: usize = 5;

/// npm targets under one watched folder: nested `node_modules` directories and
/// manifest-only `package.json` files, or only the folder's own `node_modules`/manifest
/// when `nested_projects` is false.
pub(in crate::discovery) fn discover_npm_under(
    folder: &Path,
    nested_projects: bool,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    if !nested_projects {
        let nm = folder.join("node_modules");
        if nm.is_dir() {
            discover_npm_node_modules(
                "Project node_modules",
                &nm,
                items,
                seen,
                NPM_DIR_CAP,
                progress,
            );
        } else {
            let pkg_json = folder.join("package.json");
            if pkg_json.is_file() {
                discover_from_package_json(&pkg_json, items, seen);
            }
        }
        return;
    }

    let walker = WalkDir::new(folder)
        .max_depth(WATCHED_NPM_MAX_DEPTH)
        .follow_links(false)
        .into_iter()
        .filter_entry(include_watched_entry);
    for entry in walker.filter_map(Result::ok) {
        if entry.file_type().is_dir() {
            progress(entry.path(), items.len());
        }
        let name = entry.file_name();
        if name == "node_modules" && entry.path().is_dir() {
            discover_npm_node_modules(
                "Project node_modules",
                entry.path(),
                items,
                seen,
                NPM_DIR_CAP,
                progress,
            );
        } else if name == "package.json"
            && let Some(parent) = entry.path().parent()
            && !parent.join("node_modules").is_dir()
        {
            discover_from_package_json(entry.path(), items, seen);
        }
    }
}

/// Walk filter for the watched-folder walk: keep `node_modules` and `package.json`, keep
/// directories that are not pruned, and skip anything whose parent is a `node_modules`
/// (that directory is processed as one unit).
fn include_watched_entry(entry: &walkdir::DirEntry) -> bool {
    if entry.depth() == 0 {
        return true;
    }
    if entry
        .path()
        .parent()
        .and_then(|parent| parent.file_name())
        .is_some_and(|name| name == "node_modules")
    {
        return false;
    }
    let name = entry.file_name().to_string_lossy();
    if name == "node_modules" || name == "package.json" {
        return true;
    }
    entry.file_type().is_dir() && !is_pruned_dir(&name)
}

/// Directories never worth walking for npm targets (macOS media folders, build output,
/// vendored trees).
fn is_pruned_dir(name: &str) -> bool {
    name.starts_with('.')
        || matches!(
            name,
            "Library"
                | "Applications"
                | "Movies"
                | "Pictures"
                | "Music"
                | "Public"
                | "target"
                | "dist"
                | "build"
                | "coverage"
                | "vendor"
                | "Pods"
                | "DerivedData"
                | "Caches"
        )
}

/// Top-level packages in one `node_modules` directory, including scoped `@org/` children,
/// up to `max_items`.
pub(in crate::discovery) fn discover_npm_node_modules(
    source_label: &str,
    nm_dir: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    max_items: usize,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let Ok(entries) = fs::read_dir(nm_dir) else {
        return;
    };
    let mut count = 0usize;

    for entry in entries.filter_map(Result::ok) {
        if count >= max_items {
            break;
        }
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let dir_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if dir_name.starts_with('.') {
            continue;
        }

        progress(&path, items.len());
        if dir_name.starts_with('@') {
            if let Ok(scoped_entries) = fs::read_dir(&path) {
                for sc in scoped_entries.filter_map(Result::ok) {
                    if count >= max_items {
                        break;
                    }
                    let sc_path = sc.path();
                    progress(&sc_path, items.len());
                    if add_npm_pkg_dir(source_label, &sc_path, items, seen) {
                        count += 1;
                    }
                }
            }
        } else if add_npm_pkg_dir(source_label, &path, items, seen) {
            count += 1;
        }
    }
}

/// Inserts one package directory read from its `package.json`; returns false when the
/// manifest is unreadable or lacks a name and version.
fn add_npm_pkg_dir(
    source_label: &str,
    pkg_dir: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
) -> bool {
    let pkg_json = pkg_dir.join("package.json");
    let Ok(txt) = fs::read_to_string(&pkg_json) else {
        return false;
    };
    let Ok(doc) = serde_json::from_str::<Value>(&txt) else {
        return false;
    };
    let Some(name) = doc.get("name").and_then(Value::as_str) else {
        return false;
    };
    let Some(version) = doc.get("version").and_then(Value::as_str) else {
        return false;
    };

    let spec = format!("npm:{name}@{version}");
    let location = ItemLocation::new(
        pkg_dir.to_string_lossy().into_owned(),
        source_label,
        version,
    );
    add_item(
        items,
        seen,
        spec.clone(),
        blank_item(
            DiscoveredKind::NpmPackage,
            name.to_string(),
            version.to_string(),
            spec,
        ),
        Some(location),
    )
}
