//! Inventory page model: status/sort filters and the view-model rows the table
//! paints from.

use antibluff_ipc::{DiscoveredItem, DiscoveredKind};
use gpui_kit::SharedString;

use crate::scan_runtime::ScanTargetPhase;
use crate::views::ui::{VerdictCategory, fmt_count, item_category, live, plural};

pub(crate) use crate::discovery::{INVENTORY_SOURCES as SOURCES, default_inventory_source};

/// Header subtitle: total items, how many are scanned, and the failed count when
/// nonzero.
pub(crate) fn coverage_subtitle(total: usize, scanned: usize, failed: usize) -> String {
    let mut line = format!(
        "{} on this Mac · {} scanned",
        plural(total, "item", "items"),
        fmt_count(scanned)
    );
    if failed > 0 {
        line.push_str(&format!(" · {} failed", fmt_count(failed)));
    }
    line
}

/// Labels match the status chips on the rows, so a filter shows exactly the rows
/// carrying that chip. "Needs attention" is Blocked + Suspicious, the set the
/// home page counts; "Not scanned" is every row without a verdict — the Not
/// scanned and Scan failed chips, the set the home page counts as Unscanned.
pub(super) const STATUS_FILTERS: [(&str, InventoryStatusFilter); 7] = [
    ("Any status", InventoryStatusFilter::All),
    ("Needs attention", InventoryStatusFilter::Attention),
    ("Blocked", InventoryStatusFilter::Blocked),
    ("Suspicious", InventoryStatusFilter::Suspicious),
    ("Low risk", InventoryStatusFilter::LowRisk),
    ("Clean", InventoryStatusFilter::Clean),
    ("Not scanned", InventoryStatusFilter::NotScanned),
];

/// Status filter on the inventory page. Buckets follow [`VerdictCategory`];
/// [`Self::NotScanned`] is the rest — rows with no category at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InventoryStatusFilter {
    All,
    /// Blocked or Suspicious.
    Attention,
    Blocked,
    Suspicious,
    LowRisk,
    Clean,
    /// No verdict category: never scanned, scan-failed, or unknown. The same
    /// set the home page counts as Unscanned.
    NotScanned,
}

impl InventoryStatusFilter {
    /// Stable key this filter is persisted under.
    pub(crate) fn as_key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Attention => "attention",
            Self::Blocked => "blocked",
            Self::Suspicious => "suspicious",
            Self::LowRisk => "low_risk",
            Self::Clean => "clean",
            Self::NotScanned => "not_scanned",
        }
    }

    /// Restores the filter from its persisted key, folding keys retired by earlier
    /// filter sets onto their closest bucket.
    pub(crate) fn from_key(value: &str) -> Self {
        match value {
            "attention" => Self::Attention,
            // "malicious" and "cve" are keys from earlier filter sets.
            "blocked" | "malicious" => Self::Blocked,
            "suspicious" => Self::Suspicious,
            "low_risk" | "cve" => Self::LowRisk,
            "clean" => Self::Clean,
            "not_scanned" => Self::NotScanned,
            _ => Self::All,
        }
    }

    /// True when the item's verdict category falls in this bucket. `All` keeps
    /// every item; `NotScanned` keeps the ones with no category, so a failed
    /// scan stays findable alongside a never-scanned one.
    pub(super) fn matches(self, item: &DiscoveredItem) -> bool {
        let category = item_category(item);
        match self {
            Self::All => true,
            Self::Attention => category.is_some_and(VerdictCategory::needs_attention),
            Self::Blocked => category == Some(VerdictCategory::Blocked),
            Self::Suspicious => category == Some(VerdictCategory::Suspicious),
            Self::LowRisk => category == Some(VerdictCategory::LowRisk),
            Self::Clean => category == Some(VerdictCategory::Clean),
            Self::NotScanned => category.is_none(),
        }
    }

    /// Dot in the status menu. "Any status" has none; the others use the chip
    /// hues — attention in caution red, blocked in the hazard yellow,
    /// suspicious in caution red, low risk neutral, clean in all-clear green.
    pub(super) fn dot_color(self) -> Option<u32> {
        match self {
            Self::All => None,
            Self::Attention => Some(live().red),
            Self::Blocked => Some(live().signal),
            Self::Suspicious => Some(live().red),
            Self::LowRisk => Some(live().ink_soft),
            Self::Clean => Some(live().green),
            // The hue the Not scanned and Scan failed chips carry.
            Self::NotScanned => Some(live().faint),
        }
    }
}

/// Sort order of the inventory table. The PACKAGE and LAST SCANNED column
/// headers switch columns or flip between ascending and descending.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InventorySort {
    NameAsc,
    NameDesc,
    ScannedDesc,
    ScannedAsc,
}

