//! Construction and input-subscription wiring for [`super::AntiBluffMainWindow`].

use std::collections::{BTreeMap, HashSet};

use antibluff_ipc::DiscoveredKind;
use gpui_kit::component::input::InputEvent;
use gpui_kit::{Context, UniformListScrollHandle, Window};

use crate::state::SharedAppState;

use super::activity::Period;
use super::footer::FooterPresence;
use super::init_inputs::{build_inputs, price_str};
use super::inventory::{InventorySort, InventoryStatusFilter, default_inventory_source};
use super::shield::SettingsSection;
use super::stamp::live_ui_stamp;
use super::ui::Pane;
use super::{ActiveTab, AntiBluffMainWindow};

impl AntiBluffMainWindow {
    /// Builds the window: seeds every input from the persisted config and the
    /// saved view state, restores the last tab and filters, and starts the
    /// 250 ms live-state poll loop.
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        state: SharedAppState,
        show_splash: bool,
    ) -> Self {
        let (ui, resting_banner, init_audit_time, init_jev, init_llm, init_prompts) = {
            let guard = state.lock().unwrap_or_else(|err| err.into_inner());
            (
                guard.ui.clone(),
                guard.status_banner.clone(),
                crate::audit_schedule::format_audit_time(guard.config.scheduled_audit_minutes),
                guard.config.jev_settings.clone(),
                guard.config.llm_settings.clone(),
                guard.config.prompt_settings.clone(),
            )
        };
        let restore_view = ui.has_view_state;
        let folder_default = if restore_view {
            ui.add_folder_draft.clone()
        } else {
            String::new()
        };

        let inputs = build_inputs(
            window,
            cx,
            &folder_default,
            &init_audit_time,
            &init_jev,
            &init_llm,
            &init_prompts,
        );

        let mut subs = Vec::new();

        // The prompt textareas repaint the window on edit, so the per-field
        // "Customized" chips follow the text as it moves off the default. The
        // drafts themselves are not persisted: Save & apply is the commit.
        for input in inputs.prompt_inputs.values() {
            subs.push(cx.subscribe_in(input, window, |_, _, ev, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }));
        }

        macro_rules! track {
            ($input:expr, $field:ident) => {
                subs.push(cx.subscribe_in(&$input, window, |this, s, ev, _, cx| {
                    if matches!(ev, InputEvent::Change) {
                        this.$field = s.read(cx).value().to_string();
                        this.persist_view();
                        cx.notify();
                    }
                }));
            };
        }
        track!(inputs.add_folder_input, add_folder_val);
        track!(inputs.jev_url_input, jev_url_val);
        track!(inputs.jev_key_input, jev_key_val);
        track!(inputs.jev_model_input, jev_model_val);
        track!(inputs.jev_temp_input, jev_temp_val);
        track!(inputs.jev_price_in_input, jev_price_in_val);
        track!(inputs.jev_price_out_input, jev_price_out_val);
        track!(inputs.llm_url_input, llm_url_val);
        track!(inputs.llm_key_input, llm_key_val);
        track!(inputs.llm_model_input, llm_model_val);
        track!(inputs.llm_temp_input, llm_temp_val);
        track!(inputs.llm_price_in_input, llm_price_in_val);
        track!(inputs.llm_price_out_input, llm_price_out_val);
        subs.push(cx.subscribe_in(
            &inputs.audit_time_input,
            window,
            |this, input, ev, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.audit_time_val = input.read(cx).value().to_string();
                    this.commit_audit_time(cx);
                }
            },
        ));
        subs.push(cx.subscribe_in(
            &inputs.location_query_input,
            window,
            |this, input, ev, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.location_query = input.read(cx).value().to_string();
                    cx.notify();
                }
            },
        ));

        let initial_tab = if restore_view {
            ActiveTab::from_key(&ui.active_tab)
        } else {
            ActiveTab::Home
        };

        Self::spawn_poll_loop(cx);

        let live_stamp = state
            .lock()
            .map(|guard| live_ui_stamp(&guard))
            .unwrap_or_default();

        Self {
            state,
            live_stamp,
            stamp_seq: 1,
            inventory_scroll_handle: UniformListScrollHandle::new(),
            inventory_cache: None,
            home_cache: None,
            shield_cache: None,
            footer: FooterPresence::resting(resting_banner),
            active_tab: initial_tab,
            discovery_filter: if restore_view {
                ui.discovery_filter
                    .as_deref()
                    .and_then(DiscoveredKind::from_key)
                    .unwrap_or_else(default_inventory_source)
            } else {
                default_inventory_source()
            },
            inventory_status: if restore_view {
                InventoryStatusFilter::from_key(&ui.inventory_status)
            } else {
                InventoryStatusFilter::All
            },
            inventory_sort: if restore_view {
                InventorySort::from_key(&ui.inventory_sort)
            } else {
                InventorySort::NameAsc
            },
            inventory_location: if restore_view && !ui.inventory_location.is_empty() {
                Some(ui.inventory_location.clone())
            } else {
                None
            },
            inventory_page: if restore_view { ui.inventory_page } else { 0 },
            attention_page: if restore_view {
                ui.home_reports_page
            } else {
                0
            },
            folder_page: if restore_view { ui.folder_page } else { 0 },
            settings_section: SettingsSection::Usage,
            chart_period: Period::Month,
            hovered_bucket: None,
            inventory_hovered: None,
            expanded_inventory: if restore_view {
                ui.expanded_inventory.clone()
            } else {
                None
            },
            add_folder_input: inputs.add_folder_input,
            audit_time_input: inputs.audit_time_input,
            location_query_input: inputs.location_query_input,
            jev_url_input: inputs.jev_url_input,
            jev_key_input: inputs.jev_key_input,
            jev_model_input: inputs.jev_model_input,
            jev_temp_input: inputs.jev_temp_input,
            jev_price_in_input: inputs.jev_price_in_input,
            jev_price_out_input: inputs.jev_price_out_input,
            llm_url_input: inputs.llm_url_input,
            llm_key_input: inputs.llm_key_input,
            llm_model_input: inputs.llm_model_input,
            llm_temp_input: inputs.llm_temp_input,
            llm_price_in_input: inputs.llm_price_in_input,
            llm_price_out_input: inputs.llm_price_out_input,
            prompt_fields: inputs.prompt_fields,
            prompt_inputs: inputs.prompt_inputs,
            prompt_questions: inputs.prompt_questions,
            prompt_title_inputs: BTreeMap::new(),
            prompt_open: HashSet::new(),
            add_folder_val: folder_default,
            audit_time_val: init_audit_time,
            jev_url_val: init_jev.base_url.clone(),
            jev_key_val: init_jev.api_key.clone().unwrap_or_default(),
            jev_model_val: init_jev.model.clone(),
            jev_protocol_val: init_jev.protocol_name().to_string(),
            jev_temp_val: format!("{}", init_jev.temperature),
            jev_price_in_val: price_str(init_jev.price_per_mtok_in),
            jev_price_out_val: price_str(init_jev.price_per_mtok_out),
            llm_url_val: init_llm.base_url.clone(),
            llm_key_val: init_llm.api_key.clone().unwrap_or_default(),
            llm_model_val: init_llm.model.clone(),
            llm_temp_val: format!("{}", init_llm.temperature),
            llm_price_in_val: price_str(init_llm.price_per_mtok_in),
            llm_price_out_val: price_str(init_llm.price_per_mtok_out),
            location_query: String::new(),
            sidebar_w: ui.sidebar_w.unwrap_or(Pane::Sidebar.default_width()),
            inventory_rail_w: ui
                .inventory_rail_w
                .unwrap_or(Pane::InventoryRail.default_width()),
            settings_rail_w: ui
                .settings_rail_w
                .unwrap_or(Pane::SettingsRail.default_width()),
            panes_dirty: false,
            viewport_w: f32::from(window.viewport_size().width),
            splash_until: None,
            show_splash,
            _subscriptions: subs,
        }
    }
}
