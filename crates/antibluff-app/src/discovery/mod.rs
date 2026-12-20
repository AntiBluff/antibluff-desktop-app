//! Inventory discovery across the workstation: browser extensions, global and project npm
//! packages, PyPI, Homebrew, Obsidian, Oh My Zsh, Insomnia, Figma, VS Code / Cursor
//! extensions, Cursor plugins, Raycast extensions, Neovim plugins, ComfyUI custom nodes,
//! plus the user's watched folders.
//!
//! Each ecosystem lives in its own module:
//!
//! * [`environment`] — the source registry, the single-source loader, and the
//!   environment-wide walk with progress reporting.
//! * [`browser_ext`], [`npm`], [`pypi`], [`homebrew`], [`obsidian`], [`ohmyzsh`],
//!   [`insomnia`], [`figma`], [`vscode`], [`cursor`], [`raycast`], [`neovim`],
//!   [`comfyui`] — one module per ecosystem.
//! * [`registry`] — the shared dedup index (`SeenSpecs`, `add_item`) that keeps one
//!   inventory row per spec and merges every installed copy into it.

mod browser_ext;
mod comfyui;
mod cursor;
mod environment;
mod figma;
mod git;
mod homebrew;
mod insomnia;
mod neovim;
mod npm;
mod obsidian;
mod ohmyzsh;
mod pypi;
mod raycast;
mod registry;
#[cfg(test)]
mod test_util;
mod vscode;

pub(crate) use browser_ext::candidate_browser_extension_dirs;
pub(crate) use environment::{
    INVENTORY_SOURCES, default_inventory_source, discover_environment,
    discover_environment_reporting, discover_source,
};