impl InventorySort {
    /// Stable key this sort order is persisted under.
    pub(crate) fn as_key(self) -> &'static str {
        match self {
            Self::NameAsc => "name_asc",
            Self::NameDesc => "name_desc",
            Self::ScannedDesc => "scanned_desc",
            Self::ScannedAsc => "scanned_asc",
        }
    }

    /// Restores the sort from its persisted key; anything unknown is ascending name.
    pub(crate) fn from_key(value: &str) -> Self {
        match value {
            "name_desc" => Self::NameDesc,
            "scanned_desc" => Self::ScannedDesc,
            "scanned_asc" => Self::ScannedAsc,
            _ => Self::NameAsc,
        }
    }

    /// Switches to name order (ascending), or flips direction if already sorted by name.
    pub(super) fn toggle_name(self) -> Self {
        match self {
            Self::NameAsc => Self::NameDesc,
            Self::NameDesc | Self::ScannedDesc | Self::ScannedAsc => Self::NameAsc,
        }
    }

    /// Switches to last-scanned order (newest first), or flips direction if already sorted by it.
    pub(super) fn toggle_scanned(self) -> Self {
        match self {
            Self::ScannedDesc => Self::ScannedAsc,
            Self::ScannedAsc | Self::NameAsc | Self::NameDesc => Self::ScannedDesc,
        }
    }
}

/// Rebuild key for the page snapshot: the state's change counter, current
/// minute (for relative scan times), plus every filter, sort, and page.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct InventoryCacheKey {
    pub stamp_seq: u64,
    pub minute_bucket: i64,
    pub filter: DiscoveredKind,
    pub status: InventoryStatusFilter,
    pub location: Option<String>,
    pub sort: InventorySort,
    pub page: usize,
}

/// One folder in the location menu. `path` is what the search box matches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InventoryLocationVm {
    pub key: String,
    pub label: String,
    pub path: String,
    /// Short parent path (or empty for source-wide groups) under the label.
    pub subtitle: String,
    pub tip: String,
    pub count: usize,
}

/// One table row's render data: resolved strings, colours, and scan phase.
#[derive(Clone)]
pub(crate) struct InventoryRowVm {
    pub index: usize,
    pub kind: DiscoveredKind,
    /// Whether a live scan covers this row: the mark rotates grey while its
    /// job waits in a queue, green while it is the one being scanned.
    pub scan_phase: ScanTargetPhase,
    pub name: SharedString,
    pub version: SharedString,
    pub subline: SharedString,
    /// The item's registry spec: the finding window opens by it.
    pub scan_spec: SharedString,
    /// The target the row's Scan button submits: the item's on-disk copy when one exists.
    pub scan_target: SharedString,
    pub verdict_color: u32,
    pub verdict_label: &'static str,
    pub has_findings: bool,
    /// At least one published advisory (OSV / GHSA / PYSEC), not a malicious-package report.
    pub known_cve: bool,
    /// Full path, or a short list of places, shown on hover. The row itself
    /// only carries [`Self::subline`].
    pub location_tip: SharedString,
    /// Human-readable relative scan time (`Just now`, `5m ago`, `Never`, `—`).
    pub last_scanned: SharedString,
    /// Exact local timestamp shown on hover, empty when no timestamp is recorded.
    pub last_scanned_tip: SharedString,
    /// True when no scan timestamp is recorded, so the cell renders fainter.
    pub last_scanned_muted: bool,
}

/// The page snapshot the inventory renders from, rebuilt when the key changes.
#[derive(Clone)]
pub(crate) struct InventoryPageCache {
    pub key: InventoryCacheKey,
    pub subtitle: SharedString,
    pub scan_label: SharedString,
    pub scanning: bool,
    pub filtered_count: usize,
    pub window: crate::views::ui::PageWindow,
    pub rows: Vec<InventoryRowVm>,
    pub locations: Vec<InventoryLocationVm>,
    /// Packages in each source, ignoring the location and status filters.
    pub source_counts: [usize; SOURCES.len()],
    /// True when that source is enabled in Settings > Inventory.
    pub source_enabled: [bool; SOURCES.len()],
    /// True once that source has been read from disk. A zero count before that
    /// means it has not been loaded, not that it is empty.
    pub source_loaded: [bool; SOURCES.len()],
    pub source_loading: [bool; SOURCES.len()],
    pub selected_source_loading: bool,
    /// Packages each status menu row would leave, given the source and location filters.
    pub status_counts: [usize; STATUS_FILTERS.len()],
    /// Packages "All locations" would leave, given the source and status filters.
    pub location_all_count: usize,
}
