//! The window's navigation tabs.

/// The page the window is showing. `Shield` is the page the sidebar labels
/// "Settings".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Home,
    Inventory,
    Shield,
}

impl ActiveTab {
    /// The tab's slot, used to key each page's scroll state.
    pub(super) fn index(self) -> usize {
        match self {
            ActiveTab::Home => 0,
            ActiveTab::Inventory => 1,
            ActiveTab::Shield => 2,
        }
    }

    /// The persisted key for this tab.
    pub(crate) fn as_key(self) -> &'static str {
        match self {
            ActiveTab::Home => "home",
            ActiveTab::Inventory => "inventory",
            ActiveTab::Shield => "shield",
        }
    }

    /// The tab a persisted key names; an unknown key opens Home.
    pub(crate) fn from_key(value: &str) -> Self {
        match value {
            "inventory" => ActiveTab::Inventory,
            "shield" => ActiveTab::Shield,
            _ => ActiveTab::Home,
        }
    }
}
