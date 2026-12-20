//! Oh My Zsh discovery: built-ins enabled in `~/.zshrc`, the active theme, and everything
//! under `$ZSH/custom/`.

mod git;
mod zshrc;

#[cfg(test)]
mod tests;

use std::fs;
use std::path::Path;

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};

use crate::discovery::registry::{SeenSpecs, add_item, blank_item};
use git::{custom_plugin_github_repo, git_head_short_sha, ohmyzsh_head_sha};
use zshrc::{custom_dir, zshrc_enabled_plugins, zshrc_theme};

pub(super) use zshrc::ohmyzsh_root;

/// Built-in plugins/themes enabled in `~/.zshrc` plus everything under `$ZSH/custom/`.
///
/// Built-ins are inventoried as `omz:<name>` / `omz:theme/<name>` with their location in the
/// Oh My Zsh checkout. Custom plugins with a GitHub remote become `omz:<owner>/<repo>`; a
/// custom plugin or theme with no remote is scanned as a local folder / file.
pub(super) fn discover_ohmyzsh(
    zsh_root: &Path,
    zshrc: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let zshrc_text = fs::read_to_string(zshrc).unwrap_or_default();
    let custom_root = custom_dir(zsh_root, &zshrc_text);
    let short_sha = ohmyzsh_head_sha(zsh_root).unwrap_or_else(|| "installed".to_string());

    discover_builtin_plugins(
        zsh_root,
        &custom_root,
        &zshrc_text,
        &short_sha,
        items,
        seen,
        progress,
    );
    discover_active_theme(
        zsh_root,
        &custom_root,
        &zshrc_text,
        &short_sha,
        items,
        seen,
        progress,
    );
    discover_custom_plugins(&custom_root, items, seen, progress);
    discover_custom_themes(&custom_root, items, seen, progress);
}

/// Enabled built-in plugins. A custom plugin of the same name shadows the built-in and
/// is picked up by [`discover_custom_plugins`] instead.
fn discover_builtin_plugins(
    zsh_root: &Path,
    custom_root: &Path,
    zshrc_text: &str,
    short_sha: &str,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    for name in zshrc_enabled_plugins(zshrc_text) {
        if custom_root.join("plugins").join(&name).is_dir() {
            continue;
        }
        let plugin_dir = zsh_root.join("plugins").join(&name);
        if !plugin_dir.is_dir() {
            continue;
        }
        progress(&plugin_dir, items.len());
        let spec = format!("omz:{name}");
        let location = ItemLocation::new(
            plugin_dir.to_string_lossy().into_owned(),
            "Oh My Zsh built-in (enabled)",
            short_sha,
        );
        add_item(
            items,
            seen,
            spec.clone(),
            blank_item(
                DiscoveredKind::OhMyZshPlugin,
                name,
                short_sha.to_string(),
                spec,
            ),
            Some(location),
        );
    }
}

/// Active built-in theme, skipped when shadowed by a custom theme of the same name.
fn discover_active_theme(
    zsh_root: &Path,
    custom_root: &Path,
    zshrc_text: &str,
    short_sha: &str,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let Some(theme) = zshrc_theme(zshrc_text) else {
        return;
    };
    let theme_file = format!("{theme}.zsh-theme");
    let custom_theme = custom_root.join("themes").join(&theme_file);
    let builtin_theme = zsh_root.join("themes").join(&theme_file);
    if custom_theme.is_file() || !builtin_theme.is_file() {
        return;
    }
    progress(&builtin_theme, items.len());
    let spec = format!("omz:theme/{theme}");
    let location = ItemLocation::new(
        builtin_theme.to_string_lossy().into_owned(),
        "Oh My Zsh theme (active)",
        short_sha,
    );
    add_item(
        items,
        seen,
        spec.clone(),
        blank_item(
            DiscoveredKind::OhMyZshPlugin,
            format!("{theme} (theme)"),
            short_sha.to_string(),
            spec,
        ),
        Some(location),
    );
}

/// Custom plugins under `$ZSH_CUSTOM/plugins/`: third-party code the user cloned in.
fn discover_custom_plugins(
    custom_root: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let Ok(entries) = fs::read_dir(custom_root.join("plugins")) else {
        return;
    };
    for entry in entries.filter_map(Result::ok).take(200) {
        let plugin_dir = entry.path();
        let Some(name) = plugin_dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !plugin_dir.is_dir() || name.is_empty() || name == "example" || name.starts_with('.') {
            continue;
        }
        progress(&plugin_dir, items.len());
        let repo = custom_plugin_github_repo(&plugin_dir);
        let version = git_head_short_sha(&plugin_dir).unwrap_or_else(|| "local".to_string());
        let dir_str = plugin_dir.to_string_lossy().into_owned();
        let (spec, display) = match repo {
            Some(repo) => (format!("omz:{repo}"), format!("{name} ({repo})")),
            None => (dir_str.clone(), name.to_string()),
        };
        let location = ItemLocation::new(dir_str, "Oh My Zsh custom plugin", version.clone());
        add_item(
            items,
            seen,
            spec.clone(),
            blank_item(DiscoveredKind::OhMyZshPlugin, display, version, spec),
            Some(location),
        );
    }
}

/// Custom themes under `$ZSH_CUSTOM/themes/`: single `.zsh-theme` files scanned locally.
fn discover_custom_themes(
    custom_root: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let Ok(entries) = fs::read_dir(custom_root.join("themes")) else {
        return;
    };
    for entry in entries.filter_map(Result::ok).take(200) {
        let theme_file = entry.path();
        let file_name = theme_file
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        let Some(theme) = file_name.strip_suffix(".zsh-theme") else {
            continue;
        };
        if theme == "example" || !theme_file.is_file() {
            continue;
        }
        progress(&theme_file, items.len());
        let spec = theme_file.to_string_lossy().into_owned();
        let location = ItemLocation::new(spec.clone(), "Oh My Zsh custom theme", "local");
        add_item(
            items,
            seen,
            spec.clone(),
            blank_item(
                DiscoveredKind::OhMyZshPlugin,
                format!("{theme} (custom theme)"),
                "local".to_string(),
                spec,
            ),
            Some(location),
        );
    }
}
