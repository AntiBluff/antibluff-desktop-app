//! Cached snapshot of the Settings page's shield state, rebuilt only when
//! the live stamp or open folder page moves.

use crate::discovery::INVENTORY_SOURCES;
use crate::views::inventory::source_totals;
use crate::views::{AntiBluffMainWindow, ui::*};
use gpui_kit::SharedString;

/// What the settings page was last built from: the live stamp's sequence and
/// the open folder page.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct ShieldCacheKey {
    pub stamp_seq: u64,
    pub folder_page: usize,
}

/// One render's worth of the page's settings state, read under a single lock.
#[derive(Clone)]
pub(crate) struct ShieldViewCache {
    pub key: ShieldCacheKey,
    pub cli_shims: bool,
    pub ext_guard: bool,
    pub scanning: bool,
    pub audit_enabled: bool,
    /// An audit model is configured, so scans do not run offline-only.
    pub models_on: bool,
    pub audit_error: SharedString,
    /// The release the update card advertises: version, notes, and its page
    /// url. `None` while the running build is the latest known.
    pub available_update: Option<(SharedString, SharedString, String)>,
    /// The automatic-updates toggle: polls and installs on its own.
    pub auto_update: bool,
    /// An update check or download is running, so the card's buttons hold.
    pub update_in_flight: bool,
    /// The last update-check or download failure, shown under the card.
    pub update_error: SharedString,
    pub folders_total: usize,
    pub folders_window: PageWindow,
    pub watched_folders: Vec<SharedString>,
    /// Per-source tracking toggle, item count, and discovery load status.
    pub source_enabled: [bool; INVENTORY_SOURCES.len()],
    pub source_counts: [usize; INVENTORY_SOURCES.len()],
    pub source_loaded: [bool; INVENTORY_SOURCES.len()],
    pub source_loading: [bool; INVENTORY_SOURCES.len()],
}

impl AntiBluffMainWindow {
    /// Rebuilds the shield cache when the live stamp or the folder page has
    /// moved; otherwise the last build stands.
    pub(super) fn ensure_shield_cache(&mut self) {
        let probe_key = ShieldCacheKey {
            stamp_seq: self.stamp_seq,
            folder_page: self.folder_page,
        };
        if self
            .shield_cache
            .as_ref()
            .is_some_and(|cache| cache.key == probe_key)
        {
            return;
        }

        let cache = {
            let g = self.state.lock().unwrap_or_else(|err| err.into_inner());
            let folders_total = g.config.watched_folders.len();
            let folders_window = page_window(folders_total, self.folder_page, LIST_PAGE_SIZE);
            let watched_folders: Vec<SharedString> = g.config.watched_folders
                [folders_window.start..folders_window.end]
                .iter()
                .map(|f| SharedString::from(f.clone()))
                .collect();
            let source_counts = source_totals(&g.discovered_items);
            let mut source_enabled = [true; INVENTORY_SOURCES.len()];
            let mut source_loaded = [false; INVENTORY_SOURCES.len()];
            let mut source_loading = [false; INVENTORY_SOURCES.len()];
            for (index, (_, kind)) in INVENTORY_SOURCES.iter().enumerate() {
                source_enabled[index] = g.config.inventory_settings.is_enabled(*kind);
                source_loaded[index] = g.loaded_sources.contains(kind);
                source_loading[index] = g.loading_sources.contains(kind);
            }

            ShieldViewCache {
                key: ShieldCacheKey {
                    stamp_seq: self.stamp_seq,
                    folder_page: folders_window.page,
                },
                cli_shims: g.config.cli_shims_enabled,
                ext_guard: g.config.browser_ext_guard_enabled,
                scanning: g.active_scan.is_some() || g.scan_busy,
                audit_enabled: g.config.scheduled_audit_enabled,
                models_on: g.config.jev_settings.is_configured()
                    || g.config.llm_settings.is_configured(),
                audit_error: g.audit_schedule_error.clone().into(),
                available_update: g.config.available_update.as_ref().map(|update| {
                    (
                        SharedString::from(update.version.clone()),
                        SharedString::from(update.notes.clone()),
                        update.url.clone(),
                    )
                }),
                auto_update: g.config.auto_update_enabled,
                update_in_flight: g.update_in_flight,
                update_error: g.update_error.clone().into(),
                folders_total,
                folders_window,
                watched_folders,
                source_enabled,
                source_counts,
                source_loaded,
                source_loading,
            }
        };

        self.folder_page = cache.folders_window.page;
        self.shield_cache = Some(cache);
    }
}
