//! Single-source discovery loader and shared virtualenv scanning helper.

use std::path::Path;

use antibluff_ipc::{DiscoveredItem, DiscoveredKind};
use walkdir::WalkDir;

use crate::discovery::browser_ext::{
    candidate_browser_extension_dirs, discover_browser_extensions_in_dir,
};
use crate::discovery::comfyui::{
    candidate_comfyui_custom_node_roots, discover_comfyui_custom_nodes,
};
use crate::discovery::cursor::{cursor_plugins_root, discover_cursor_plugins};
use crate::discovery::figma::{candidate_figma_settings_files, discover_figma_local_plugins};
use crate::discovery::homebrew::discover_homebrew_cellar;
use crate::discovery::insomnia::{candidate_insomnia_plugin_dirs, discover_insomnia_plugins};
use crate::discovery::neovim::{candidate_neovim_plugin_roots, discover_neovim_plugins_in_root};
use crate::discovery::npm::{
    NPM_DIR_CAP, candidate_global_npm_dirs, discover_npm_node_modules, discover_npm_under,
};
use crate::discovery::obsidian::{discover_obsidian_vault, obsidian_vaults};
use crate::discovery::ohmyzsh::{discover_ohmyzsh, ohmyzsh_root};
use crate::discovery::pypi::{candidate_python_site_packages_dirs, discover_pypi_site_packages};
use crate::discovery::raycast::{candidate_raycast_extension_roots, discover_raycast_extensions};
use crate::discovery::registry::SeenSpecs;
use crate::discovery::vscode::{
    candidate_vscode_extension_roots, discover_vscode_extensions_in_root,
};

/// Packages, plugins, or extensions for one inventory source.
pub(crate) fn discover_source(
    kind: DiscoveredKind,
    watched_folders: &[String],
) -> Vec<DiscoveredItem> {
    let mut items = Vec::new();
    let mut seen_specs = SeenSpecs::new();
    let mut note = |_: &Path, _: usize| {};
    match kind {
        DiscoveredKind::BrowserExtension => {
            for (browser_label, ext_root) in candidate_browser_extension_dirs() {
                if !ext_root.exists() {
                    continue;
                }
                discover_browser_extensions_in_dir(
                    &browser_label,
                    &ext_root,
                    &mut items,
                    &mut seen_specs,
                    &mut note,
                );
            }
        }
        DiscoveredKind::NpmPackage => {
            for npm_root in candidate_global_npm_dirs() {
                if npm_root.exists() {
                    discover_npm_node_modules(
                        "Global npm",
                        &npm_root,
                        &mut items,
                        &mut seen_specs,
                        NPM_DIR_CAP,
                        &mut note,
                    );
                }
            }
            for folder_str in watched_folders {
                let folder = Path::new(folder_str);
                if folder.exists() {
                    discover_npm_under(folder, true, &mut items, &mut seen_specs, &mut note);
                }
            }
        }
        DiscoveredKind::PyPiPackage => {
            for py_root in candidate_python_site_packages_dirs() {
                if py_root.exists() {
                    discover_pypi_site_packages(
                        "System/User PyPI",
                        &py_root,
                        &mut items,
                        &mut seen_specs,
                        35,
                        &mut note,
                    );
                }
            }
            for folder_str in watched_folders {
                discover_watched_venvs(
                    Path::new(folder_str),
                    &mut items,
                    &mut seen_specs,
                    &mut note,
                );
            }
        }
        DiscoveredKind::HomebrewPackage => {
            for brew_cellar in [
                Path::new("/opt/homebrew/Cellar"),
                Path::new("/usr/local/Cellar"),
            ] {
                if brew_cellar.exists() {
                    discover_homebrew_cellar(
                        brew_cellar,
                        &mut items,
                        &mut seen_specs,
                        25,
                        &mut note,
                    );
                }
            }
        }
        DiscoveredKind::ObsidianPlugin => {
            if let Some(home) = dirs::home_dir() {
                for vault in obsidian_vaults(&home) {
                    if vault.join(".obsidian/plugins").is_dir() {
                        discover_obsidian_vault(&vault, &mut items, &mut seen_specs, &mut note);
                    }
                }
            }
        }
        DiscoveredKind::OhMyZshPlugin => {
            if let Some(home) = dirs::home_dir() {
                let zshrc = home.join(".zshrc");
                let zsh_root = ohmyzsh_root(&home, &zshrc);
                if zsh_root.is_dir() {
                    discover_ohmyzsh(&zsh_root, &zshrc, &mut items, &mut seen_specs, &mut note);
                }
            }
        }
        DiscoveredKind::InsomniaPlugin => {
            for plugins_dir in candidate_insomnia_plugin_dirs() {
                if plugins_dir.is_dir() {
                    discover_insomnia_plugins(&plugins_dir, &mut items, &mut seen_specs, &mut note);
                }
            }
        }
        DiscoveredKind::FigmaPlugin => {
            for settings in candidate_figma_settings_files() {
                if settings.is_file() {
                    discover_figma_local_plugins(&settings, &mut items, &mut seen_specs, &mut note);
                }
            }
        }
        DiscoveredKind::VscodeExtension => {
            for (editor_label, ext_root) in candidate_vscode_extension_roots() {
                if ext_root.is_dir() {
                    discover_vscode_extensions_in_root(
                        &editor_label,
                        &ext_root,
                        &mut items,
                        &mut seen_specs,
                        &mut note,
                    );
                }
            }
        }
        DiscoveredKind::CursorPlugin => {
            if let Some(plugins_root) = cursor_plugins_root().filter(|root| root.is_dir()) {
                discover_cursor_plugins(&plugins_root, &mut items, &mut seen_specs, &mut note);
            }
        }
        DiscoveredKind::RaycastExtension => {
            for ext_root in candidate_raycast_extension_roots() {
                if ext_root.is_dir() {
                    discover_raycast_extensions(&ext_root, &mut items, &mut seen_specs, &mut note);
                }
            }
        }
        DiscoveredKind::NeovimPlugin => {
            for (source_label, plugins_root) in candidate_neovim_plugin_roots() {
                if plugins_root.is_dir() {
                    discover_neovim_plugins_in_root(
                        &source_label,
                        &plugins_root,
                        &mut items,
                        &mut seen_specs,
                        &mut note,
                    );
                }
            }
        }
        DiscoveredKind::ComfyUiPlugin => {
            for custom_nodes_dir in candidate_comfyui_custom_node_roots(watched_folders) {
                discover_comfyui_custom_nodes(
                    &custom_nodes_dir,
                    &mut items,
                    &mut seen_specs,
                    &mut note,
                );
            }
        }
    }
    items
}

/// Discovers PyPI packages inside `.venv` or `venv` directories under a watched folder.
pub(super) fn discover_watched_venvs(
    folder: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen_specs: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    for venv_name in [".venv", "venv"] {
        let venv_dir = folder.join(venv_name);
        if !venv_dir.is_dir() {
            continue;
        }
        for entry in WalkDir::new(&venv_dir)
            .max_depth(4)
            .into_iter()
            .filter_map(Result::ok)
        {
            if entry.file_type().is_dir() && entry.file_name() == "site-packages" {
                progress(entry.path(), items.len());
                discover_pypi_site_packages(
                    "Virtualenv PyPI",
                    entry.path(),
                    items,
                    seen_specs,
                    25,
                    progress,
                );
            }
        }
    }
}
