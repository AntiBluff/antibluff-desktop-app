//! The discovery layer's item model: one `DiscoveredItem` per spec the pass finds on
//! this Mac, with every installed copy listed and the verdict from its last scan.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::scan::{FindingDto, ItemLocation};

/// What kind of installable thing a discovery pass found: one variant per
/// ecosystem it walks. A watched folder is not a kind — it is a root the
/// walkers look inside, so it never becomes an item of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscoveredKind {
    NpmPackage,
    PyPiPackage,
    BrowserExtension,
    HomebrewPackage,
    /// Obsidian community plugin installed in a vault's `.obsidian/plugins/<id>/`.
    ObsidianPlugin,
    /// Oh My Zsh plugin or theme: built-in (enabled in `~/.zshrc`) or under `$ZSH/custom/`.
    OhMyZshPlugin,
    /// Insomnia plugin installed under `~/Library/Application Support/Insomnia/plugins/`.
    InsomniaPlugin,
    /// Figma desktop plugin loaded from a local folder (`localFileExtensions` in settings).
    FigmaPlugin,
    /// Visual Studio / VS Code marketplace extension installed under an editor's
    /// `extensions/` directory (VS Code, VS Code Insiders, and Cursor, which is a
    /// VS Code fork and installs the same `.vsix` packages).
    VscodeExtension,
    /// Cursor Agent Plugin installed under `~/.cursor/plugins/` (`local/` or a
    /// marketplace `cache/` tree carrying `.cursor-plugin/plugin.json` or an
    /// agent-plugins root `plugin.json`).
    CursorPlugin,
    /// Raycast extension installed under `~/.config/raycast/extensions/`.
    RaycastExtension,
    /// Neovim / Vim plugin installed under `~/.local/share/nvim/` (`lazy/`, `site/pack/`, `plugged/`).
    NeovimPlugin,
    /// ComfyUI custom node pack installed under `ComfyUI/custom_nodes/`.
    ComfyUiPlugin,
}

impl DiscoveredKind {
    /// Every variant, in display order.
    pub const ALL: [DiscoveredKind; 13] = [
        DiscoveredKind::NpmPackage,
        DiscoveredKind::PyPiPackage,
        DiscoveredKind::BrowserExtension,
        DiscoveredKind::HomebrewPackage,
        DiscoveredKind::ObsidianPlugin,
        DiscoveredKind::OhMyZshPlugin,
        DiscoveredKind::InsomniaPlugin,
        DiscoveredKind::FigmaPlugin,
        DiscoveredKind::VscodeExtension,
        DiscoveredKind::CursorPlugin,
        DiscoveredKind::RaycastExtension,
        DiscoveredKind::NeovimPlugin,
        DiscoveredKind::ComfyUiPlugin,
    ];

    /// Short chip text for the inventory UI, e.g. "npm", "Browser Ext".
    pub fn badge_label(&self) -> &'static str {
        match self {
            DiscoveredKind::NpmPackage => "npm",
            DiscoveredKind::PyPiPackage => "PyPI",
            DiscoveredKind::BrowserExtension => "Browser Ext",
            DiscoveredKind::HomebrewPackage => "Homebrew",
            DiscoveredKind::ObsidianPlugin => "Obsidian",
            DiscoveredKind::OhMyZshPlugin => "Oh My Zsh",
            DiscoveredKind::InsomniaPlugin => "Insomnia",
            DiscoveredKind::FigmaPlugin => "Figma",
            DiscoveredKind::VscodeExtension => "VS Code",
            DiscoveredKind::CursorPlugin => "Cursor",
            DiscoveredKind::RaycastExtension => "Raycast",
            DiscoveredKind::NeovimPlugin => "Neovim",
            DiscoveredKind::ComfyUiPlugin => "ComfyUI",
        }
    }

    /// Ecosystem id used as the inventory filter key and as a safe mark's `ecosystem`.
    pub fn ecosystem_name(&self) -> &'static str {
        match self {
            DiscoveredKind::NpmPackage => "npm",
            DiscoveredKind::PyPiPackage => "pypi",
            DiscoveredKind::BrowserExtension => "browser-extension",
            DiscoveredKind::HomebrewPackage => "brew",
            DiscoveredKind::ObsidianPlugin => "obsidian",
            DiscoveredKind::OhMyZshPlugin => "omz",
            DiscoveredKind::InsomniaPlugin => "insomnia",
            DiscoveredKind::FigmaPlugin => "figma",
            DiscoveredKind::VscodeExtension => "vscode",
            DiscoveredKind::CursorPlugin => "cursor",
            DiscoveredKind::RaycastExtension => "raycast",
            DiscoveredKind::NeovimPlugin => "nvim",
            DiscoveredKind::ComfyUiPlugin => "comfyui",
        }
    }

    /// Stable snake_case id for persistence and filtering; the inverse of [`Self::from_key`].
    pub fn as_key(self) -> &'static str {
        match self {
            DiscoveredKind::NpmPackage => "npm_package",
            DiscoveredKind::PyPiPackage => "pypi_package",
            DiscoveredKind::BrowserExtension => "browser_extension",
            DiscoveredKind::HomebrewPackage => "homebrew_package",
            DiscoveredKind::ObsidianPlugin => "obsidian_plugin",
            DiscoveredKind::OhMyZshPlugin => "ohmyzsh_plugin",
            DiscoveredKind::InsomniaPlugin => "insomnia_plugin",
            DiscoveredKind::FigmaPlugin => "figma_plugin",
            DiscoveredKind::VscodeExtension => "vscode_extension",
            DiscoveredKind::CursorPlugin => "cursor_plugin",
            DiscoveredKind::RaycastExtension => "raycast_extension",
            DiscoveredKind::NeovimPlugin => "neovim_plugin",
            DiscoveredKind::ComfyUiPlugin => "comfyui_plugin",
        }
    }

    /// Parses what [`Self::as_key`] wrote; `None` for anything else.
    pub fn from_key(value: &str) -> Option<Self> {
        match value {
            "npm_package" => Some(Self::NpmPackage),
            "pypi_package" => Some(Self::PyPiPackage),
            "browser_extension" => Some(Self::BrowserExtension),
            "homebrew_package" => Some(Self::HomebrewPackage),
            "obsidian_plugin" => Some(Self::ObsidianPlugin),
            "ohmyzsh_plugin" => Some(Self::OhMyZshPlugin),
            "insomnia_plugin" => Some(Self::InsomniaPlugin),
            "figma_plugin" => Some(Self::FigmaPlugin),
            "vscode_extension" => Some(Self::VscodeExtension),
            "cursor_plugin" => Some(Self::CursorPlugin),
            "raycast_extension" => Some(Self::RaycastExtension),
            "neovim_plugin" => Some(Self::NeovimPlugin),
            "comfyui_plugin" => Some(Self::ComfyUiPlugin),
            // "custom_folder" is retired: a watched folder is a search root,
            // never an inventory item. Rows saved under it fail to parse and
            // are dropped on load.
            _ => None,
        }
    }
}

