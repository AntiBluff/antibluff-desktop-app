//! Top-level Model settings section: Jev card, Generative LLM card, and actions.

use super::super::button::{BTN_GAP, Button};
use super::super::{AntiBluffMainWindow, ui::*};
use super::catalog::ModelSlot;
use super::form::fields;
use crate::state::{LocalServerProbe, LocalServerStatus};
use gpui_kit::component::Icon;
use gpui_kit::{
    Context, Div, ParentElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};

impl AntiBluffMainWindow {
    /// The Stage-4 section: the Jev questioner, the generative auditor, and
    /// the actions that apply to both.
    pub(crate) fn render_model_settings(&mut self, cx: &mut Context<Self>) -> Div {
        self.probe_local_model_servers(false, cx);
        let (jev_enabled, llm_enabled, jev_configured, llm_configured, test_result, local_servers) = {
            let guard = self.state.lock().unwrap_or_else(|err| err.into_inner());
            (
                guard.config.jev_settings.enabled,
                guard.config.llm_settings.enabled,
                guard.config.jev_settings.is_configured(),
                guard.config.llm_settings.is_configured(),
                guard.model_test_result.clone(),
                guard.local_servers.clone(),
            )
        };
        // The protocol the form is holding decides which button reads active,
        // the same way it decides the request the engine sends.
        let jev_chat = self.jev_protocol_val == "openai";

        // The protocol pick: the active choice uses Warm Phosphor fill,
        // matching `.inventory-filters` in the landing-page preview.
        let jev_systemone_button = if jev_chat {
            Button::new("btn-jev-protocol-systemone").label("SystemOne")
        } else {
            Button::new("btn-jev-protocol-systemone")
                .selected()
                .label("SystemOne")
        }
        .on_click(cx.listener(|this, _, window, cx| {
            this.set_jev_protocol("systemone", window, cx);
        }));
        let jev_openai_button = if jev_chat {
            Button::new("btn-jev-protocol-openai")
                .selected()
                .label("OpenAI-compatible")
        } else {
            Button::new("btn-jev-protocol-openai").label("OpenAI-compatible")
        }
        .on_click(cx.listener(|this, _, window, cx| {
            this.set_jev_protocol("openai", window, cx);
        }));

        div()
            .flex()
            .flex_col()
            .w_full()
            // ── Local model servers ─────────────────────────────────────
            .child(self.render_local_servers_card(&local_servers, cx))
            .child(divider())
            // ── Jev ────────────────────────────────────────────────────
            .child(
                pane_group()
                    .child(Self::auditor_band(
                        IconName::Hexagon,
                        "Jev questioner",
                        "Judges suspicious code",
                        jev_configured,
                        Switch::new("sw-jev-enabled")
                            .checked(jev_enabled)
                            .on_change(cx.listener(|this, val, _, cx| {
                                this.set_jev_enabled(*val, cx);
                            })),
                    ))
                    .child(divider())
                    .child(
                        fields()
                            .child(self.choice_row(
                                "Protocol",
                                vec![jev_systemone_button, jev_openai_button],
                            ))
                            .child(self.settings_field("Base URL", &self.jev_url_input, None))
                            .child(self.secret_field("API key", &self.jev_key_input, None))
                            .child(self.model_row(
                                "Model",
                                &self.jev_model_input,
                                Some(280.0),
                                // Both protocols list: SystemOne asks the
                                // provider's account-level models route,
                                // the chat protocol its own base.
                                ModelSlot::Jev,
                                cx,
                            ))
                            // The chat protocol is the only one a sampling
                            // temperature applies to — SystemOne's request
                            // carries no sampling parameters — so the row
                            // shows under the OpenAI-compatible protocol only.
                            .when(jev_chat, |fields| {
                                fields.child(self.settings_field(
                                    "Temperature",
                                    &self.jev_temp_input,
                                    Some(120.0),
                                ))
                            })
                            .child(
                                self.price_row(&self.jev_price_in_input, &self.jev_price_out_input),
                            ),
                    ),
            )
            .child(divider())
            // ── Generative LLM ─────────────────────────────────────────
            .child(
                pane_group()
                    .child(Self::auditor_band(
                        IconName::NotebookPen,
                        "Generative LLM",
                        "Audits what Jev escalates",
                        llm_configured,
                        Switch::new("sw-llm-enabled")
                            .checked(llm_enabled)
                            .on_change(cx.listener(|this, val, _, cx| {
                                this.set_llm_enabled(*val, cx);
                            })),
                    ))
                    .child(divider())
                    .child(
                        fields()
                            .child(self.settings_field("Base URL", &self.llm_url_input, None))
                            .child(self.secret_field("API key", &self.llm_key_input, None))
                            .child(self.model_row(
                                "Model",
                                &self.llm_model_input,
                                Some(280.0),
                                // The generative auditor is OpenAI-compatible
                                // everywhere; the dropdown always applies.
                                ModelSlot::Llm,
                                cx,
                            ))
                            .child(self.settings_field(
                                "Temperature",
                                &self.llm_temp_input,
                                Some(120.0),
                            ))
                            .child(
                                self.price_row(&self.llm_price_in_input, &self.llm_price_out_input),
                            ),
                    ),
            )
            .child(divider())
            // ── Actions ─────────────────────────────────────────────────
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(24.0))
                    .px(px(CARD_PAD))
                    .py(px(12.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when_some(test_result, |slot, result| {
                                slot.child(muted(result).whitespace_normal())
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(BTN_GAP))
                            .flex_shrink_0()
                            .child(
                                Button::new("btn-test-models")
                                    .label("Test connection")
                                    .icon(Icon::new(IconName::RefreshCw))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.test_model_connections(cx);
                                    })),
                            )
                            .child(
                                Button::new("btn-save-models")
                                    .primary()
                                    .label("Save")
                                    .icon(Icon::new(IconName::Check))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save_model_settings(cx);
                                    })),
                            ),
                    ),
            )
    }

    /// Auto-discovered local model servers (`:11434` and `:1337`), their live
    /// readiness status, and one-click buttons to apply them into the form.
    fn render_local_servers_card(
        &self,
        snapshot: &crate::state::LocalServersSnapshot,
        cx: &mut Context<Self>,
    ) -> Div {
        let detect_label = if snapshot.probing {
            "Probing…"
        } else {
            "Detect local"
        };
        pane_group()
            .child(
                band_header()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(12.0))
                            .flex_1()
                            .min_w_0()
                            .child(card_title(IconName::SquareTerminal, "Local model servers"))
                            .child(muted("127.0.0.1:11434 & 127.0.0.1:1337").truncate()),
                    )
                    .child(
                        Button::new("btn-detect-local-models")
                            .label(detect_label)
                            .icon(Icon::new(IconName::RefreshCw))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.probe_local_model_servers(true, cx);
                            })),
                    ),
            )
            .child(divider())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .py(px(4.0))
                    .child(self.render_local_server_row(
                        "Ollama (:11434)",
                        "127.0.0.1:11434",
                        snapshot.probing,
                        snapshot.jev_server.as_ref(),
                        ModelSlot::Jev,
                        "Use for Jev",
                        "btn-use-local-jev",
                        cx,
                    ))
                    .child(self.render_local_server_row(
                        "Local LLM (:1337)",
                        "127.0.0.1:1337",
                        snapshot.probing,
                        snapshot.llm_server.as_ref(),
                        ModelSlot::Llm,
                        "Use for LLM",
                        "btn-use-local-llm",
                        cx,
                    )),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn render_local_server_row(
        &self,
        fallback_label: &str,
        endpoint_hint: &str,
        probing: bool,
        probe: Option<&LocalServerProbe>,
        slot: ModelSlot,
        apply_label: &'static str,
        button_id: &'static str,
        cx: &mut Context<Self>,
    ) -> Div {
        let title = probe.map_or(fallback_label, |p| p.label.as_str());
        let (chip_color, chip_text, detail, can_apply) = match probe {
            None if probing => (
                live().faint,
                "Probing…".to_string(),
                format!("Checking {endpoint_hint}…"),
                false,
            ),
            None => (
                live().faint,
                "Not checked".to_string(),
                format!("Click Detect local to probe {endpoint_hint}"),
                false,
            ),
            Some(p) => match &p.status {
                LocalServerStatus::Ready => {
                    let chip = match p.latency_ms {
                        Some(ms) => format!("Ready · {ms} ms"),
                        None => "Ready".to_string(),
                    };
                    let count = p.models.len();
                    let noun = if count == 1 { "model" } else { "models" };
                    let summary = match (&p.recommended_model, p.has_decision_model) {
                        (Some(model), true) => {
                            format!("{model} · {count} {noun} · SystemOne ready")
                        }
                        (Some(model), false) => format!("{model} · {count} {noun}"),
                        (None, _) => format!("{count} {noun} ready"),
                    };
                    (live().green, chip, summary, true)
                }
                LocalServerStatus::AuthRequired => {
                    let chip = match p.latency_ms {
                        Some(ms) => format!("Auth required · {ms} ms"),
                        None => "Auth required".to_string(),
                    };
                    (
                        live().signal,
                        chip,
                        format!(
                            "Reachable on {endpoint_hint}: enter API key and click Detect local"
                        ),
                        true,
                    )
                }
                LocalServerStatus::NoModels(reason) => (
                    live().muted,
                    "No models".to_string(),
                    format!("Reachable on {endpoint_hint} ({reason})"),
                    false,
                ),
                LocalServerStatus::Offline => (
                    live().faint,
                    "Offline".to_string(),
                    format!("Not listening on {endpoint_hint}"),
                    false,
                ),
            },
        };

        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .px(px(CARD_PAD))
            .py(px(8.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .flex_1()
                    .min_w_0()
                    .child(row_title(title.to_string()))
                    .child(muted(detail).truncate()),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(BTN_GAP))
                    .flex_shrink_0()
                    .child(status_chip(chip_color, chip_text))
                    .when(can_apply, |row| {
                        row.child(
                            Button::new(button_id)
                                .label(apply_label)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.apply_detected_local_server(slot, window, cx);
                                })),
                        )
                    }),
            )
    }
}
