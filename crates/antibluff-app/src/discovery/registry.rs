//! Shared inventory bookkeeping: the dedup index and item constructors used by
//! every source discovery module.

use std::collections::HashMap;

use antibluff_ipc::{DiscoveredItem, ItemLocation};

/// Dedup key (`ecosystem:name@version`, `ext:<id>:<version>`) to the index of
/// the inventory item that owns it. A spec seen again adds an install location to that item
/// instead of a second row.
pub(super) type SeenSpecs = HashMap<String, usize>;

/// Insert `item` under `key`, or merge `location` into the item already holding that key.
/// Returns true when a new item was added.
pub(super) fn add_item(
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    key: String,
    mut item: DiscoveredItem,
    location: Option<ItemLocation>,
) -> bool {
    if let Some(&idx) = seen.get(&key) {
        if let (Some(existing), Some(loc)) = (items.get_mut(idx), location)
            && !existing.locations.iter().any(|l| l.path == loc.path)
        {
            if existing.locations.is_empty() {
                existing.location_path = loc.path.clone();
                existing.source_label = loc.source_label.clone();
            }
            existing.locations.push(loc);
        }
        return false;
    }
    if let Some(loc) = location {
        item.location_path = loc.path.clone();
        item.source_label = loc.source_label.clone();
        item.locations = vec![loc];
    }
    seen.insert(key, items.len());
    items.push(item);
    true
}

/// A `DiscoveredItem` with every optional field empty. Source modules without an install
/// directory (manifest-declared dependencies, watched folders) fill it in before `add_item`.
pub(super) fn blank_item(
    kind: antibluff_ipc::DiscoveredKind,
    name: String,
    version: String,
    scan_spec: String,
) -> DiscoveredItem {
    DiscoveredItem {
        kind,
        name,
        version,
        source_label: String::new(),
        location_path: String::new(),
        scan_spec,
        last_verdict: None,
        last_risk_score: None,
        last_scanned_at: None,
        content_hash: None,
        findings: Vec::new(),
        locations: Vec::new(),
    }
}
