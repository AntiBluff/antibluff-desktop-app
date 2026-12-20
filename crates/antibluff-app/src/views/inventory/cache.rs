//! Building the cached page snapshot the inventory renders from.

use chrono::Utc;
use gpui_kit::SharedString;

use crate::views::ui::{
    InventorySummary, LIST_PAGE_SIZE, fmt_count, fmt_local_timestamp, fmt_relative_time,
    item_findings, live, page_window, verdict_meta,
};

use super::coverage_subtitle;
use super::filters::{
    item_place_refs, location_rows, place_summary, sort_inventory_items, source_totals,
    status_option_counts,
};
use super::model::{InventoryCacheKey, InventoryPageCache, InventoryRowVm, SOURCES};

impl super::super::AntiBluffMainWindow {
    /// Rebuilds [`InventoryPageCache`] under the state lock unless the cached key
    /// still covers the current stamp, filters, sort, and page. A change to any
    /// list-shaping field first clears the row hover.
    pub(super) fn ensure_inventory_cache(&mut self) {
        let now = Utc::now();
        let minute_bucket = now.timestamp().div_euclid(60);
        let probe_key = InventoryCacheKey {
            stamp_seq: self.stamp_seq,
            minute_bucket,
            filter: self.discovery_filter,
            status: self.inventory_status,
            location: self.inventory_location.clone(),
            sort: self.inventory_sort,
            page: self.inventory_page,
        };
        let list_changed = self.inventory_cache.as_ref().is_some_and(|cache| {
            cache.key.filter != probe_key.filter
                || cache.key.status != probe_key.status
                || cache.key.location != probe_key.location
                || cache.key.sort != probe_key.sort
                || cache.key.page != probe_key.page
        });
        if list_changed {
            self.inventory_hovered = None;
        }
        if self
            .inventory_cache
            .as_ref()
            .is_some_and(|cache| cache.key == probe_key)
        {
            return;
        }

        let cache = {
            let g = self.state.lock().unwrap_or_else(|err| err.into_inner());
            let summary = InventorySummary::of(&g.discovered_items);
            let total = summary.total;
            let scanning = g.active_scan.is_some() || g.scan_busy;
            let locations = location_rows(
                &g.discovered_items,
                Some(self.discovery_filter),
                self.inventory_status,
                self.inventory_location.as_deref(),
            );
            let source_counts = source_totals(&g.discovered_items);
            let mut source_enabled = [true; SOURCES.len()];
            let mut source_loaded = [false; SOURCES.len()];
            let mut source_loading = [false; SOURCES.len()];
            for (index, (_, kind)) in SOURCES.iter().enumerate() {
                source_enabled[index] = g.config.inventory_settings.is_enabled(*kind);
                source_loaded[index] = g.loaded_sources.contains(kind);
                source_loading[index] = g.loading_sources.contains(kind);
            }
            if !g.config.inventory_settings.is_enabled(self.discovery_filter)
                && let Some((_, first_enabled)) = SOURCES
                    .iter()
                    .find(|(_, kind)| g.config.inventory_settings.is_enabled(*kind))
            {
                self.discovery_filter = *first_enabled;
                self.inventory_location = None;
                self.inventory_page = 0;
            }
            let selected_source_loading = g.loading_sources.contains(&self.discovery_filter);
            // One pass over the live queues: which rows are queued, which are
            // the one being scanned. Held inside the lock with the rest of the
            // snapshot so the marks cannot tear against the row list.
            let scan_phases = crate::scan_runtime::ScanPhaseIndex::collect(&g);
            let status_counts = status_option_counts(
                &g.discovered_items,
                Some(self.discovery_filter),
                self.inventory_location.as_deref(),
            );
            let location_all_count = g
                .discovered_items
                .iter()
                .filter(|item| {
                    item.kind == self.discovery_filter && self.inventory_status.matches(item)
                })
                .count();
            let mut filtered: Vec<&antibluff_ipc::DiscoveredItem> = g
                .discovered_items
                .iter()
                .filter(|item| self.inventory_matches(item))
                .collect();
            sort_inventory_items(&mut filtered, self.inventory_sort);
            let filtered_count = filtered.len();
            let window = page_window(filtered_count, self.inventory_page, LIST_PAGE_SIZE);
            let mut rows = Vec::with_capacity(window.end.saturating_sub(window.start));
            for (idx, item) in filtered[window.start..window.end].iter().enumerate() {
                let (verdict_color, verdict_label) = match item.effective_verdict().as_deref() {
                    Some(verdict) => verdict_meta(verdict),
                    None => (live().faint, "Not scanned"),
                };
                let place_refs = item_place_refs(item);
                let (subline, location_tip) =
                    place_summary(item, &place_refs, self.inventory_location.as_deref());
                let (last_scanned, last_scanned_tip, last_scanned_muted) =
                    match item.last_scanned_at {
                        Some(at) => (
                            SharedString::from(fmt_relative_time(at, now)),
                            SharedString::from(fmt_local_timestamp(at)),
                            false,
                        ),
                        None if item
                            .effective_verdict()
                            .as_deref()
                            .is_some_and(|v| v != antibluff_ipc::SCAN_FAILED_VERDICT) =>
                        {
                            (SharedString::from("—"), SharedString::default(), true)
                        }
                        None => (SharedString::from("Never"), SharedString::default(), true),
                    };
                rows.push(InventoryRowVm {
                    index: window.start + idx,
                    kind: item.kind,
                    scan_phase: scan_phases.phase_for(item),
                    name: SharedString::from(item.name.clone()),
                    version: SharedString::from(item.version.clone()),
                    subline: SharedString::from(subline),
                    scan_spec: SharedString::from(item.scan_spec.clone()),
                    // The target the row's Scan button submits: the on-disk copy.
                    scan_target: SharedString::from(crate::scan_runtime::on_device_target(item)),
                    verdict_color,
                    verdict_label,
                    has_findings: item_findings(item).next().is_some(),
                    known_cve: item_findings(item).any(|finding| finding.is_known_cve()),
                    location_tip: SharedString::from(location_tip),
                    last_scanned,
                    last_scanned_tip,
                    last_scanned_muted,
                });
            }
            let scan_label = if filtered_count == total {
                "Scan all".to_string()
            } else {
                format!("Scan {}", fmt_count(filtered_count))
            };
            InventoryPageCache {
                key: InventoryCacheKey {
                    stamp_seq: self.stamp_seq,
                    minute_bucket,
                    filter: self.discovery_filter,
                    status: self.inventory_status,
                    location: self.inventory_location.clone(),
                    sort: self.inventory_sort,
                    page: window.page,
                },
                // Until the first full disk walk finishes the totals cover only the quick
                // startup pass, so the subtitle says what is happening instead.
                subtitle: SharedString::from(if g.inventory_settled {
                    coverage_subtitle(total, summary.scanned, summary.failed)
                } else {
                    "Finding your libraries…".to_string()
                }),
                scan_label: SharedString::from(scan_label),
                scanning,
                filtered_count,
                window,
                rows,
                locations,
                source_counts,
                source_enabled,
                source_loaded,
                source_loading,
                selected_source_loading,
                status_counts,
                location_all_count,
            }
        };
        self.inventory_page = cache.window.page;
        self.inventory_cache = Some(cache);
    }
}
