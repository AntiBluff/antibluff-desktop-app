//! Live-state polling, stamp synchronization, navigation, and view persistence.

use std::time::{Duration, Instant};

use gpui_kit::Context;

use crate::state::{persist_runtime_async, toggle_cli_shims};

use super::stamp::live_ui_stamp;
use super::{ActiveTab, AntiBluffMainWindow};

impl AntiBluffMainWindow {
    /// Polls live scan/discovery/background state every 250 ms and repaints
    /// only when the painted state actually changed — an unconditional notify
    /// rebuilds the whole window (including every inventory row) and makes
    /// scrolling hitch.
    pub(super) fn spawn_poll_loop(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let res = this.update(cx, |this, cx| {
                    let polled = this.state.lock().ok().map(|guard| {
                        (
                            live_ui_stamp(&guard),
                            guard.active_scan.is_some() || guard.discovery.is_some(),
                            guard.status_banner.clone(),
                        )
                    });
                    let mut notify = false;
                    if let Some((stamp, _, _)) = &polled
                        && stamp != &this.live_stamp
                    {
                        this.live_stamp = stamp.clone();
                        this.stamp_seq = this.stamp_seq.wrapping_add(1);
                        notify = true;
                        persist_runtime_async(&this.state);
                    }
                    let was_open = this.footer.open;
                    let (activity, banner) = polled
                        .map(|(_, activity, banner)| (activity, banner))
                        .unwrap_or((false, String::new()));
                    this.footer.sync(activity, &banner, Instant::now());
                    if this.footer.open != was_open {
                        notify = true;
                    }
                    // Refresh human-readable "Last scanned" labels once a minute
                    // while the Inventory table is on screen.
                    if this.active_tab == ActiveTab::Inventory {
                        let minute = chrono::Utc::now().timestamp().div_euclid(60);
                        if this
                            .inventory_cache
                            .as_ref()
                            .is_some_and(|cache| cache.key.minute_bucket != minute)
                        {
                            notify = true;
                        }
                    }
                    // A drag moves a pane on every pointer event; write once it ends.
                    if this.panes_dirty && !cx.has_active_drag() {
                        this.panes_dirty = false;
                        this.persist_view();
                    }
                    if notify {
                        cx.notify();
                    }
                });
                if res.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Refreshes the live stamp when a cheap field check says the shared state
    /// moved, so cached page views rebuild on the current render pass.
    pub(super) fn sync_live_stamp(&mut self) {
        if let Ok(guard) = self.state.lock()
            && (guard.active_scan.is_some()
                || guard.discovery.is_some()
                || guard.discovered_items.len() != self.live_stamp.discovered_len
                || guard.recent_scans.len() != self.live_stamp.recent_len
                || guard.interception_log.len() != self.live_stamp.log_len
                || guard.config.cli_shims_enabled != self.live_stamp.cli_shims
                || guard.config.browser_ext_guard_enabled != self.live_stamp.ext_guard
                || guard.config.watched_folders.len() != self.live_stamp.watched_folders_len
                || super::stamp::inventory_sources_bits(&guard.config.inventory_settings)
                    != self.live_stamp.inventory_sources_bits
                || guard.scan_busy != self.live_stamp.busy
                || guard.status_banner != self.live_stamp.banner)
        {
            let stamp = live_ui_stamp(&guard);
            if stamp != self.live_stamp {
                self.live_stamp = stamp;
                self.stamp_seq = self.stamp_seq.wrapping_add(1);
            }
        }
    }

    /// Switches to `tab` and saves the view state.
    pub(crate) fn go_to(&mut self, tab: ActiveTab, cx: &mut Context<Self>) {
        self.active_tab = tab;
        self.persist_view();
        cx.notify();
    }

    /// Writes the current tab, filters, pages, and pane widths into the
    /// persisted view state.
    pub(crate) fn persist_view(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.ui.has_view_state = true;
            guard.ui.active_tab = self.active_tab.as_key().to_string();
            guard.ui.discovery_filter = Some(self.discovery_filter.as_key().to_string());
            guard.ui.inventory_status = self.inventory_status.as_key().to_string();
            guard.ui.inventory_sort = self.inventory_sort.as_key().to_string();
            guard.ui.inventory_location = self.inventory_location.clone().unwrap_or_default();
            guard.ui.inventory_page = self.inventory_page;
            guard.ui.home_reports_page = self.attention_page;
            guard.ui.folder_page = self.folder_page;
            guard.ui.chart_period = self.chart_period.as_key().to_string();
            guard.ui.expanded_inventory = self.expanded_inventory.clone();
            guard.ui.add_folder_draft = self.add_folder_val.clone();
            guard.ui.sidebar_w = Some(self.sidebar_w);
            guard.ui.inventory_rail_w = Some(self.inventory_rail_w);
            guard.ui.settings_rail_w = Some(self.settings_rail_w);
            guard.ui.theme_mode = super::colors::theme_mode().as_key().to_string();
            guard.ui.font_family = super::ui::ui_font_choice().as_key().to_string();
            guard.ui.font_size = super::ui::base_font_size();
        }
        persist_runtime_async(&self.state);
    }

    /// Flips the CLI-shim guard: installs or removes the shims, saves the
    /// config, and reports the outcome through the status banner.
    pub(crate) fn toggle_cli_shims_state(&mut self) {
        toggle_cli_shims(&self.state);
    }
}
