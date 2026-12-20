//! Pure inventory logic: matching, sorting, and source/status counts.

use std::cmp::Ordering;

use antibluff_ipc::{DiscoveredItem, DiscoveredKind};

pub(super) use super::locations::{
    item_in_location, item_place_refs, location_rows, matching_locations, place_summary,
};
use super::model::{InventorySort, SOURCES};

impl super::super::AntiBluffMainWindow {
    /// True when an item passes the active source, location, and status filters.
    pub(super) fn inventory_matches(&self, item: &DiscoveredItem) -> bool {
        let kind_ok = item.kind == self.discovery_filter;
        let location_ok = self
            .inventory_location
            .as_deref()
            .is_none_or(|key| item_in_location(item, key));
        kind_ok && location_ok && self.inventory_status.matches(item)
    }
}

/// Zero-allocation ASCII case-insensitive lexicographical comparison.
fn cmp_ascii_ignore_case(a: &str, b: &str) -> Ordering {
    a.bytes()
        .map(|c| c.to_ascii_lowercase())
        .cmp(b.bytes().map(|c| c.to_ascii_lowercase()))
}

/// Case-insensitive name, then version. Descending reverses both.
fn inventory_name_ord(a: &DiscoveredItem, b: &DiscoveredItem) -> Ordering {
    cmp_ascii_ignore_case(&a.name, &b.name)
        .then_with(|| cmp_ascii_ignore_case(&a.version, &b.version))
}

/// Sorts the items in place by name or by last-scanned timestamp.
/// Items without a scan timestamp always sort after scanned items, with ties
/// broken by case-insensitive name then version.
pub(super) fn sort_inventory_items(items: &mut [&DiscoveredItem], sort: InventorySort) {
    items.sort_by(|a, b| match sort {
        InventorySort::NameAsc => inventory_name_ord(a, b),
        InventorySort::NameDesc => inventory_name_ord(a, b).reverse(),
        InventorySort::ScannedDesc => match (a.last_scanned_at, b.last_scanned_at) {
            (Some(ta), Some(tb)) => tb.cmp(&ta).then_with(|| inventory_name_ord(a, b)),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => inventory_name_ord(a, b),
        },
        InventorySort::ScannedAsc => match (a.last_scanned_at, b.last_scanned_at) {
            (Some(ta), Some(tb)) => ta.cmp(&tb).then_with(|| inventory_name_ord(a, b)),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => inventory_name_ord(a, b),
        },
    });
}

/// Counts the items of each source across the whole inventory.
pub(crate) fn source_totals(items: &[DiscoveredItem]) -> [usize; SOURCES.len()] {
    let mut counts = [0; SOURCES.len()];
    for item in items {
        if let Some(index) = SOURCES.iter().position(|(_, kind)| *kind == item.kind) {
            counts[index] += 1;
        }
    }
    counts
}

/// Counts, per status option, the items the source and location filters would
/// leave, for the number shown beside each option in the status menu. The
/// options overlap: `All` counts every item and `Attention` its Blocked +
/// Suspicious subset.
pub(super) fn status_option_counts(
    items: &[DiscoveredItem],
    kind: Option<DiscoveredKind>,
    location: Option<&str>,
) -> [usize; super::model::STATUS_FILTERS.len()] {
    let mut counts = [0; super::model::STATUS_FILTERS.len()];
    for item in items {
        if kind.is_some_and(|expected| item.kind != expected) {
            continue;
        }
        if location.is_some_and(|key| !item_in_location(item, key)) {
            continue;
        }
        for (index, (_, status)) in super::model::STATUS_FILTERS.iter().enumerate() {
            if status.matches(item) {
                counts[index] += 1;
            }
        }
    }
    counts
}
