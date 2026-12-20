//! Environment-wide discovery walk across all fixed sources and watched folders.

use std::path::Path;

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, InventorySettings};

use super::sources::discover_watched_venvs;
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

/// Discovery phases that do not depend on deep watched-folder walks: browser extensions,
/// global npm, PyPI, Homebrew, Obsidian, Oh My Zsh, Insomnia, Figma, VS Code / Cursor
/// extensions, Cursor plugins, Raycast extensions, Neovim plugins, ComfyUI custom nodes.
const FIXED_PHASES: usize = 13;

/// Tracks the current phase and visited counter while forwarding progress to the caller.
struct WalkProgress<'a> {
    phase: u8,
    phases: u8,
    visited: u32,
    on_progress: &'a mut dyn FnMut(&Path, u8, u8, u32, usize),
}

impl<'a> WalkProgress<'a> {
    fn new(phases: u8, on_progress: &'a mut dyn FnMut(&Path, u8, u8, u32, usize)) -> Self {
        Self {
            phase: 0,
            phases,
            visited: 0,
            on_progress,
        }
    }

    fn note(&mut self, path: &Path, found: usize) {
        self.visited = self.visited.saturating_add(1);
        (self.on_progress)(path, self.phase, self.phases, self.visited, found);
    }

    fn run_phase<F>(&mut self, phase: u8, path: &Path, found: usize, f: F)
    where
        F: FnOnce(&mut dyn FnMut(&Path, usize)),
    {
        self.phase = phase;
        self.visited = 0;
        self.note(path, found);
        f(&mut |p, n| self.note(p, n));
    }
}

/// Discover installed libraries, package folders, and browser extensions across the workstation
/// and inside user-configured `watched_folders`, skipping any ecosystem disabled in
/// `inventory_settings`.
pub(crate) fn discover_environment(
    watched_folders: &[String],
    inventory_settings: &InventorySettings,
) -> Vec<DiscoveredItem> {
    discover_environment_with(
        watched_folders,
        inventory_settings,
        true,
        &mut |_, _, _, _, _| {},
        &mut |_| {},
    )
}

/// Like [`discover_environment`], but reports each folder as it is walked.
///
/// `on_progress` receives the path, the current phase, the phase count, how
/// many locations have been visited in this phase, and how many items are kept.
/// `on_checkpoint` runs once npm and the other fixed sources are known, before
/// the slow walk of nested projects.
pub(crate) fn discover_environment_reporting(
    watched_folders: &[String],
    inventory_settings: &InventorySettings,
    on_progress: &mut dyn FnMut(&Path, u8, u8, u32, usize),
    on_checkpoint: &mut dyn FnMut(&[DiscoveredItem]),
) -> Vec<DiscoveredItem> {
    discover_environment_with(
        watched_folders,
        inventory_settings,
        true,
        on_progress,
        on_checkpoint,
    )
}

