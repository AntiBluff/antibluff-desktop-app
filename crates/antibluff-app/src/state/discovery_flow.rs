//! Background inventory discovery: the full disk walk with progress, and the
//! per-source loads that fill the inventory in as each ecosystem finishes.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use antibluff_ipc::DiscoveredKind;

use crate::discovery::{INVENTORY_SOURCES, discover_environment_reporting, discover_source};

use super::discovery_merge::{merge_source, publish_discovered};
use super::runtime::SharedAppState;
use super::types::DiscoveryProgress;

/// Bumped by each full rescan; source loads abandon their work when the number moves under them.
pub(super) static DISCOVERY_GENERATION: AtomicU64 = AtomicU64::new(0);

/// Rescan disk off the UI thread. `announce` updates the status line when this
/// scan is still the latest one.
pub fn spawn_discover_environment(state: SharedAppState, announce: bool) {
    let generation = DISCOVERY_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    if let Ok(mut guard) = state.lock() {
        let found = guard.discovered_items.len();
        guard.discovery = Some(DiscoveryProgress {
            progress_pct: 1,
            folder: "Starting disk rescan".to_string(),
            found,
        });
    }
    std::thread::spawn(move || {
        let (folders, inventory_settings) = {
            let Ok(guard) = state.lock() else {
                return;
            };
            (
                guard.config.watched_folders.clone(),
                guard.config.inventory_settings.clone(),
            )
        };
        if inventory_settings.enabled_count() == 0 {
            publish_discovered(&state, generation, Vec::new(), true, announce);
            return;
        }
        let state_for_progress = state.clone();
        let state_for_checkpoint = state.clone();
        let mut last_paint = Instant::now() - Duration::from_secs(1);
        let mut last_phase = u8::MAX;
        let items = discover_environment_reporting(
            &folders,
            &inventory_settings,
            &mut |path, phase, phases, visited, found| {
                let now = Instant::now();
                if phase == last_phase
                    && now.duration_since(last_paint) < Duration::from_millis(200)
                {
                    return;
                }
                last_paint = now;
                last_phase = phase;
                if DISCOVERY_GENERATION.load(Ordering::SeqCst) != generation {
                    return;
                }
                let Ok(mut guard) = state_for_progress.lock() else {
                    return;
                };
                if DISCOVERY_GENERATION.load(Ordering::SeqCst) != generation {
                    return;
                }
                guard.discovery = Some(DiscoveryProgress {
                    progress_pct: discovery_percent(phase, phases, visited),
                    folder: path.display().to_string(),
                    found,
                });
            },
            &mut |found| {
                // Fixed sources are in. Keep npm the quick pass already showed, and
                // let the other ecosystems appear before the nested project walk.
                publish_discovered(
                    &state_for_checkpoint,
                    generation,
                    found.to_vec(),
                    false,
                    false,
                );
            },
        );
        publish_discovered(&state, generation, items, true, announce);
    });
}

/// Load one source now. No-ops when that source is already loaded or loading.
pub fn spawn_load_source(state: SharedAppState, kind: DiscoveredKind) {
    let generation = DISCOVERY_GENERATION.load(Ordering::SeqCst);
    std::thread::spawn(move || {
        if load_source(&state, kind, generation) {
            settle_if_complete(&state, generation);
        }
    });
}

/// `false` when a full rescan has taken over and this load must stop.
fn load_source(state: &SharedAppState, kind: DiscoveredKind, generation: u64) -> bool {
    if DISCOVERY_GENERATION.load(Ordering::SeqCst) != generation {
        return false;
    }
    {
        let Ok(mut guard) = state.lock() else {
            return false;
        };
        if !guard.config.inventory_settings.is_enabled(kind) {
            return true;
        }
        if guard.loaded_sources.contains(&kind) || guard.loading_sources.contains(&kind) {
            return true;
        }
        guard.loading_sources.insert(kind);
    }
    let folders = {
        let Ok(guard) = state.lock() else {
            return false;
        };
        guard.config.watched_folders.clone()
    };
    let items = discover_source(kind, &folders);
    if DISCOVERY_GENERATION.load(Ordering::SeqCst) != generation {
        if let Ok(mut guard) = state.lock() {
            guard.loading_sources.remove(&kind);
        }
        return false;
    }
    merge_source(state, kind, items);
    true
}

