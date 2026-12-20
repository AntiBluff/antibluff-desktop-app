//! One Jev question row: collapsed summary + controls, or expanded editor.

use super::super::button::{BTN_GAP, Button};
use super::super::{AntiBluffMainWindow, ui::*};
use super::catalog::{PromptQuestionSlot, catalog_question};
use gpui_kit::component::input::Input;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    Context, Div, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px, rgb,
};

/// Width of the title editor's label column, matching Model settings' rows.
const TITLE_LABEL_W: f32 = 180.0;

impl AntiBluffMainWindow {
    /// One Jev question: a quiet row that opens into its title editor and its
    /// three wording fields. The row's strip manages the set: sent on/off,
    /// move up/down, remove; built-ins keep their reset and diff, custom
    /// questions are plain editors.
    pub(super) fn prompt_question_row(
        &self,
        idx: usize,
        slot: &PromptQuestionSlot,
        cx: &mut Context<Self>,
    ) -> Div {
        let open_key = format!("q:{}", slot.storage);
        let open = self.prompt_open_state(&open_key);
        let is_builtin = catalog_question(&slot.storage).is_some();
        let customized = is_builtin && self.slot_is_edited(slot, cx);
        let (added, removed) = if is_builtin {
            self.slot_diff_stats(slot, cx)
        } else {
            (0, 0)
        };

        let header = {
            let open_key = open_key.clone();
            let storage = slot.storage.clone();
            div()
                .id(SharedString::from(format!("prm-open-{open_key}")))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .min_w_0()
                .flex_1()
                .cursor_pointer()
                .hover(|s| s.bg(rgb(live().card_inner)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.ensure_prompt_title_input(&storage, window, cx);
                    this.toggle_prompt_open(&open_key);
                    cx.notify();
                }))
                .child(
                    Icon::new(if open {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .small()
                    .text_color(rgb(live().muted)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .min_w_0()
                        .child(row_title(format!("{:02} · {}", idx + 1, slot.title)).truncate())
                        .when(customized, |column| {
                            column.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .font_family(FONT_MONO)
                                    .text_size(px(fs_xs()))
                                    .when(added > 0, |stats| {
                                        stats.child(
                                            div()
                                                .text_color(rgb(live().green))
                                                .child(format!("+{added}")),
                                        )
                                    })
                                    .when(removed > 0, |stats| {
                                        stats.child(
                                            div()
                                                .text_color(rgb(live().red))
                                                .child(format!("-{removed}")),
                                        )
                                    })
                                    .child(muted("vs original").text_size(px(fs_xs()))),
                            )
                        }),
                )
        };

        let chip = if !is_builtin {
            chip_quiet("Custom question")
        } else if customized {
            status_chip(live().red, "Customized")
        } else {
            chip_quiet("Default")
        };

        // The management strip: sent on/off, move, remove.
        let storage_for_switch = slot.storage.clone();
        let storage_for_remove = slot.storage.clone();
        let down_at_end = idx + 1 >= self.prompt_questions.len();
        let controls = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(BTN_GAP))
            .flex_shrink_0()
            .child(chip)
            .child(
                Switch::new(SharedString::from(format!("prm-q-sw-{}", slot.storage)))
                    .checked(slot.enabled)
                    .on_change(cx.listener(move |this, value, _, cx| {
                        this.set_prompt_question_enabled(&storage_for_switch, *value);
                        cx.notify();
                    })),
            )
            .child(
                Button::new(SharedString::from(format!("prm-q-up-{}", slot.storage)))
                    .ghost()
                    .icon(Icon::new(IconName::ArrowUp))
                    .tooltip("Move earlier")
                    .disabled(idx == 0)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.move_prompt_question(idx, -1);
                        cx.notify();
                    })),
            )
            .child(
                Button::new(SharedString::from(format!("prm-q-down-{}", slot.storage)))
                    .ghost()
                    .icon(Icon::new(IconName::ArrowDown))
                    .tooltip("Move later")
                    .disabled(down_at_end)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.move_prompt_question(idx, 1);
                        cx.notify();
                    })),
            )
            .child(
                Button::new(SharedString::from(format!("prm-q-remove-{}", slot.storage)))
                    .ghost()
                    .icon(Icon::new(IconName::X))
                    .tooltip("Remove this question")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.remove_prompt_question(&storage_for_remove);
                        cx.notify();
                    })),
            );

        let row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(BTN_GAP))
            .px(px(CARD_PAD))
            .py(px(8.0))
            .child(header)
            .child(controls)
            .when(!slot.enabled, |row| row.opacity(0.55));

        if !open {
            return row;
        }

        // Expanded: the title editor, then the three wording fields.
        let title_input = self.prompt_title_inputs.get(&slot.storage).cloned();
        let mut expanded = div().w_full().child(row).child(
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
                        .gap(px(10.0))
                        .child(
                            label("Title · asked as")
                                .w(px(TITLE_LABEL_W))
                                .flex_shrink_0(),
                        )
                        .when_some(title_input, |row, input| {
                            row.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .max_w(px(360.0))
                                    .child(Input::new(&input)),
                            )
                        }),
                )
                .child(
                    muted(
                        "The key the engine asks the question under on the wire. A built-in keeps \
                         feeding its original signal when renamed. The engine asks each \
                         custom question and records its answer. The calibrated decision \
                         cuts keep reading the built-in signals. A custom question goes out \
                         only with instructions and both criteria.",
                    )
                    .whitespace_normal(),
                ),
        );
        for (part, label) in [
            ("instructions", "Instructions"),
            ("yes", "Counts as YES when"),
            ("no", "Counts as NO when"),
        ] {
            let key = format!("q:{}:{}", slot.storage, part);
            if is_builtin {
                if let Some(field) = self.prompt_fields.iter().find(|f| f.key == key) {
                    expanded = expanded.child(self.prompt_subfield_editor(field, cx));
                }
            } else {
                expanded = expanded.child(self.prompt_custom_subfield(&key, label));
            }
        }
        expanded
    }
}