/// Shared body of the environment walk: the enabled fixed sources first, then each watched folder.
fn discover_environment_with(
    watched_folders: &[String],
    inventory_settings: &InventorySettings,
    nested_projects: bool,
    on_progress: &mut dyn FnMut(&Path, u8, u8, u32, usize),
    on_checkpoint: &mut dyn FnMut(&[DiscoveredItem]),
) -> Vec<DiscoveredItem> {
    let mut items = Vec::new();
    let mut seen = SeenSpecs::new();
    let scan_npm = inventory_settings.is_enabled(DiscoveredKind::NpmPackage);
    let scan_pypi = inventory_settings.is_enabled(DiscoveredKind::PyPiPackage);
    let fixed_phases = inventory_settings.enabled_count().min(FIXED_PHASES);
    let folder_phases = if scan_npm || scan_pypi {
        watched_folders.len()
    } else {
        0
    };
    let phases = (fixed_phases + folder_phases).clamp(1, u8::MAX as usize) as u8;
    let mut progress = WalkProgress::new(phases, on_progress);
    let mut next_phase: u8 = 0;

    // 1. Browser Extensions (Chrome, Brave, Edge, Chromium)
    if inventory_settings.is_enabled(DiscoveredKind::BrowserExtension) {
        let phase = next_phase;
        next_phase = next_phase.saturating_add(1);
        for (label, root) in candidate_browser_extension_dirs() {
            if root.exists() {
                progress.run_phase(phase, &root, items.len(), |note| {
                    discover_browser_extensions_in_dir(&label, &root, &mut items, &mut seen, note);
                });
            }
        }
    }

    // 2. Global npm packages
    if scan_npm {
        let phase = next_phase;
        next_phase = next_phase.saturating_add(1);
        for root in candidate_global_npm_dirs() {
            if root.exists() {
                progress.run_phase(phase, &root, items.len(), |note| {
                    discover_npm_node_modules(
                        "Global npm",
                        &root,
                        &mut items,
                        &mut seen,
                        NPM_DIR_CAP,
                        note,
                    );
                });
            }
        }
    }

    // 3. Python site-packages (PyPI)
    if scan_pypi {
        let phase = next_phase;
        next_phase = next_phase.saturating_add(1);
        for root in candidate_python_site_packages_dirs() {
            if root.exists() {
                progress.run_phase(phase, &root, items.len(), |note| {
                    discover_pypi_site_packages(
                        "System/User PyPI",
                        &root,
                        &mut items,
                        &mut seen,
                        35,
                        note,
                    );
                });
            }
        }
    }

    // 4. Homebrew formulas (macOS / Linuxbrew)
    if inventory_settings.is_enabled(DiscoveredKind::HomebrewPackage) {
        let phase = next_phase;
        next_phase = next_phase.saturating_add(1);
        for cellar in [
            Path::new("/opt/homebrew/Cellar"),
            Path::new("/usr/local/Cellar"),
        ] {
            if cellar.exists() {
                progress.run_phase(phase, cellar, items.len(), |note| {
                    discover_homebrew_cellar(cellar, &mut items, &mut seen, 25, note);
                });
            }
        }
    }

    let home = dirs::home_dir();

    // 5. Obsidian community plugins in every vault Obsidian knows about
    if inventory_settings.is_enabled(DiscoveredKind::ObsidianPlugin) {
        let phase = next_phase;
        next_phase = next_phase.saturating_add(1);
        if let Some(home) = home.as_deref() {
            for vault in obsidian_vaults(home) {
                let plugins_dir = vault.join(".obsidian/plugins");
                if plugins_dir.is_dir() {
                    progress.run_phase(phase, &plugins_dir, items.len(), |note| {
                        discover_obsidian_vault(&vault, &mut items, &mut seen, note);
                    });
                }
            }
        }
    }

    // 6. Oh My Zsh plugins and themes (built-ins enabled in ~/.zshrc, plus $ZSH/custom)
    if inventory_settings.is_enabled(DiscoveredKind::OhMyZshPlugin) {
        let phase = next_phase;
        next_phase = next_phase.saturating_add(1);
        if let Some(home) = home.as_deref() {
            let zshrc = home.join(".zshrc");
            let zsh_root = ohmyzsh_root(home, &zshrc);
            if zsh_root.is_dir() {
                progress.run_phase(phase, &zsh_root, items.len(), |note| {
                    discover_ohmyzsh(&zsh_root, &zshrc, &mut items, &mut seen, note);
                });
            }
        }
    }

    // 7. Insomnia plugins
    if inventory_settings.is_enabled(DiscoveredKind::InsomniaPlugin) {
        let phase = next_phase;
        next_phase = next_phase.saturating_add(1);
        for plugins_dir in candidate_insomnia_plugin_dirs() {
            if plugins_dir.is_dir() {
                progress.run_phase(phase, &plugins_dir, items.len(), |note| {
                    discover_insomnia_plugins(&plugins_dir, &mut items, &mut seen, note);
                });
            }
        }
    }

    // 8. Figma desktop plugins loaded from local folders
    if inventory_settings.is_enabled(DiscoveredKind::FigmaPlugin) {
        let phase = next_phase;
        next_phase = next_phase.saturating_add(1);
        for settings in candidate_figma_settings_files() {
            if settings.is_file() {
                progress.run_phase(phase, &settings, items.len(), |note| {
                    discover_figma_local_plugins(&settings, &mut items, &mut seen, note);
                });
            }
        }
    }

    // 9. VS Code / VS Code Insiders / Cursor extensions
    if inventory_settings.is_enabled(DiscoveredKind::VscodeExtension) {
        let phase = next_phase;
        next_phase = next_phase.saturating_add(1);
        for (label, root) in candidate_vscode_extension_roots() {
            if root.is_dir() {
                progress.run_phase(phase, &root, items.len(), |note| {
                    discover_vscode_extensions_in_root(&label, &root, &mut items, &mut seen, note);
                });
            }
        }
    }

    // 10. Cursor Agent Plugins (`local/` imports and marketplace `cache/` checkouts)
    if inventory_settings.is_enabled(DiscoveredKind::CursorPlugin) {
        let phase = next_phase;
        next_phase = next_phase.saturating_add(1);
        if let Some(root) = cursor_plugins_root().filter(|r| r.is_dir()) {
            progress.run_phase(phase, &root, items.len(), |note| {
                discover_cursor_plugins(&root, &mut items, &mut seen, note);
            });
        }
    }

    // 11. Raycast extensions (`~/.config/raycast/extensions`)
    if inventory_settings.is_enabled(DiscoveredKind::RaycastExtension) {
        let phase = next_phase;
        next_phase = next_phase.saturating_add(1);
        for root in candidate_raycast_extension_roots() {
            if root.is_dir() {
                progress.run_phase(phase, &root, items.len(), |note| {
                    discover_raycast_extensions(&root, &mut items, &mut seen, note);
                });
            }
        }
    }

    // 12. Neovim plugins (`lazy.nvim`, `site/pack/`, `vim-plug`)
    if inventory_settings.is_enabled(DiscoveredKind::NeovimPlugin) {
        let phase = next_phase;
        next_phase = next_phase.saturating_add(1);
        for (label, root) in candidate_neovim_plugin_roots() {
            if root.is_dir() {
                progress.run_phase(phase, &root, items.len(), |note| {
                    discover_neovim_plugins_in_root(&label, &root, &mut items, &mut seen, note);
                });
            }
        }
    }

    // 13. ComfyUI custom nodes (`ComfyUI/custom_nodes/`)
    if inventory_settings.is_enabled(DiscoveredKind::ComfyUiPlugin) {
        let phase = next_phase;
        next_phase = next_phase.saturating_add(1);
        for custom_nodes_dir in candidate_comfyui_custom_node_roots(watched_folders) {
            progress.run_phase(phase, &custom_nodes_dir, items.len(), |note| {
                discover_comfyui_custom_nodes(&custom_nodes_dir, &mut items, &mut seen, note);
            });
        }
    }

    // npm (global, above) and the other fixed sources are enough to show the
    // inventory. Nested project trees are the slow part and land after this.
    on_checkpoint(&items);

    // 13+. Project `node_modules` and venvs inside `watched_folders`.
    if scan_npm || scan_pypi {
        for folder_str in watched_folders {
            let folder = Path::new(folder_str);
            if !folder.exists() {
                continue;
            }
            let folder_phase = next_phase;
            next_phase = next_phase.saturating_add(1);
            progress.run_phase(folder_phase, folder, items.len(), |note| {
                if scan_npm {
                    discover_npm_under(folder, nested_projects, &mut items, &mut seen, note);
                }
                if scan_pypi {
                    discover_watched_venvs(folder, &mut items, &mut seen, note);
                }
            });
        }
    }

    items
}
