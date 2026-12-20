//! Persisted window chrome and navigation state.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Ascending name order, for state files written before `inventory_sort` existed.
fn default_inventory_sort() -> String {
    "name_asc".to_string()
}

/// Dark palette, for state files written before `theme_mode` existed.
fn default_theme_mode() -> String {
    "dark".to_string()
}

/// IBM Plex Sans UI font, for state files written before `font_family` existed.
fn default_font_family() -> String {
    "ibm_plex_sans".to_string()
}

/// 13 px base UI font size, for state files written before `font_size` existed.
fn default_font_size() -> f32 {
    13.0
}

/// Window chrome that should reopen where the user left it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistedUi {
    /// True once the app has recorded a view; only then does the next launch restore
    /// the fields below.
    pub has_view_state: bool,
    /// Tab the user last looked at: `home`, `inventory`, `shield`, `settings`, `usage`.
    pub active_tab: String,
    /// Discovery-kind filter left on, as a [`crate::DiscoveredKind`] key.
    pub discovery_filter: Option<String>,
    /// Inventory status filter: `all`, `attention`, `blocked`, `suspicious`, `low_risk`, or
    /// `clean`. Older files hold `cve` (now `low_risk`) and `malicious` (now `blocked`).
    pub inventory_status: String,
    /// Inventory location filter. Empty means every folder. A path is one project
    /// directory; a `src:` prefix is a source label such as `Global npm`.
    #[serde(default)]
    pub inventory_location: String,
    /// Inventory name sort: `name_asc` or `name_desc`. Missing values are ascending.
    #[serde(default = "default_inventory_sort")]
    pub inventory_sort: String,
    /// Inventory list page.
    pub inventory_page: usize,
    /// Shield (interception) log page.
    pub shield_log_page: usize,
    /// Watched-folders list page in Settings.
    pub folder_page: usize,
    /// Home recent-scans list page.
    pub home_reports_page: usize,
    /// Findings window page.
    pub findings_page: usize,
    /// Home chart period: `week` or `month`.
    pub chart_period: String,
    /// Home report card currently expanded, if any.
    pub expanded_report: Option<Uuid>,
    /// Draft text in the add-folder field.
    pub add_folder_draft: String,
    #[serde(default)]
    /// Inventory row whose locations are expanded, if any.
    pub expanded_inventory: Option<String>,
    /// Widths the user dragged the panes to, in px. `None` keeps the app's default.
    #[serde(default)]
    pub sidebar_w: Option<f32>,
    #[serde(default)]
    pub inventory_rail_w: Option<f32>,
    #[serde(default)]
    pub settings_rail_w: Option<f32>,
    /// Appearance theme mode: `dark` or `light`.
    #[serde(default = "default_theme_mode")]
    pub theme_mode: String,
    /// UI font family preference key: `ibm_plex_sans`, `tektur`, `ibm_plex_mono`, or `system`.
    #[serde(default = "default_font_family")]
    pub font_family: String,
    /// Base UI font size in px (`11.0`..=`18.0`, default `13.0`).
    #[serde(default = "default_font_size")]
    pub font_size: f32,
}

impl Default for PersistedUi {
    /// Home tab, nothing filtered, every list on page 0.
    fn default() -> Self {
        Self {
            has_view_state: false,
            active_tab: "home".to_string(),
            discovery_filter: None,
            inventory_status: "all".to_string(),
            inventory_location: String::new(),
            inventory_sort: default_inventory_sort(),
            inventory_page: 0,
            shield_log_page: 0,
            folder_page: 0,
            home_reports_page: 0,
            findings_page: 0,
            chart_period: "week".to_string(),
            expanded_report: None,
            add_folder_draft: String::new(),
            expanded_inventory: None,
            sidebar_w: None,
            inventory_rail_w: None,
            settings_rail_w: None,
            theme_mode: default_theme_mode(),
            font_family: default_font_family(),
            font_size: default_font_size(),
        }
    }
}
