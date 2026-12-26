//! Actions for Model settings: toggles, protocol switch, save, apply, and test.

use super::super::AntiBluffMainWindow;
use super::catalog::{ModelSlot, start_model_fetch};
use super::probe::rebuild_and_test_connections;
use crate::state::SharedAppState;
use antibluff_ipc::{JevSettings, LlmSettings};
use gpui_kit::{Context, Window};
use std::path::PathBuf;
use std::sync::Arc;

impl AntiBluffMainWindow {
    /// Flips Jev on or off in the saved config, then rebuilds the engine.
    pub(crate) fn set_jev_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        {
            let Ok(mut guard) = self.state.lock() else {
                return;
            };
            guard.config.jev_settings.enabled = enabled;
            guard.save_config();
        }
        self.apply_engine_settings(cx);
    }

    /// Holds one Jev protocol in the form; Save persists it and rebuilds the
    /// engine. A flip must not leave the URL field naming the other
    /// protocol's default endpoint — the engine re-targets a blank or
    /// default URL itself, and the form stays honest by doing the same.
    pub(super) fn set_jev_protocol(
        &mut self,
        protocol: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        const SARVAM_SYSTEMONE: &str = "https://api.sarvam.ai/v2/systemone";
        const OPENAI_CHAT: &str = "https://api.openai.com/v1";
        self.jev_protocol_val = protocol.to_string();
        let current = self.jev_url_val.trim();
        let retarget = match protocol {
            "openai" if current.is_empty() || current == SARVAM_SYSTEMONE => Some(OPENAI_CHAT),
            "systemone" if current.is_empty() || current == OPENAI_CHAT => Some(SARVAM_SYSTEMONE),
            _ => None,
        };
        if let Some(url) = retarget {
            self.jev_url_val = url.to_string();
            self.jev_url_input
                .update(cx, |input, cx| input.set_value(url.to_string(), window, cx));
        }
        cx.notify();
    }

    /// Applies the one-click Local Workstation preset (SystemOne `tev1` on `:11434`
    /// plus local OpenAI-compatible LLM on `:1337`), saves, and rebuilds the engine.
    pub(super) fn apply_local_workstation_preset(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let jev = JevSettings::local_workstation();
        let llm = LlmSettings::local_workstation();

        self.jev_protocol_val = jev.protocol.clone();
        self.jev_url_val = jev.base_url.clone();
        self.jev_key_val.clear();
        self.jev_model_val = jev.model.clone();
        self.jev_temp_val = "0".to_string();
        self.jev_price_in_val.clear();
        self.jev_price_out_val.clear();

        self.llm_url_val = llm.base_url.clone();
        self.llm_key_val.clear();
        self.llm_model_val = llm.model.clone();
        self.llm_temp_val = "0".to_string();
        self.llm_price_in_val.clear();
        self.llm_price_out_val.clear();

        self.jev_url_input
            .update(cx, |input, cx| input.set_value(jev.base_url, window, cx));
        self.jev_key_input
            .update(cx, |input, cx| input.set_value(String::new(), window, cx));
        self.jev_model_input
            .update(cx, |input, cx| input.set_value(jev.model, window, cx));
        self.jev_temp_input
            .update(cx, |input, cx| input.set_value("0".to_string(), window, cx));
        self.jev_price_in_input
            .update(cx, |input, cx| input.set_value(String::new(), window, cx));
        self.jev_price_out_input
            .update(cx, |input, cx| input.set_value(String::new(), window, cx));

        self.llm_url_input
            .update(cx, |input, cx| input.set_value(llm.base_url, window, cx));
        self.llm_key_input
            .update(cx, |input, cx| input.set_value(String::new(), window, cx));
        self.llm_model_input
            .update(cx, |input, cx| input.set_value(llm.model, window, cx));
        self.llm_temp_input
            .update(cx, |input, cx| input.set_value("0".to_string(), window, cx));
        self.llm_price_in_input
            .update(cx, |input, cx| input.set_value(String::new(), window, cx));
        self.llm_price_out_input
            .update(cx, |input, cx| input.set_value(String::new(), window, cx));

        if let Ok(mut guard) = self.state.lock() {
            guard.config.jev_settings.enabled = true;
            guard.config.llm_settings.enabled = true;
        }
        self.save_model_settings(cx);
    }

    /// Flips the generative auditor on or off in the saved config, then
    /// rebuilds the engine.
    pub(crate) fn set_llm_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        {
            let Ok(mut guard) = self.state.lock() else {
                return;
            };
            guard.config.llm_settings.enabled = enabled;
            guard.save_config();
        }
        self.apply_engine_settings(cx);
    }

    /// Write the form fields into the persisted settings (keeping the enabled flags and
    /// the advanced knobs untouched), warm the model dropdown catalogs, and save config.
    fn persist_model_settings(&mut self) {
        let parse_f64 = |text: &str| {
            text.trim()
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite() && *value >= 0.0)
                .unwrap_or(0.0)
        };
        // Both auditors sample in [0.0, 2.0]; anything else reads as the
        // deterministic 0.0.
        let parse_temperature = |text: &str| {
            text.trim()
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite() && (0.0..=2.0).contains(value))
                .unwrap_or(0.0)
        };
        let Ok(mut guard) = self.state.lock() else {
            return;
        };
        let jev = &mut guard.config.jev_settings;
        jev.protocol = self.jev_protocol_val.trim().to_string();
        jev.base_url = self.jev_url_val.trim().to_string();
        jev.api_key = Some(self.jev_key_val.trim().to_string()).filter(|key| !key.is_empty());
        jev.model = self.jev_model_val.trim().to_string();
        // Only the chat protocol sends it; SystemOne ignores the value.
        jev.temperature = parse_temperature(&self.jev_temp_val);
        jev.price_per_mtok_in = parse_f64(&self.jev_price_in_val);
        jev.price_per_mtok_out = parse_f64(&self.jev_price_out_val);

        let llm = &mut guard.config.llm_settings;
        llm.base_url = self.llm_url_val.trim().to_string();
        llm.api_key = Some(self.llm_key_val.trim().to_string()).filter(|key| !key.is_empty());
        llm.model = self.llm_model_val.trim().to_string();
        llm.temperature = parse_temperature(&self.llm_temp_val);
        llm.price_per_mtok_in = parse_f64(&self.llm_price_in_val);
        llm.price_per_mtok_out = parse_f64(&self.llm_price_out_val);

        // The saved key is what the model dropdowns need: warm both lists
        // so a dropdown is ready before it is ever opened. The listing
        // routes come from the configured base and the Jev protocol:
        // SystemOne providers list at the parent of the `/systemone`
        // route, chat endpoints at their own base.
        let jev_key = Some(self.jev_key_val.clone()).filter(|key| !key.trim().is_empty());
        let jev_protocol = self.jev_protocol_val.trim().to_string();
        let catalog = ModelSlot::Jev.catalog(&mut guard);
        start_model_fetch(
            catalog,
            &self.state,
            ModelSlot::Jev,
            &jev_protocol,
            &self.jev_url_val,
            &jev_key,
            false,
        );
        let llm_key = Some(self.llm_key_val.clone()).filter(|key| !key.trim().is_empty());
        let catalog = ModelSlot::Llm.catalog(&mut guard);
        start_model_fetch(
            catalog,
            &self.state,
            ModelSlot::Llm,
            "",
            &self.llm_url_val,
            &llm_key,
            false,
        );
        guard.save_config();
    }

    /// Write the form fields into the persisted settings (keeping the enabled flags and
    /// the advanced knobs untouched), then rebuild the in-process engine.
    pub(crate) fn save_model_settings(&mut self, cx: &mut Context<Self>) {
        self.persist_model_settings();
        self.apply_engine_settings(cx);
    }

    /// Rebuild the engine from the persisted settings on a background thread. The old
    /// pipeline keeps serving running scans until it is dropped; the banner says what
    /// happened.
    fn apply_engine_settings(&mut self, cx: &mut Context<Self>) {
        let state = self.state.clone();
        std::thread::spawn(move || {
            let _ = rebuild_engine_from_state(&state, None);
            crate::state::persist_runtime_async(&state);
        });
        // Drop the shield cache so the switches/chips re-read the config on the next render.
        self.shield_cache = None;
        cx.notify();
    }

    /// Save the form, rebuild and install the in-process runner, and then probe that
    /// exact runner with one tiny real request per configured auditor.
    pub(crate) fn test_model_connections(&mut self, cx: &mut Context<Self>) {
        self.persist_model_settings();
        self.shield_cache = None;
        cx.notify();
        let state = self.state.clone();
        std::thread::spawn(move || {
            rebuild_and_test_connections(&state);
        });
    }
}

