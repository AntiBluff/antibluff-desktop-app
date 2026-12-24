//! The shared runtime state: what every page and background thread reads and
//! writes through [`SharedAppState`].

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use antibluff_ipc::{
    AppPersistedConfig, DiscoveredItem, DiscoveredKind, InterceptionLogEntry, PersistedItemRecord,
    PersistedRuntime, PersistedScanSession, PersistedUi, ScanJobResponseDto, banner_shield_active,
};

use crate::discovery::INVENTORY_SOURCES;

use super::branding::brand_status;
use super::types::{
    ActiveScanProgress, DiscoveryProgress, LocalServersSnapshot, ModelCatalog, SkillsSnapshot,
};

/// Everything the app keeps in memory between renders, behind one mutex.
pub struct RuntimeAppState {
    /// Persisted app settings, loaded from `~/.antibluff/config.json`.
    pub config: AppPersistedConfig,
    /// The inventory rows the app is showing right now.
    pub discovered_items: Vec<DiscoveredItem>,
    /// False until every inventory source has been loaded, or a full rescan finishes.
    /// Totals before that describe only the sources loaded so far.
    pub inventory_settled: bool,
    /// Sources whose packages are already in [`Self::discovered_items`].
    pub loaded_sources: HashSet<DiscoveredKind>,
    /// Sources currently being read from disk.
    pub loading_sources: HashSet<DiscoveredKind>,
    /// Finished job responses, newest first, capped at 50 by the scan runtime.
    pub recent_scans: Vec<ScanJobResponseDto>,
    /// Progress for the session now running, if any.
    pub active_scan: Option<ActiveScanProgress>,
    /// Set while a disk rescan is walking folders.
    pub discovery: Option<DiscoveryProgress>,
    /// True while a scan session is running, or while startup is still reattaching to one.
    pub scan_busy: bool,
    /// Sessions being run or resumed, persisted so a restart can continue them.
    pub scan_sessions: Vec<PersistedScanSession>,
    /// The last verdict, risk score, content hash, findings, and installed locations per package, keyed by scan spec.
    pub item_records: HashMap<String, PersistedItemRecord>,
    /// Installs caught by the interception shim, newest first.
    pub interception_log: Vec<InterceptionLogEntry>,
    /// Window chrome and view state that should reopen where the user left it.
    pub ui: PersistedUi,
    /// The one-line status shown in the footer.
    pub status_banner: String,
    /// Shown on the Settings card when the OS audit job could not be registered.
    pub audit_schedule_error: String,
    /// True while an update check or a self-update is running, so the card's
    /// buttons hold instead of stacking a second one.
    pub update_in_flight: bool,
    /// The last update-check or download failure, shown on the update card.
    pub update_error: String,
    /// Result line of the last auditor connection test, shown on the Settings page.
    pub model_test_result: Option<String>,
    /// The models the Jev chat endpoint listed, for the Settings model dropdown.
    pub jev_models: ModelCatalog,
    /// The models the generative-auditor endpoint listed, for the Settings
    /// model dropdown.
    pub llm_models: ModelCatalog,
    /// Auto-discovered local model servers (`:11434` and `:1337`) and their
    /// live readiness status for the Settings page.
    pub local_servers: LocalServersSnapshot,
    /// Live totals from the usage ledger, refreshed when the Settings page renders.
    pub usage_totals: crate::usage_db::UsageTotals,
    /// The most recent audit that actually spent resources, for the usage card.
    pub last_spending_scan: Option<crate::usage_db::UsageRow>,
    /// Per-day activity and the verdict mix, for the usage charts.
    pub usage_history: crate::usage_db::UsageHistory,
    /// The tracked price snapshot the cached feed loaded at startup and the
    /// background refresh keeps current; cost is priced through it at read time.
    pub live_prices: Option<antibluff_ipc::LivePrices>,
    /// The detection-skills folder as the Settings card shows it: every
    /// loadable skill (disabled ones marked), the loader's warnings, and the
    /// digest the engine's caches key on. `None` until the first background
    /// refresh lands; the card explains the folder while it is missing.
    pub skills_snapshot: Option<SkillsSnapshot>,
    /// Set by the IPC server when a shim event should focus the window.
    pub bring_to_front_requested: bool,
}

/// The app-wide state handle, shared by the window, the background threads, and the IPC handlers.
pub type SharedAppState = Arc<Mutex<RuntimeAppState>>;

struct RuntimeInit {
    inventory_settled: bool,
    loaded_sources: HashSet<DiscoveredKind>,
    active_scan: Option<ActiveScanProgress>,
    scan_busy: bool,
    status_banner: String,
}

