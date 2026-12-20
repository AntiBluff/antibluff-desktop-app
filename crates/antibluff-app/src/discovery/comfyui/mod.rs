//! ComfyUI custom node pack discovery from `ComfyUI/custom_nodes/` roots.

mod paths;
#[cfg(test)]
mod tests;

use std::fs;
use std::path::Path;

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};

use crate::discovery::git::{git_head_short_sha, git_origin_slug};
use crate::discovery::registry::{SeenSpecs, add_item, blank_item};

pub(crate) use paths::candidate_comfyui_custom_node_roots;

const COMFYUI_NODE_CAP: usize = 300;
const SOURCE_LABEL: &str = "ComfyUI custom node";

/// Discovers installed ComfyUI custom node packs and single-file `.py` nodes under one
/// `custom_nodes` directory.
pub(crate) fn discover_comfyui_custom_nodes(
    custom_nodes_dir: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let Ok(entries) = fs::read_dir(custom_nodes_dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok).take(COMFYUI_NODE_CAP) {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "__pycache__" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            if !looks_like_comfyui_custom_node(&path) {
                continue;
            }
            progress(&path, items.len());
            add_custom_node_dir(&path, &name, items, seen);
        } else if path.is_file()
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("py"))
            && !name.eq_ignore_ascii_case("__init__.py")
        {
            progress(&path, items.len());
            let path_str = path.to_string_lossy().into_owned();
            let version = "installed".to_string();
            let location = ItemLocation::new(path_str.clone(), SOURCE_LABEL, version.clone());
            add_item(
                items,
                seen,
                path_str.clone(),
                blank_item(DiscoveredKind::ComfyUiPlugin, name, version, path_str),
                Some(location),
            );
        }
    }
}

fn add_custom_node_dir(
    node_dir: &Path,
    dir_name: &str,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
) {
    let meta = read_pyproject_meta(&node_dir.join("pyproject.toml"));
    let remote_slug = git_origin_slug(node_dir);
    let version = meta
        .version
        .or_else(|| git_head_short_sha(node_dir))
        .unwrap_or_else(|| "installed".to_string());
    let display = meta
        .display_name
        .or_else(|| remote_slug.clone())
        .or(meta.name)
        .unwrap_or_else(|| dir_name.to_string());
    let path_str = node_dir.to_string_lossy().into_owned();
    let spec = match remote_slug {
        Some(slug) => format!("comfyui:{slug}"),
        None => path_str.clone(),
    };
    let location = ItemLocation::new(path_str, SOURCE_LABEL, version.clone());
    add_item(
        items,
        seen,
        spec.clone(),
        blank_item(DiscoveredKind::ComfyUiPlugin, display, version, spec),
        Some(location),
    );
}

fn looks_like_comfyui_custom_node(dir: &Path) -> bool {
    let has_marker = [
        "__init__.py",
        "pyproject.toml",
        "install.py",
        "requirements.txt",
        "nodes.py",
        ".git",
    ]
    .iter()
    .any(|marker| dir.join(marker).exists());
    if has_marker {
        return true;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.filter_map(Result::ok).take(32).any(|entry| {
        let p = entry.path();
        p.is_file()
            && p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("py") || e.eq_ignore_ascii_case("js"))
    })
}

#[derive(Default)]
struct PyprojectMeta {
    name: Option<String>,
    version: Option<String>,
    display_name: Option<String>,
}

fn read_pyproject_meta(path: &Path) -> PyprojectMeta {
    let Ok(txt) = fs::read_to_string(path) else {
        return PyprojectMeta::default();
    };
    let mut meta = PyprojectMeta::default();
    let mut section = String::new();
    for raw in txt.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_ascii_lowercase();
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let val = val.trim().trim_matches(['"', '\'']).trim();
        if val.is_empty() {
            continue;
        }
        match (section.as_str(), key.as_str()) {
            ("project", "name") if meta.name.is_none() => meta.name = Some(val.to_string()),
            ("project", "version") if meta.version.is_none() => {
                meta.version = Some(val.to_string());
            }
            ("tool.comfy", "displayname") if meta.display_name.is_none() => {
                meta.display_name = Some(val.to_string());
            }
            _ => {}
        }
    }
    meta
}
