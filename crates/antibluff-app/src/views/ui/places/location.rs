//! Resolving a package's filesystem path into a filterable [`InstallLocation`].

use crate::views::ui::text::shorten_path;

use super::path_rules::{
    INSTALL_MARKERS, is_env_wrapper, is_generic_dir, is_global_container, is_install_root,
    is_volume_dir, join_dir, split_path,
};

/// One folder or install source a package can be filtered by.
///
/// `key` is stable: a project directory, a Homebrew cellar, or `src:` plus the
/// discovery label (`Global npm`, `Chrome Extension`, …). `path` is the folder
/// shown on hover; source-wide groups leave it empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallLocation {
    pub key: String,
    pub label: String,
    pub path: String,
}

/// Where this copy lives, for the location filter.
///
/// A project install keys on the directory that contains `node_modules` or
/// `site-packages`, so every package in that folder shares one row. Global
/// installs and plugins share their source label instead.
pub fn install_location(source_label: &str, path: &str) -> Option<InstallLocation> {
    if let Some(dir) = project_dir(path) {
        return Some(folder_location(dir));
    }
    if let Some(dir) = manifest_dir(path) {
        return Some(folder_location(dir));
    }
    if let Some(dir) = cellar_dir(path) {
        let label = if source_label.is_empty() {
            "Homebrew Cellar".to_string()
        } else {
            source_label.to_string()
        };
        return Some(InstallLocation {
            key: dir.clone(),
            label,
            path: dir,
        });
    }
    if !source_label.is_empty() {
        return Some(InstallLocation {
            key: format!("src:{source_label}"),
            label: source_label.to_string(),
            path: String::new(),
        });
    }
    if !path.is_empty() {
        return Some(folder_location(path.to_string()));
    }
    None
}

/// Short name for a stored location key, used when that folder is no longer in the list.
pub fn location_key_label(key: &str) -> String {
    match key.strip_prefix("src:") {
        Some(label) if !label.is_empty() => label.to_string(),
        Some(_) => "Unknown".to_string(),
        None => folder_label(key),
    }
}

/// Parent directory shown under a folder name in the location menu.
///
/// Drops the leaf (already the label) and collapses the rest from the left
/// so `…/Desktop` stays readable in a narrow column.
pub fn location_parent_hint(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let parts = split_path(path);
    if parts.len() <= 1 {
        return String::new();
    }
    let parent = parts[..parts.len() - 1].join("/");
    let parent = if path.starts_with('/') {
        format!("/{parent}")
    } else {
        parent
    };
    shorten_path(&parent, 2)
}

/// Location for a plain directory: the path doubles as key and hover text,
/// the leaf (widened when generic) as the label.
fn folder_location(dir: String) -> InstallLocation {
    let label = folder_label(&dir);
    InstallLocation {
        key: dir.clone(),
        label,
        path: dir,
    }
}

/// Project directory that owns an install path, using the outermost
/// `node_modules` / `site-packages` so a nested copy stays with the project.
/// Global prefixes (`~/.nvm`, `Library/Python`, Homebrew's `lib`) return nothing.
fn project_dir(path: &str) -> Option<String> {
    let parts = split_path(path);
    let marker = parts
        .iter()
        .position(|part| INSTALL_MARKERS.contains(part))?;
    if marker == 0 {
        return None;
    }
    let mut idx = marker;
    while idx > 0 {
        let parent = parts[idx - 1];
        if is_install_root(parent) || is_env_wrapper(parent) {
            idx -= 1;
            continue;
        }
        if is_volume_dir(parent) || is_global_container(parent) {
            return None;
        }
        return Some(join_dir(path, &parts, idx));
    }
    None
}

/// `…/app/package.json` belongs to `app`. A manifest inside `node_modules` does not.
fn manifest_dir(path: &str) -> Option<String> {
    let parts = split_path(path);
    if parts.last().copied() != Some("package.json") || parts.len() < 2 {
        return None;
    }
    if parts.contains(&"node_modules") {
        return None;
    }
    let parent = parts[parts.len() - 2];
    if is_volume_dir(parent) || is_install_root(parent) || is_global_container(parent) {
        return None;
    }
    Some(join_dir(path, &parts, parts.len() - 1))
}

/// The Cellar directory a Homebrew formula sits under (`/opt/homebrew/Cellar`).
fn cellar_dir(path: &str) -> Option<String> {
    let parts = split_path(path);
    let idx = parts.iter().position(|part| *part == "Cellar")?;
    Some(join_dir(path, &parts, idx + 1))
}

/// Leaf name of a directory, widened with its parent when the leaf alone is
/// generic (`frontend`, `src`).
fn folder_label(dir: &str) -> String {
    let parts = split_path(dir);
    let Some(name) = parts.last().copied() else {
        return dir.to_string();
    };
    if is_generic_dir(name)
        && let Some(parent) = parts.iter().rev().nth(1).copied()
        && !is_install_root(parent)
        && !is_volume_dir(parent)
        && !is_global_container(parent)
    {
        return format!("{parent}/{name}");
    }
    name.to_string()
}