/// Snapshot the current persisted auditor/prompt/skill settings from `state`, rebuild
/// and install the process-wide [`antibluff_local::LocalRunner`], update `status_banner`,
/// and return the newly installed runner so callers can probe it without racing.
pub(super) fn rebuild_engine_from_state(
    state: &SharedAppState,
    cache_dir_override: Option<PathBuf>,
) -> Result<Arc<antibluff_local::LocalRunner>, String> {
    let (jev, llm, prompts, skills) = {
        let guard = state
            .lock()
            .map_err(|_| "failed to lock application state".to_string())?;
        (
            guard.config.jev_settings.clone(),
            guard.config.llm_settings.clone(),
            guard.config.prompt_settings.clone(),
            guard.config.skill_settings.clone(),
        )
    };
    let mut settings =
        antibluff_local::EngineSettings::under_home(jev.clone(), llm.clone(), prompts, skills);
    if let Some(cache_dir) = cache_dir_override {
        settings.cache_dir = cache_dir;
    }
    let result = antibluff_local::install_runner(settings).map_err(|err| format!("{err:#}"));
    let banner = match &result {
        Ok(_) => {
            let jev_state = if jev.is_configured() {
                "Jev on"
            } else {
                "Jev off"
            };
            let llm_state = if llm.is_configured() {
                "generative auditor on"
            } else {
                "generative auditor off"
            };
            format!("Audit models applied: {jev_state}, {llm_state}.")
        }
        Err(err) => format!("Failed to apply audit-model settings: {err}"),
    };
    if let Ok(mut guard) = state.lock() {
        guard.status_banner = banner;
    }
    result
}
