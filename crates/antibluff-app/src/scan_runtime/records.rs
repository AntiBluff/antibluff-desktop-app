//! Inventory item records: applying a saved scan verdict back onto discovered items and
//! persisting them into `item_records` and SQLite.

use std::collections::HashMap;

use antibluff_ipc::{DiscoveredItem, PersistedItemRecord, load_safe_marks, safe_marks_contain};

use crate::state::RuntimeAppState;

/// Copy saved records onto freshly discovered items — by spec first, install path second —
/// then let a safe mark override the stored verdict.
pub fn decorate_discovered(
    items: &mut [DiscoveredItem],
    records: &HashMap<String, PersistedItemRecord>,
) {
    let marks = load_safe_marks();
    for item in items {
        if let Some(saved) = records
            .get(&item.scan_spec)
            .or_else(|| records.get(&item.location_path))
        {
            item.last_verdict = saved.last_verdict.clone();
            item.last_risk_score = saved.last_risk_score;
            item.last_scanned_at = saved.last_scanned_at;
            item.content_hash = saved.content_hash.clone();
            item.findings = saved.findings.clone();
        }
        if item
            .content_hash
            .as_deref()
            .is_some_and(|hash| safe_marks_contain(&marks, hash))
        {
            item.last_verdict = Some("MARKED_SAFE".to_string());
            item.last_risk_score = Some(0);
        }
    }
}

/// Save every inventory item's scan state into `item_records`.
pub fn sync_item_records(guard: &mut RuntimeAppState) {
    sync_item_records_where(guard, |_| true);
}

/// Save the scan state of the items a job with these targets applies to: items scanned under
/// their on-device target, spec or path, and items with an install location at that path.
///
/// A finished job changes a handful of items. Saving all of them after every job made a long
/// scan spend its time copying the findings and locations of items that had not changed.
pub(super) fn sync_item_records_of(guard: &mut RuntimeAppState, targets: &[String]) {
    sync_item_records_where(guard, |item| {
        targets
            .iter()
            .any(|target| crate::scan_runtime::target_matches_item(target, item))
    });
}

/// Save the scan state of every item `touched` selects: keyed by both `scan_spec` and
/// install path in `item_records`, and upserted into the inventory database.
fn sync_item_records_where(guard: &mut RuntimeAppState, touched: impl Fn(&DiscoveredItem) -> bool) {
    let mut saved = Vec::new();
    for item in &guard.discovered_items {
        if !touched(item) {
            continue;
        }
        if item.last_verdict.is_none()
            && item.last_scanned_at.is_none()
            && item.content_hash.is_none()
            && item.findings.is_empty()
        {
            continue;
        }
        let record = PersistedItemRecord {
            last_verdict: item.last_verdict.clone(),
            last_risk_score: item.last_risk_score,
            last_scanned_at: item.last_scanned_at,
            content_hash: item.content_hash.clone(),
            findings: item.findings.clone(),
            locations: item.locations.clone(),
        };
        if item.location_path != item.scan_spec {
            guard
                .item_records
                .insert(item.location_path.clone(), record.clone());
        }
        guard.item_records.insert(item.scan_spec.clone(), record);
        saved.push(item.clone());
    }
    if !saved.is_empty() {
        crate::inventory_db::upsert(&saved);
    }
}
