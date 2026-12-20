//! Candidate ComfyUI installation root and `custom_nodes` directory discovery.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// Candidate `custom_nodes` directories across env vars, ComfyUI Desktop config,
/// standard install paths, and `watched_folders`.
pub(crate) fn candidate_comfyui_custom_node_roots(watched_folders: &[String]) -> Vec<PathBuf> {
    let mut custom_node_roots = Vec::new();
    let mut seen_paths = HashSet::new();

    for root in candidate_comfyui_roots() {
        push_unique_dir(
            &root.join("custom_nodes"),
            &mut custom_node_roots,
            &mut seen_paths,
        );
    }

    for folder_str in watched_folders {
        let folder = Path::new(folder_str);
        if !folder.is_dir() {
            continue;
        }
        if folder
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("custom_nodes"))
        {
            push_unique_dir(folder, &mut custom_node_roots, &mut seen_paths);
            continue;
        }
        if folder.join("custom_nodes").is_dir() {
            push_unique_dir(
                &folder.join("custom_nodes"),
                &mut custom_node_roots,
                &mut seen_paths,
            );
        }
        if let Ok(entries) = fs::read_dir(folder) {
            for entry in entries.filter_map(Result::ok).take(200) {
                let child = entry.path();
                if child.is_dir() && is_comfyui_app_root(&child) {
                    push_unique_dir(
                        &child.join("custom_nodes"),
                        &mut custom_node_roots,
                        &mut seen_paths,
                    );
                }
            }
        }
    }

    custom_node_roots
}

fn push_unique_dir(dir: &Path, out: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>) {
    if !dir.is_dir() {
        return;
    }
    let key = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    if seen.insert(key) {
        out.push(dir.to_path_buf());
    }
}

fn is_comfyui_app_root(dir: &Path) -> bool {
    if !dir.join("custom_nodes").is_dir() {
        return false;
    }
    dir.join("main.py").is_file()
        || dir.join("comfy").is_dir()
        || dir
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().contains("comfyui"))
}

fn candidate_comfyui_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for var in ["COMFYUI_PATH", "COMFYUI_HOME"] {
        if let Some(val) = std::env::var_os(var)
            && !val.is_empty()
        {
            roots.push(PathBuf::from(val));
        }
    }
    for config_file in candidate_comfyui_desktop_configs() {
        if let Some(base) = read_desktop_base_path(&config_file) {
            roots.push(base);
        }
    }
    if let Some(home) = dirs::home_dir() {
        for rel in [
            "ComfyUI",
            "Documents/ComfyUI",
            "Desktop/ComfyUI",
            "Projects/ComfyUI",
            "Developer/ComfyUI",
            "workspace/ComfyUI",
            "AI/ComfyUI",
            "Applications/ComfyUI",
            ".local/share/ComfyUI",
        ] {
            roots.push(home.join(rel));
        }
        #[cfg(target_os = "macos")]
        roots.push(home.join("Library/Application Support/ComfyUI"));
        #[cfg(target_os = "linux")]
        roots.push(home.join(".config/ComfyUI"));
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(roaming) = dirs::data_dir() {
            roots.push(roaming.join("ComfyUI"));
        }
        if let Some(local) = dirs::data_local_dir() {
            roots.push(local.join("Programs").join("ComfyUI"));
        }
    }
    #[cfg(unix)]
    roots.push(PathBuf::from("/opt/ComfyUI"));
    roots
}

fn candidate_comfyui_desktop_configs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(target_os = "macos")]
    if let Some(home) = dirs::home_dir() {
        out.push(home.join("Library/Application Support/ComfyUI/config.json"));
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(cfg) = dirs::config_dir() {
            out.push(cfg.join("ComfyUI/config.json"));
        } else if let Some(home) = dirs::home_dir() {
            out.push(home.join(".config/ComfyUI/config.json"));
        }
    }
    #[cfg(target_os = "windows")]
    if let Some(roaming) = dirs::data_dir() {
        out.push(roaming.join("ComfyUI\\config.json"));
    }
    out
}

pub(super) fn read_desktop_base_path(config_path: &Path) -> Option<PathBuf> {
    let txt = fs::read_to_string(config_path).ok()?;
    let doc: Value = serde_json::from_str(&txt).ok()?;
    let base = doc
        .get("basePath")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    Some(PathBuf::from(base))
}