impl RuntimeAppState {
    fn from_persisted(
        config: AppPersistedConfig,
        discovered_items: Vec<DiscoveredItem>,
        persisted: PersistedRuntime,
        init: RuntimeInit,
    ) -> Self {
        Self {
            config,
            discovered_items,
            inventory_settled: init.inventory_settled,
            loaded_sources: init.loaded_sources,
            loading_sources: HashSet::new(),
            recent_scans: persisted.recent_scans,
            active_scan: init.active_scan,
            discovery: None,
            scan_busy: init.scan_busy,
            scan_sessions: persisted.scan_sessions,
            item_records: persisted.item_records,
            interception_log: persisted.interception_log,
            ui: persisted.ui,
            status_banner: init.status_banner,
            audit_schedule_error: String::new(),
            update_in_flight: false,
            update_error: String::new(),
            model_test_result: None,
            jev_models: ModelCatalog::default(),
            llm_models: ModelCatalog::default(),
            local_servers: LocalServersSnapshot::default(),
            usage_totals: crate::usage_db::totals(),
            last_spending_scan: crate::usage_db::last_spending_row(),
            usage_history: crate::usage_db::history(),
            live_prices: crate::price_feed::load_cached(),
            skills_snapshot: None,
            bring_to_front_requested: false,
        }
    }

    /// Build the state the window opens with: paint the saved snapshot immediately,
    /// then rescan the disk and resume saved scan sessions in the background.
    pub fn new() -> SharedAppState {
        let config = AppPersistedConfig::load();
        let persisted = PersistedRuntime::load();
        // Paint the last snapshot immediately. Verdicts saved in state.json win
        // when they are newer than the row stored in SQLite.
        let mut discovered_items = crate::inventory_db::load();
        discovered_items.retain(|item| config.inventory_settings.is_enabled(item.kind));
        let none_enabled = config.inventory_settings.enabled_count() == 0;
        let have_inventory = !discovered_items.is_empty() || none_enabled;
        crate::scan_runtime::decorate_discovered(&mut discovered_items, &persisted.item_records);
        let mut loaded_sources = HashSet::new();
        if !discovered_items.is_empty() {
            loaded_sources.extend(
                INVENTORY_SOURCES
                    .iter()
                    .map(|(_, kind)| *kind)
                    .filter(|kind| config.inventory_settings.is_enabled(*kind)),
            );
        }
        let active_scan = persisted
            .scan_sessions
            .first()
            .map(crate::scan_runtime::active_from_session);
        let status_banner = if let Some(active) = &active_scan {
            active.message.clone()
        } else if !persisted.status_banner.is_empty() {
            brand_status(persisted.status_banner.clone())
        } else {
            banner_shield_active()
        };

        let state = Arc::new(Mutex::new(Self::from_persisted(
            config,
            discovered_items,
            persisted,
            RuntimeInit {
                inventory_settled: have_inventory,
                loaded_sources,
                active_scan,
                // Hold new scans until startup has re-attached to the persisted sessions.
                scan_busy: true,
                status_banner,
            },
        )));

        // One disk walk after the window is up. It refreshes the snapshot the
        // user is already looking at, and replaces the database when it finishes.
        super::discovery_flow::spawn_discover_environment(state.clone(), false);

        let state_resume = state.clone();
        std::thread::spawn(move || crate::scan_runtime::resume_all(state_resume));

        state
    }

    /// A scan state for `--scheduled-audit`. No discovery thread and no window.
    ///
    /// Disk state is loaded first so this process does not replace the open app's
    /// sessions, verdicts, or view with an empty file.
    pub fn scheduled_audit_state(
        config: AppPersistedConfig,
        mut discovered_items: Vec<DiscoveredItem>,
    ) -> SharedAppState {
        let persisted = PersistedRuntime::load();
        crate::scan_runtime::decorate_discovered(&mut discovered_items, &persisted.item_records);
        Arc::new(Mutex::new(Self::from_persisted(
            config,
            discovered_items,
            persisted,
            RuntimeInit {
                inventory_settled: true,
                loaded_sources: HashSet::new(),
                active_scan: None,
                scan_busy: false,
                status_banner: String::new(),
            },
        )))
    }

    /// Save the config to `~/.antibluff/config.json`; a failure lands in the status
    /// banner so a settings change that did not persist is visible, not silent.
    pub fn save_config(&mut self) {
        if let Err(err) = self.config.save() {
            tracing::warn!("could not save config.json: {err:#}");
            self.status_banner = format!("Failed to save settings: {err:#}");
        }
    }

    /// Low 16 bits: sources being read. High 16 bits: sources already read.
    pub fn source_bits(&self) -> u32 {
        let mut bits = 0u32;
        for (index, (_, kind)) in INVENTORY_SOURCES.iter().enumerate() {
            if self.loading_sources.contains(kind) {
                bits |= 1 << index;
            }
            if self.loaded_sources.contains(kind) {
                bits |= 1 << (index + 16);
            }
        }
        bits
    }

    /// The subset of the runtime state saved to `~/.antibluff/state.json`.
    pub(super) fn to_persisted(&self) -> PersistedRuntime {
        PersistedRuntime {
            scan_sessions: self.scan_sessions.clone(),
            interception_log: self.interception_log.clone(),
            item_records: self.item_records.clone(),
            recent_scans: self.recent_scans.clone(),
            status_banner: self.status_banner.clone(),
            ui: self.ui.clone(),
        }
    }
}
