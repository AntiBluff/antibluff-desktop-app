//! Choosing the scan target for a discovered item.
//!
//! An installed package is scanned where it is installed: the item's first on-disk location,
//! named with the ecosystem prefix that gives it the right manifest rules (`npm:<path>`,
//! `pypi:<path>`, `vscode:<path>`, …). Nothing is downloaded for it — the engine's local
//! fetcher inventories the directory in place, and the metadata-only registry lookup keeps
//! the provenance signals alive. An item with no install location left (a manifest-declared
//! dependency, a remote registry entry) falls back to its registry spec, which the engine
//! fetches from the public registry. A watched folder is never a target itself: the Shield's
//! per-folder scan submits the targets of the items discovered inside it
//! ([`targets_under_folder`]).

use std::path::Path;

use antibluff_ipc::{DiscoveredItem, DiscoveredKind};

/// The target string to submit for a discovered item.
pub fn on_device_target(item: &DiscoveredItem) -> String {
    let path = item.location_path.as_str();
    let on_disk = (!path.is_empty() && Path::new(path).exists()).then_some(path);
    let Some(path) = on_disk else {
        return item.scan_spec.clone();
    };
    let prefix = match item.kind {
        DiscoveredKind::NpmPackage => "npm",
        DiscoveredKind::PyPiPackage => "pypi",
        DiscoveredKind::HomebrewPackage => "brew",
        DiscoveredKind::BrowserExtension => "ext",
        DiscoveredKind::ObsidianPlugin => "obsidian",
        DiscoveredKind::OhMyZshPlugin => "omz",
        DiscoveredKind::InsomniaPlugin => "insomnia",
        DiscoveredKind::FigmaPlugin => "figma",
        DiscoveredKind::VscodeExtension => "vscode",
        DiscoveredKind::CursorPlugin => "cursor",
        DiscoveredKind::RaycastExtension => "raycast",
        DiscoveredKind::NeovimPlugin => "nvim",
        DiscoveredKind::ComfyUiPlugin => "comfyui",
    };
    format!("{prefix}:{path}")
}

/// Every ecosystem prefix the engine understands as "this on-disk copy, with my rules".
const ECO_PREFIXES: &[&str] = &[
    "npm",
    "pypi",
    "pip",
    "brew",
    "homebrew",
    "ext",
    "extension",
    "crx",
    "obsidian",
    "omz",
    "ohmyzsh",
    "oh-my-zsh",
    "insomnia",
    "figma",
    "vscode",
    "vsix",
    "vs",
    "visualstudio",
    "openvsx",
    "cursor",
    "raycast",
    "nvim",
    "neovim",
    "comfyui",
    "comfy",
];

/// Whether a target string names something that exists on this disk: a bare existing path,
/// or an ecosystem-prefixed existing path. On-disk targets are scanned in place; everything
/// else is a registry spec the engine fetches.
pub fn target_is_on_disk(target: &str) -> bool {
    if Path::new(target).exists() {
        return true;
    }
    match target.split_once(':') {
        Some((prefix, rest)) => {
            ECO_PREFIXES.contains(&prefix) && !rest.is_empty() && Path::new(rest).exists()
        }
        None => false,
    }
}

/// Every target string a job may name this item by: its registry spec, its on-device
/// target, and every install-location path. Report application and the inventory row
/// marks both match through this one list, so a job submitted under any of these
/// spellings finds its item.
pub fn item_target_keys(item: &DiscoveredItem) -> Vec<String> {
    let mut keys = vec![item.scan_spec.clone()];
    if !item.location_path.is_empty() {
        keys.push(item.location_path.clone());
    }
    let on_device = on_device_target(item);
    if !keys.contains(&on_device) {
        keys.push(on_device);
    }
    for location in &item.locations {
        if !location.path.is_empty() && !keys.contains(&location.path) {
            keys.push(location.path.clone());
        }
    }
    keys
}

/// Whether a job's target applies to a discovered item: it was submitted as the item's
/// on-device target, its registry spec, or one of its install locations.
pub fn target_matches_item(target: &str, item: &DiscoveredItem) -> bool {
    if item.scan_spec == target
        || (!item.location_path.is_empty() && item.location_path == target)
        || item
            .locations
            .iter()
            .any(|loc| !loc.path.is_empty() && loc.path == target)
    {
        return true;
    }
    on_device_target(item) == target
}

/// Every on-disk scan target installed under `folder`, for the Shield's per-folder
/// scan. A watched folder is a place to look for items, so the scan covers the
/// items it contains — never the folder itself.
pub fn targets_under_folder(items: &[DiscoveredItem], folder: &str) -> Vec<String> {
    let root = Path::new(folder);
    items
        .iter()
        // Component-wise prefix, so `proj` never matches `proj-2`; a path equal
        // to the folder has nothing "under" it once folders are not items.
        .filter(|item| {
            !item.location_path.is_empty() && Path::new(&item.location_path).starts_with(root)
        })
        .map(on_device_target)
        .filter(|target| !target.is_empty())
        .collect()
}