/// One thing the discovery pass found on this Mac: a spec with its last scan verdict
/// and every installed copy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredItem {
    /// Which ecosystem walker produced this item.
    pub kind: DiscoveredKind,
    /// Package or extension name.
    pub name: String,
    /// Installed version, when readable.
    pub version: String,
    /// Where the walker found it ("Global npm", "Homebrew", …).
    pub source_label: String,
    /// Primary install directory; mirrors the first entry of [`Self::locations`].
    pub location_path: String,
    /// Scan target spec the engine accepts, e.g. `npm:left-pad@1.3.0`.
    pub scan_spec: String,
    /// Verdict label of the last scan of this spec, if it has been scanned.
    pub last_verdict: Option<String>,
    /// Risk score from the same scan as [`Self::last_verdict`].
    pub last_risk_score: Option<u32>,
    /// When this spec was last scanned, if a scan completed for it.
    #[serde(default)]
    pub last_scanned_at: Option<DateTime<Utc>>,
    /// SHA-256 of the scanned artifact. Safe marks are keyed by this hash.
    #[serde(default)]
    pub content_hash: Option<String>,
    /// Reasons the last scan blocked or flagged this package.
    #[serde(default)]
    pub findings: Vec<FindingDto>,
    /// Every installed copy of this spec. `location_path` / `source_label` mirror the first
    /// entry. Empty for items without an install directory (manifest-declared dependencies).
    #[serde(default)]
    pub locations: Vec<ItemLocation>,
}

impl DiscoveredItem {
    /// The last scan's verdict. Inventory chips and "needs attention" use this.
    pub fn effective_verdict(&self) -> Option<String> {
        self.last_verdict.clone()
    }

    /// Risk score from the same scan as [`Self::effective_verdict`].
    pub fn effective_risk_score(&self) -> Option<u32> {
        self.last_risk_score
    }
}

/// Pseudo-verdict stored on an inventory item whose scan job could not produce a report
/// (registry 404, fetch error, …). It is a terminal state for progress accounting, not a
/// security verdict: the item is neither clean nor flagged and will be re-submitted by the
/// next batch scan.
pub const SCAN_FAILED_VERDICT: &str = "SCAN_FAILED";

#[cfg(test)]
mod kind_key_tests {
    use super::*;

    #[test]
    fn discovered_kind_keys_round_trip() {
        for kind in DiscoveredKind::ALL {
            assert_eq!(DiscoveredKind::from_key(kind.as_key()), Some(kind));
        }
    }

    /// `custom_folder` is retired: a watched folder is a search root, never an
    /// item. Rows saved under it fail to parse, so `inventory_db::load` drops
    /// them and the next disk walk rewrites the snapshot without them.
    #[test]
    fn retired_custom_folder_rows_fail_to_parse() {
        let body = r#"{
            "kind": "custom_folder",
            "name": "me",
            "version": "workspace",
            "source_label": "Watched Folder",
            "location_path": "/Users/me",
            "scan_spec": "/Users/me",
            "last_verdict": null,
            "last_risk_score": null,
            "content_hash": null,
            "findings": [],
            "locations": []
        }"#;
        assert!(serde_json::from_str::<DiscoveredItem>(body).is_err());
    }
}
