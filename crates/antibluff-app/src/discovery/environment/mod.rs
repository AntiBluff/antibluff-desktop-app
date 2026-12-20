//! Entry points and phase wiring: the source registry, the single-source loader, and the
//! environment-wide walk with progress reporting.

mod sources;
mod walk;

#[cfg(test)]
mod tests;

use antibluff_ipc::DiscoveredKind;

pub(crate) use sources::discover_source;
pub(crate) use walk::{discover_environment, discover_environment_reporting};

/// Inventory sources in case-insensitive alphabetical order — one entry per
/// [`DiscoveredKind`], so every row the home page counts is a row the
/// inventory can show. A watched folder is not a source either: it is a root
/// the walkers look inside, and only the items found there become rows.
pub(crate) const INVENTORY_SOURCES: [(&str, DiscoveredKind); 13] = [
    ("ComfyUI", DiscoveredKind::ComfyUiPlugin),
    ("Cursor", DiscoveredKind::CursorPlugin),
    ("Extensions", DiscoveredKind::BrowserExtension),
    ("Figma", DiscoveredKind::FigmaPlugin),
    ("Homebrew", DiscoveredKind::HomebrewPackage),
    ("Insomnia", DiscoveredKind::InsomniaPlugin),
    ("Neovim", DiscoveredKind::NeovimPlugin),
    ("npm", DiscoveredKind::NpmPackage),
    ("Obsidian", DiscoveredKind::ObsidianPlugin),
    ("Oh My Zsh", DiscoveredKind::OhMyZshPlugin),
    ("PyPI", DiscoveredKind::PyPiPackage),
    ("Raycast", DiscoveredKind::RaycastExtension),
    ("VS Code", DiscoveredKind::VscodeExtension),
];

/// The source the inventory opens on when nothing else is saved. Browser extensions stay
/// the default even though "ComfyUI" now sorts first in [`INVENTORY_SOURCES`].
pub(crate) fn default_inventory_source() -> DiscoveredKind {
    DiscoveredKind::BrowserExtension
}
