//! Merging freshly discovered inventory rows into [`SharedAppState`] while
//! preserving in-memory verdicts, hashes, findings, and local safe marks.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use antibluff_ipc::{
    DiscoveredItem, DiscoveredKind, PersistedItemRecord, load_safe_marks, safe_marks_contain,
};

use crate::discovery::INVENTORY_SOURCES;

use super::discovery_flow::DISCOVERY_GENERATION;
use super::runtime::SharedAppState;

/// Decorate `items` from persisted records, carry over any newer in-memory
/// verdict/hash/findings from `previous`, and apply local safe marks.
fn decorate_and_carry_verdicts(
    items: &mut [DiscoveredItem],
    previous: &HashMap<String, DiscoveredItem>,
    item_records: &HashMap<String, PersistedItemRecord>,
) {
    // Persisted records first (verdicts, findings), then whatever the in-memory items
    // learned since the last persist wins.
    crate::scan_runtime::decorate_discovered(items, item_records);
    let marks = load_safe_marks();
    for item in items {
        if let Some(prev) = previous.get(&item.scan_spec) {
            item.last_verdict = prev.last_verdict.clone();
            item.last_risk_score = prev.last_risk_score;
            item.last_scanned_at = prev.last_scanned_at;
            item.content_hash = prev.content_hash.clone();
            item.findings = prev.findings.clone();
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

/// Serializes full `inventory.db` rewrites so concurrent source toggles never
/// clobber newer snapshots with older ones.
static INVENTORY_DB_WRITE: Mutex<()> = Mutex::new(());
/// True while a coalesced background `inventory.db` rewrite is pending.
static INVENTORY_DB_QUEUED: AtomicBool = AtomicBool::new(false);

/// Schedules a background `inventory.db` rewrite from the latest in-memory
/// `discovered_items`, coalescing rapid source toggles.
pub(super) fn persist_inventory_snapshot_async(state: &SharedAppState) {
    if INVENTORY_DB_QUEUED
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
    {
        let shared = state.clone();
        std::thread::spawn(move || {
            INVENTORY_DB_QUEUED.store(false, Ordering::SeqCst);
            let _write = INVENTORY_DB_WRITE
                .lock()
                .unwrap_or_else(|err| err.into_inner());
            let snapshot = {
                let Ok(guard) = shared.lock() else {
                    return;
                };
                guard.discovered_items.clone()
            };
            crate::inventory_db::replace_all(&snapshot);
        });
    }
}

/// Install a discovery snapshot. `settled` is the end of the walk. A checkpoint
/// keeps packages already on screen whose spec is not in `items` yet.
pub(super) fn publish_discovered(
    state: &SharedAppState,
    generation: u64,
    mut items: Vec<DiscoveredItem>,
    settled: bool,
    announce: bool,
) {
    if DISCOVERY_GENERATION.load(Ordering::SeqCst) != generation {
        return;
    }
    let Ok(mut guard) = state.lock() else {
        return;
    };
    if DISCOVERY_GENERATION.load(Ordering::SeqCst) != generation {
        return;
    }
    items.retain(|item| guard.config.inventory_settings.is_enabled(item.kind));
    let previous: HashMap<String, DiscoveredItem> = guard
        .discovered_items
        .iter()
        .filter(|item| {
            item.last_verdict.is_some()
                || item.last_scanned_at.is_some()
                || item.content_hash.is_some()
        })
        .map(|item| (item.scan_spec.clone(), item.clone()))
        .collect();
    decorate_and_carry_verdicts(&mut items, &previous, &guard.item_records);
    if !settled {
        let known: HashSet<String> = items.iter().map(|item| item.scan_spec.clone()).collect();
        for old in guard.discovered_items.iter().cloned() {
            if !known.contains(&old.scan_spec)
                && guard.config.inventory_settings.is_enabled(old.kind)
            {
                items.push(old);
            }
        }
    }
    let count = items.len();
    guard.discovered_items = items;
    if settled {
        guard.loaded_sources = INVENTORY_SOURCES
            .iter()
            .map(|(_, kind)| *kind)
            .filter(|kind| guard.config.inventory_settings.is_enabled(*kind))
            .collect();
        guard.loading_sources.clear();
        guard.inventory_settled = true;
        guard.discovery = None;
        if announce && guard.active_scan.is_none() {
            guard.status_banner = format!("Rediscovered {count} packages and extensions");
        }
    }
    let snapshot = guard.discovered_items.clone();
    drop(guard);
    if settled {
        let _write = INVENTORY_DB_WRITE
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        crate::inventory_db::replace_all(&snapshot);
    } else if !snapshot.is_empty() {
        crate::inventory_db::upsert(&snapshot);
    }
}

/// Swap in one source's fresh rows, carrying verdicts, hashes, findings, and safe marks over from the rows they replace.
pub(super) fn merge_source(
    state: &SharedAppState,
    kind: DiscoveredKind,
    mut items: Vec<DiscoveredItem>,
) {
    let snapshot_to_upsert = {
        let Ok(mut guard) = state.lock() else {
            return;
        };
        if !guard.config.inventory_settings.is_enabled(kind) {
            guard.loading_sources.remove(&kind);
            return;
        }
        let previous: HashMap<String, DiscoveredItem> = guard
            .discovered_items
            .iter()
            .filter(|item| item.kind == kind)
            .filter(|item| {
                item.last_verdict.is_some()
                    || item.last_scanned_at.is_some()
                    || item.content_hash.is_some()
            })
            .map(|item| (item.scan_spec.clone(), item.clone()))
            .collect();
        decorate_and_carry_verdicts(&mut items, &previous, &guard.item_records);
        guard.discovered_items.retain(|item| item.kind != kind);
        let to_upsert = items.clone();
        guard.discovered_items.extend(items);
        guard.loading_sources.remove(&kind);
        guard.loaded_sources.insert(kind);
        to_upsert
    };
    if !snapshot_to_upsert.is_empty() {
        crate::inventory_db::upsert(&snapshot_to_upsert);
    }
}
