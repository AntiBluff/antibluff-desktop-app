//! Top-level Model settings section: Jev card, Generative LLM card, and actions.

use super::super::button::{BTN_GAP, Button};
use super::super::{AntiBluffMainWindow, ui::*};
use super::catalog::ModelSlot;
use super::form::fields;
use gpui_kit::component::Icon;
use gpui_kit::{
    Context, Div, ParentElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};

impl AntiBluffMainWindow {
    /// The Stage-4 section: the Jev questioner, the generative auditor, and
    /// the actions that apply to both.
    pub(crate) fn render_model_settings(&mut self, cx: &mut Context<Self>) -> Div {
        let (jev_enabled, llm_enabled, jev_configured, llm_configured, test_result) = {
            let guard = self.state.lock().unwrap_or_else(|err| err.into_inner());
            (
                guard.config.jev_settings.enabled,
                guard.config.llm_settings.enabled,
                guard.config.jev_settings.is_configured(),
                guard.config.llm_settings.is_configured(),
                guard.model_test_result.clone(),
            )
        };
        // The protocol the form is holding decides which button reads active,
        // the same way it decides the request the engine sends.
        let jev_chat = self.jev_protocol_val == "openai";
        let local_workstation_active = !jev_chat
            && self.jev_url_val.trim() == "http://127.0.0.1:11434/v1/systemone"
            && self.jev_model_val.trim() == "tev1"
            && self.llm_url_val.trim() == "http://127.0.0.1:1337/v1";

        let local_preset_button = if local_workstation_active {
            Button::new("btn-preset-local-workstation")
                .selected()
                .label("Local Workstation (tev1 :11434 + Local LLM :1337)")
        } else {
            Button::new("btn-preset-local-workstation")
                .label("Local Workstation (tev1 :11434 + Local LLM :1337)")
        }
        .on_click(cx.listener(|this, _, window, cx| {
            this.apply_local_workstation_preset(window, cx);
        }));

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
            // ── Presets ────────────────────────────────────────────────
            .child(
                pane_group()
                    .child(fields().child(self.choice_row("Preset", vec![local_preset_button]))),
            )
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
}