/// True when every enabled inventory source is present in `loaded_sources`.
pub(super) fn all_enabled_loaded(guard: &super::runtime::RuntimeAppState) -> bool {
    INVENTORY_SOURCES
        .iter()
        .filter(|(_, kind)| guard.config.inventory_settings.is_enabled(*kind))
        .all(|(_, kind)| guard.loaded_sources.contains(kind))
}

/// Flag the inventory settled once every enabled source has been read.
fn settle_if_complete(state: &SharedAppState, generation: u64) {
    if DISCOVERY_GENERATION.load(Ordering::SeqCst) != generation {
        return;
    }
    let Ok(mut guard) = state.lock() else {
        return;
    };
    if all_enabled_loaded(&guard) {
        guard.inventory_settled = true;
    }
}

/// Enables or disables one inventory ecosystem in config and updates the
/// tracked items and SQLite snapshot immediately.
pub fn set_inventory_source_enabled(state: &SharedAppState, kind: DiscoveredKind, enabled: bool) {
    let (restart_full, load_single, persist_snapshot) = {
        let Ok(mut guard) = state.lock() else {
            return;
        };
        if !guard.config.inventory_settings.set_enabled(kind, enabled) {
            return;
        }
        guard.save_config();
        let walk_active = guard.discovery.is_some();
        if enabled {
            guard.loaded_sources.remove(&kind);
            guard.loading_sources.remove(&kind);
            guard.status_banner = format!("Tracking {} in inventory", kind.badge_label());
            if walk_active {
                (true, false, false)
            } else {
                guard.inventory_settled = false;
                (false, true, false)
            }
        } else {
            guard.discovered_items.retain(|item| item.kind != kind);
            guard.loaded_sources.remove(&kind);
            guard.loading_sources.remove(&kind);
            guard.status_banner = format!("Stopped tracking {} in inventory", kind.badge_label());
            if walk_active {
                (true, false, false)
            } else {
                guard.inventory_settled = all_enabled_loaded(&guard);
                (false, false, true)
            }
        }
    };

    if restart_full {
        spawn_discover_environment(state.clone(), false);
    } else if load_single {
        spawn_load_source(state.clone(), kind);
    } else if persist_snapshot {
        super::discovery_merge::persist_inventory_snapshot_async(state);
    }
}

/// Enables or disables every inventory ecosystem at once.
pub fn set_all_inventory_sources(state: &SharedAppState, enabled: bool) {
    {
        let Ok(mut guard) = state.lock() else {
            return;
        };
        for (_, kind) in INVENTORY_SOURCES {
            guard.config.inventory_settings.set_enabled(kind, enabled);
        }
        guard.save_config();
        if !enabled {
            DISCOVERY_GENERATION.fetch_add(1, Ordering::SeqCst);
            guard.discovered_items.clear();
            guard.loaded_sources.clear();
            guard.loading_sources.clear();
            guard.discovery = None;
            guard.inventory_settled = true;
            guard.status_banner = "Cleared tracked inventory sources".to_string();
        } else {
            guard.inventory_settled = false;
            guard.status_banner =
                "Tracking all inventory sources. Finding packages…".to_string();
        }
    }
    if enabled {
        spawn_discover_environment(state.clone(), true);
    } else {
        super::discovery_merge::persist_inventory_snapshot_async(state);
    }
}

/// Map a walk phase onto 1–95. The bar reaches 100 only when the rescan finishes.
pub(crate) fn discovery_percent(phase: u8, phases: u8, visited: u32) -> u8 {
    let phases = u16::from(phases.max(1));
    let phase = u16::from(phase).min(phases - 1);
    let within = 1.0 - 1.0 / (1.0 + f64::from(visited) / 40.0);
    let fraction = (f64::from(phase) + within) / f64::from(phases);
    (fraction * 95.0).clamp(1.0, 95.0) as u8
}

#[cfg(test)]
mod tests {
    use super::discovery_percent;

    #[test]
    fn discovery_percent_advances_through_the_walk_and_stops_short_of_done() {
        let start = discovery_percent(0, 4, 0);
        let later = discovery_percent(0, 4, 80);
        let next_phase = discovery_percent(1, 4, 0);
        let almost = discovery_percent(3, 4, 400);
        assert!(start < later);
        assert!(later < next_phase);
        assert!(next_phase < almost);
        assert!(almost < 100);
        assert!(start >= 1);
    }
}
