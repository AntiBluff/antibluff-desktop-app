//! Reusable form-row primitives and auditor header band for Model settings.

use super::super::button::{BTN_GAP, Button};
use super::super::{AntiBluffMainWindow, ui::*};
use super::catalog::ModelSlot;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::{Context, Div, Entity, ParentElement as _, Styled as _, div, px, rgb};

/// Width of the name-and-hint column in a form row when wide.
const FIELD_LABEL_W: f32 = 220.0;
/// Width of the name-and-hint column in a form row when the Settings pane is narrow.
const FIELD_LABEL_COMPACT_W: f32 = 152.0;
/// Minimum Settings pane width for the wide form label column.
const FORM_WIDE_W: f32 = 620.0;
/// Width of a full-length input (URLs, keys).
const FIELD_INPUT_W: f32 = 440.0;
/// Width of one price input.
const PRICE_INPUT_W: f32 = 140.0;

/// The fields of one group, with a little air above the first and below the
/// last so they do not sit on the group's rules.
pub(super) fn fields() -> Div {
    div().flex().flex_col().w_full().py(px(6.0))
}

impl AntiBluffMainWindow {
    /// Label column width and row gap adapted to the current Settings pane width.
    fn form_label_layout(&self) -> (f32, f32) {
        if self.rail_content_width(Pane::SettingsRail) < FORM_WIDE_W {
            (FIELD_LABEL_COMPACT_W, 14.0)
        } else {
            (FIELD_LABEL_W, 24.0)
        }
    }

    /// One form row: the field's name in a fixed column, the control
    /// starting on the same line down the whole card. The name is quieter
    /// than a group's title, so the values are what the eye lands on; no
    /// sub-line under it — the label is enough.
    fn field_row(&self, label: &str, control: Div) -> Div {
        let (label_w, gap) = self.form_label_layout();
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(gap))
            .px(px(CARD_PAD))
            .py(px(8.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .w(px(label_w))
                    .flex_shrink_0()
                    .child(
                        div()
                            .text_size(px(fs_base()))
                            .text_color(rgb(live().ink_soft))
                            .child(label.to_string()),
                    ),
            )
            .child(div().flex_1().min_w_0().child(control))
    }

    /// A [`Self::field_row`] holding one input, [`FIELD_INPUT_W`] wide unless
    /// the value is short enough to deserve less.
    pub(super) fn settings_field(
        &self,
        label: &str,
        input: &Entity<InputState>,
        width: Option<f32>,
    ) -> Div {
        self.field_row(
            label,
            div()
                .w_full()
                .max_w(px(width.unwrap_or(FIELD_INPUT_W)))
                .child(Input::new(input)),
        )
    }

    /// The per-model price pair: input price, then output price. Both are
    /// optional — an empty pair falls back to the built-in list price the
    /// Usage section estimates from.
    pub(super) fn price_row(
        &self,
        price_in: &Entity<InputState>,
        price_out: &Entity<InputState>,
    ) -> Div {
        self.field_row(
            "Price per 1M tokens",
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(BTN_GAP))
                .w_full()
                .min_w_0()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .max_w(px(PRICE_INPUT_W))
                        .child(Input::new(price_in)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .max_w(px(PRICE_INPUT_W))
                        .child(Input::new(price_out)),
                ),
        )
    }

    /// A [`Self::settings_field`] whose input carries the framework's mask
    /// toggle — the value renders hidden, and the eye button reveals it.
    /// Masking is presentation only: what the form reads and saves is the real
    /// text either way.
    pub(super) fn secret_field(
        &self,
        label: &str,
        input: &Entity<InputState>,
        width: Option<f32>,
    ) -> Div {
        self.field_row(
            label,
            div()
                .w_full()
                .max_w(px(width.unwrap_or(FIELD_INPUT_W)))
                .child(Input::new(input).mask_toggle()),
        )
    }

    /// A [`Self::field_row`] holding a wrapped row of buttons, all one
    /// height — the protocol pick.
    pub(super) fn choice_row(&self, label: &str, buttons: Vec<Button>) -> Div {
        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .flex_wrap()
            .gap(px(BTN_GAP));
        for button in buttons {
            row = row.child(button);
        }
        self.field_row(label, row)
    }

    /// Header band of one auditor: its name and role on the left, whether it
    /// is set up and its switch on the right.
    pub(super) fn auditor_band(
        icon: IconName,
        name: &'static str,
        role: &'static str,
        configured: bool,
        switch: Switch,
    ) -> Div {
        band_header()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .flex_1()
                    .min_w_0()
                    .child(card_title(icon, name))
                    .child(muted(role).truncate()),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(BTN_GAP))
                    .flex_shrink_0()
                    .child(status_chip(
                        if configured {
                            live().green
                        } else {
                            live().faint
                        },
                        if configured {
                            "Configured"
                        } else {
                            "Not set up"
                        },
                    ))
                    .child(switch),
            )
    }

    /// One auditor's Model row: the free-form input (a local server's model
    /// name is only yours to know), plus the dropdown that lists the models
    /// the provider returned for the configured endpoint.
    pub(super) fn model_row(
        &self,
        label: &str,
        input: &Entity<InputState>,
        input_w: Option<f32>,
        slot: ModelSlot,
        cx: &mut Context<Self>,
    ) -> Div {
        let control = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(BTN_GAP))
            .w_full()
            .min_w_0()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .max_w(px(input_w.unwrap_or(FIELD_INPUT_W)))
                    .child(Input::new(input)),
            )
            .child(div().flex_shrink_0().child(self.models_popover(slot, cx)));
        self.field_row(label, control)
    }
}
