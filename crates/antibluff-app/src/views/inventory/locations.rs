//! Install-place matching, location bucket derivation, row sublines, and
//! location-menu search filtering.

use std::collections::HashSet;

use antibluff_ipc::{DiscoveredItem, DiscoveredKind};

use crate::views::ui::{
    LocationBucket, install_location, install_place, installs_summary, location_buckets,
    location_key_label, location_parent_hint, plural,
};

use super::model::{InventoryLocationVm, InventoryStatusFilter};

/// An item's install places as (source, path) pairs, falling back to the legacy
/// single-place fields when no locations list exists.
pub(super) fn item_place_refs(item: &DiscoveredItem) -> Vec<(&str, &str)> {
    if item.locations.is_empty() {
        vec![(item.source_label.as_str(), item.location_path.as_str())]
    } else {
        item.locations
            .iter()
            .map(|loc| (loc.source_label.as_str(), loc.path.as_str()))
            .collect()
    }
}

/// True when any of the item's install places resolves to the location key.
pub(super) fn item_in_location(item: &DiscoveredItem, key: &str) -> bool {
    item_place_refs(item)
        .into_iter()
        .any(|(source, path)| install_location(source, path).is_some_and(|loc| loc.key == key))
}

/// Subline for one row. With a location selected, name that folder instead of
/// every other install of the same package.
pub(super) fn place_summary(
    item: &DiscoveredItem,
    place_refs: &[(&str, &str)],
    location: Option<&str>,
) -> (String, String) {
    let Some(key) = location else {
        return installs_summary(&item.source_label, &item.location_path, place_refs);
    };
    let shown: Vec<(&str, &str)> = place_refs
        .iter()
        .copied()
        .filter(|(source, path)| install_location(source, path).is_some_and(|loc| loc.key == key))
        .collect();
    if shown.is_empty() {
        return installs_summary(&item.source_label, &item.location_path, place_refs);
    }
    if shown.len() == 1 {
        let (source, path) = shown[0];
        let label = install_location(source, path)
            .map(|loc| loc.label)
            .unwrap_or_else(|| install_place(source, path));
        let tip = if path.is_empty() {
            String::new()
        } else {
            path.to_string()
        };
        return (label, tip);
    }
    installs_summary(&item.source_label, &item.location_path, &shown)
}

/// Folders for the current source and status. A folder from another source is
/// left out. The selected folder stays, at a zero count, when the other filters
/// empty it.
pub(super) fn location_rows(
    items: &[DiscoveredItem],
    kind: Option<DiscoveredKind>,
    status: InventoryStatusFilter,
    selected: Option<&str>,
) -> Vec<InventoryLocationVm> {
    let mut places = Vec::new();
    for item in items {
        if kind.is_some_and(|expected| item.kind != expected) {
            continue;
        }
        if !status.matches(item) {
            continue;
        }
        let mut seen = HashSet::new();
        for (source, path) in item_place_refs(item) {
            if let Some(loc) = install_location(source, path)
                && seen.insert(loc.key.clone())
            {
                places.push(loc);
            }
        }
    }
    let mut buckets = location_buckets(places);
    if let Some(key) = selected
        && !buckets.iter().any(|bucket| bucket.key == key)
    {
        let path = if key.starts_with("src:") {
            String::new()
        } else {
            key.to_string()
        };
        buckets.push(LocationBucket {
            key: key.to_string(),
            label: location_key_label(key),
            path,
            count: 0,
        });
    }
    buckets
        .into_iter()
        .map(|bucket| {
            let subtitle = location_parent_hint(&bucket.path);
            let tip = if bucket.path.is_empty() {
                plural(bucket.count, "package", "packages")
            } else {
                format!(
                    "{} · {}",
                    plural(bucket.count, "package", "packages"),
                    bucket.path
                )
            };
            InventoryLocationVm {
                key: bucket.key,
                label: bucket.label,
                path: bucket.path,
                subtitle,
                tip,
                count: bucket.count,
            }
        })
        .collect()
}

/// Location rows whose label or path contains the query, case-insensitively; an
/// empty query keeps every row.
pub(super) fn matching_locations(
    locations: &[InventoryLocationVm],
    query: &str,
) -> Vec<InventoryLocationVm> {
    let query = query.trim();
    if query.is_empty() {
        return locations.to_vec();
    }
    let query = query.to_ascii_lowercase();
    locations
        .iter()
        .filter(|loc| {
            loc.label.to_ascii_lowercase().contains(&query)
                || loc.path.to_ascii_lowercase().contains(&query)
        })
        .cloned()
        .collect()
}
