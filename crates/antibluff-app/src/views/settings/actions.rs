//! Actions for Model settings: toggles, protocol switch, save, apply, and test.

use super::super::AntiBluffMainWindow;
use super::catalog::{ModelSlot, fetch_key, start_model_fetch};
use super::local_discovery::start_local_discovery;
use super::probe::test_connections;
use gpui_kit::{Context, Window};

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
    /// the advanced knobs untouched), then rebuild the in-process engine.
    pub(crate) fn save_model_settings(&mut self, cx: &mut Context<Self>) {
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
        {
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
            // routes come from the configured base and the Jev protocol — the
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
        self.apply_engine_settings(cx);
    }

    /// Rebuild the engine from the persisted settings on a background thread. The old
    /// pipeline keeps serving running scans until it is dropped; the banner says what
    /// happened.
    fn apply_engine_settings(&mut self, cx: &mut Context<Self>) {
        let state = self.state.clone();
        std::thread::spawn(move || {
            let (jev, llm, prompts, skills) = {
                let Ok(guard) = state.lock() else {
                    return;
                };
                (
                    guard.config.jev_settings.clone(),
                    guard.config.llm_settings.clone(),
                    guard.config.prompt_settings.clone(),
                    guard.config.skill_settings.clone(),
                )
            };
            let banner =
                match antibluff_local::install_runner(antibluff_local::EngineSettings::under_home(
                    jev.clone(),
                    llm.clone(),
                    prompts,
                    skills,
                )) {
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
                    Err(err) => format!("Failed to apply audit-model settings: {err:#}"),
                };
            if let Ok(mut guard) = state.lock() {
                guard.status_banner = banner;
            }
            crate::state::persist_runtime_async(&state);
        });
        // Drop the shield cache so the switches/chips re-read the config on the next render.
        self.shield_cache = None;
        cx.notify();
    }

    /// Save the form, then probe both auditors with one tiny real request each and report
    /// the answer (and the tokens the probe itself spent — it lands in the ledger).
    pub(crate) fn test_model_connections(&mut self, cx: &mut Context<Self>) {
        self.save_model_settings(cx);
        let state = self.state.clone();
        std::thread::spawn(move || {
            test_connections(&state);
        });
    }

    /// Probe running local model servers (`:11434` and `:1337`) on a background thread.
    ///
    /// Passes any API keys currently entered in the form so authenticated local servers
    /// (such as a Bearer-protected `:1337` GGUF server) can list their models immediately.
    pub(super) fn probe_local_model_servers(&mut self, force: bool, cx: &mut Context<Self>) {
        let jev_key = Some(self.jev_key_val.trim().to_string()).filter(|k| !k.is_empty());
        let llm_key = Some(self.llm_key_val.trim().to_string()).filter(|k| !k.is_empty());
        start_local_discovery(&self.state, jev_key, llm_key, force);
        if force {
            cx.notify();
        }
    }

    /// Apply a discovered local server (`:11434` for Jev or `:1337` for Generative LLM)
    /// into the form, populate its model dropdown, enable the auditor, and save.
    pub(super) fn apply_detected_local_server(
        &mut self,
        slot: ModelSlot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let probe = {
            let Ok(guard) = self.state.lock() else {
                return;
            };
            match slot {
                ModelSlot::Jev => guard.local_servers.jev_server.clone(),
                ModelSlot::Llm => guard.local_servers.llm_server.clone(),
            }
        };
        let Some(probe) = probe else {
            return;
        };

        match slot {
            ModelSlot::Jev => {
                if !probe.protocol.is_empty() {
                    self.jev_protocol_val = probe.protocol.clone();
                }
                self.jev_url_val = probe.base_url.clone();
                self.jev_url_input.update(cx, |input, cx| {
                    input.set_value(probe.base_url.clone(), window, cx)
                });
                if let Some(model) = &probe.recommended_model {
                    self.jev_model_val = model.clone();
                    self.jev_model_input
                        .update(cx, |input, cx| input.set_value(model.clone(), window, cx));
                }
                self.jev_temp_val = "0.0".to_string();
                self.jev_temp_input.update(cx, |input, cx| {
                    input.set_value("0.0".to_string(), window, cx)
                });
                self.jev_price_in_val.clear();
                self.jev_price_in_input
                    .update(cx, |input, cx| input.set_value(String::new(), window, cx));
                self.jev_price_out_val.clear();
                self.jev_price_out_input
                    .update(cx, |input, cx| input.set_value(String::new(), window, cx));
                if let Ok(mut guard) = self.state.lock() {
                    guard.config.jev_settings.enabled = true;
                    if !probe.models.is_empty() {
                        let key =
                            Some(self.jev_key_val.trim().to_string()).filter(|k| !k.is_empty());
                        guard.jev_models.ids = probe.models;
                        guard.jev_models.fetched_for =
                            fetch_key(&probe.base_url, &key).unwrap_or_default();
                        guard.jev_models.status = None;
                        guard.jev_models.fetching = false;
                    }
                }
            }
            ModelSlot::Llm => {
                self.llm_url_val = probe.base_url.clone();
                self.llm_url_input.update(cx, |input, cx| {
                    input.set_value(probe.base_url.clone(), window, cx)
                });
                if let Some(model) = &probe.recommended_model {
                    self.llm_model_val = model.clone();
                    self.llm_model_input
                        .update(cx, |input, cx| input.set_value(model.clone(), window, cx));
                }
                self.llm_temp_val = "0.0".to_string();
                self.llm_temp_input.update(cx, |input, cx| {
                    input.set_value("0.0".to_string(), window, cx)
                });
                self.llm_price_in_val.clear();
                self.llm_price_in_input
                    .update(cx, |input, cx| input.set_value(String::new(), window, cx));
                self.llm_price_out_val.clear();
                self.llm_price_out_input
                    .update(cx, |input, cx| input.set_value(String::new(), window, cx));
                if let Ok(mut guard) = self.state.lock() {
                    guard.config.llm_settings.enabled = true;
                    if !probe.models.is_empty() {
                        let key =
                            Some(self.llm_key_val.trim().to_string()).filter(|k| !k.is_empty());
                        guard.llm_models.ids = probe.models;
                        guard.llm_models.fetched_for =
                            fetch_key(&probe.base_url, &key).unwrap_or_default();
                        guard.llm_models.status = None;
                        guard.llm_models.fetching = false;
                    }
                }
            }
        }
        self.save_model_settings(cx);
    }
}
