//! Subfield editors, calibration warnings, and footer actions for the Jev group.

use super::super::button::{BTN_GAP, Button};
use super::super::{AntiBluffMainWindow, ui::*};
use super::catalog::PromptField;
use super::diff::{diff_panel, diff_stats, word_segments};
use antibluff_llm::jev::questions::BROAD;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    Context, Div, FontWeight, ParentElement as _, SharedString, Styled as _, div,
    prelude::FluentBuilder as _, px, rgb,
};

impl AntiBluffMainWindow {
    /// One of an open question's three fields (instructions, yes, no): shown
    /// directly, with no third toggle level between the question and its
    /// editors. Same chip, reset, and diff-from-original rules as a top-level
    /// field.
    pub(super) fn prompt_subfield_editor(
        &self,
        field: &PromptField,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(input) = self.prompt_inputs.get(&field.key) else {
            return div();
        };
        let input = input.clone();
        let current = input.read(cx).value().to_string();
        let customized = current.trim() != field.default_text.trim();
        let segs = customized.then(|| word_segments(&field.default_text, &current));
        let (added, removed) = segs.as_ref().map(|segs| diff_stats(segs)).unwrap_or((0, 0));
        let reset_key = field.key.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .px(px(CARD_PAD))
            .py(px(8.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(BTN_GAP))
                    .child(row_title(field.label.clone()).truncate().flex_1().min_w_0())
                    .child(if customized {
                        status_chip(live().red, "Customized")
                    } else {
                        chip_quiet("Default")
                    })
                    .when(customized, |row| {
                        row.child(
                            Button::new(SharedString::from(format!("prm-reset-{}", field.key)))
                                .ghost()
                                .label("Reset")
                                .icon(Icon::new(IconName::RotateCw))
                                .tooltip("Reset this field to the engine default")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.reset_prompt_field(&reset_key, window, cx);
                                })),
                        )
                    }),
            )
            .child(Textarea::new(&input))
            .when(customized, |row| {
                row.child(diff_panel(
                    segs.as_deref().unwrap_or_default(),
                    added,
                    removed,
                ))
            })
    }

    /// One of a custom question's fields: a plain editor. There is no
    /// calibrated original to diff against and nothing to reset to.
    pub(super) fn prompt_custom_subfield(&self, key: &str, label: &str) -> Div {
        let Some(input) = self.prompt_inputs.get(key) else {
            return div();
        };
        let input = input.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .px(px(CARD_PAD))
            .py(px(8.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(row_title(label.to_string()).truncate().flex_1().min_w_0()),
            )
            .child(Textarea::new(&input))
    }

    /// The calibration warning that heads the Jev group when it is open.
    pub(super) fn jev_calibration_warning(&self) -> Div {
        // The wording warning doubles under the chat protocol: the cuts were
        // calibrated on SystemOne answers, which a chat model does not give.
        let chat_protocol = self
            .state
            .lock()
            .map(|guard| guard.config.jev_settings.protocol_name() == "openai")
            .unwrap_or(false);
        div()
            .px(px(CARD_PAD))
            .py(px(12.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(Icon::new(IconName::TriangleAlert).small())
                    .child(
                        div()
                            .text_size(px(fs_sm()))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(live().red))
                            .child("Calibrated wording"),
                    ),
            )
            .child(
                muted(
                    "Every measurement used the default wording. The engine tuned the \
                     decision cuts and the corroboration thresholds on roughly 26,000 \
                     labelled packages. An edit changes the answers, so measure your \
                     wording again.",
                )
                .whitespace_normal(),
            )
            .when(chat_protocol, |group| {
                group.child(
                    muted(
                        "The Jev questioner is on the OpenAI-compatible chat protocol: a \
                         chat model's self-reported probabilities are not the SystemOne \
                         answers the decision cuts were calibrated on. Wording edits are \
                         doubly unmeasured — retune the corroboration thresholds before \
                         trusting the verdicts.",
                    )
                    .whitespace_normal(),
                )
            })
    }

    /// The warning shown when the broad question — the one that decides the
    /// verdict — is not enabled in the drafted set.
    pub(super) fn broad_question_warning(&self) -> Div {
        let broad_on = self
            .prompt_questions
            .iter()
            .any(|slot| slot.enabled && slot.storage == BROAD);
        if broad_on {
            return div();
        }
        div()
            .px(px(CARD_PAD))
            .pb(px(12.0))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(
                Icon::new(IconName::TriangleAlert)
                    .small()
                    .text_color(rgb(live().red)),
            )
            .child(
                muted(
                    "The broad question decides the verdict. Disable or remove the \
                     broad question and Jev flags nothing on its own. The questions \
                     below only name what the scan found.",
                )
                .whitespace_normal(),
            )
    }

    /// The add / restore actions at the end of the Jev group.
    pub(super) fn jev_group_footer(
        &self,
        removed_builtins: &[&'static str],
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(BTN_GAP))
            .px(px(CARD_PAD))
            .py(px(10.0))
            .child(
                Button::new("btn-q-add")
                    .ghost()
                    .label("Add question")
                    .icon(Icon::new(IconName::Plus))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.add_prompt_question(window, cx);
                    })),
            )
            .when(!removed_builtins.is_empty(), |row| {
                row.child(
                    Button::new("btn-q-restore")
                        .ghost()
                        .label(format!("Restore removed ({})", removed_builtins.len()))
                        .icon(Icon::new(IconName::RefreshCw))
                        .tooltip("Add every removed built-in question back, at the end")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.restore_removed_prompt_questions();
                            cx.notify();
                        })),
                )
            })
    }
}
