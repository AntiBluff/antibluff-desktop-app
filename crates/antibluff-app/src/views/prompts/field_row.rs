//! Top-level prompt field row: collapsed summary or expanded editor with diff.

use super::super::button::{BTN_GAP, Button};
use super::super::{AntiBluffMainWindow, ui::*};
use super::catalog::PromptField;
use super::diff::{diff_panel, diff_stats, word_segments};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    Context, Div, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px, rgb,
};

impl AntiBluffMainWindow {
    /// One prompt field. Collapsed it is a single quiet row that shows only
    /// what matters — the difference from the original when one exists;
    /// expanded it is the editor plus the live diff against the original, so
    /// an edit is visible as a diff and not as a full box.
    pub(super) fn prompt_field_row(&self, field: &PromptField, cx: &mut Context<Self>) -> Div {
        let open_key = format!("f:{}", field.key);
        let open = self.prompt_open_state(&open_key);
        let Some(input) = self.prompt_inputs.get(&field.key) else {
            return div();
        };
        let input = input.clone();
        let current = input.read(cx).value().to_string();
        let customized = current.trim() != field.default_text.trim();
        let segs = customized.then(|| word_segments(&field.default_text, &current));
        let (added, removed) = segs.as_ref().map(|segs| diff_stats(segs)).unwrap_or((0, 0));
        let reset_key = field.key.clone();

        // The label block is the toggle: rows open on demand, so an unedited
        // field never presents itself as an editor.
        let label_block = |open: bool| {
            let open_key = open_key.clone();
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
                .on_click(cx.listener(move |this, _, _, cx| {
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
                        .child(row_title(field.label.clone()).truncate())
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

        if !open {
            // Collapsed: one line, the diff figure when the text moved.
            return div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(BTN_GAP))
                .px(px(CARD_PAD))
                .py(px(8.0))
                .child(label_block(false))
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
                });
        }

        // Expanded: the editor, and under it the live diff from the original.
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .px(px(CARD_PAD))
            .py(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(BTN_GAP))
                    .child(label_block(true))
                    .child(if customized {
                        status_chip(live().red, "Customized")
                    } else {
                        chip_quiet("Default")
                    })
                    .child(
                        Button::new(SharedString::from(format!("prm-reset-{}", field.key)))
                            .ghost()
                            .label("Reset")
                            .icon(Icon::new(IconName::RotateCw))
                            .tooltip("Reset this field to the engine default")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.reset_prompt_field(&reset_key, window, cx);
                            })),
                    ),
            )
            .when(!field.hint.is_empty(), |row| {
                row.child(muted(field.hint.clone()).whitespace_normal())
            })
            .child(Textarea::new(&input))
            .when(customized, |row| {
                row.child(diff_panel(
                    segs.as_deref().unwrap_or_default(),
                    added,
                    removed,
                ))
            })
    }
}
