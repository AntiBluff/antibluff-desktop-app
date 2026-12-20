//! Header band of the Prompts section: status chip and global Reset/Save actions.

use super::super::button::{BTN_GAP, Button};
use super::super::{AntiBluffMainWindow, ui::*};
use gpui_kit::component::Icon;
use gpui_kit::{Context, Div, ParentElement as _, Styled as _, div, px};

impl AntiBluffMainWindow {
    /// Header band with the overall actions at the top of the Prompts pane so
    /// Reset all and Save & apply are always where the section starts.
    pub(super) fn prompts_header_band(&self, customized: usize, cx: &mut Context<Self>) -> Div {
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
                            .child(card_title(IconName::ScrollText, "Prompt manager"))
                            .child(muted("Every prompt Stage 4 sends").truncate())
                            // The state chip is a label, so it lives with the
                            // titles — the action row holds buttons only, all
                            // one size.
                            .child(status_chip(
                                if customized > 0 {
                                    live().red
                                } else {
                                    live().faint
                                },
                                if customized > 0 {
                                    format!("{customized} customized")
                                } else {
                                    "All defaults".to_string()
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(BTN_GAP))
                            .flex_shrink_0()
                            .child(
                                Button::new("btn-prompts-reset")
                                    .ghost()
                                    .label("Reset all")
                                    .icon(Icon::new(IconName::RotateCw))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let view = cx.entity().downgrade();
                                        let dirty = this.customized_prompt_count(cx);
                                        confirm(
                                            window,
                                            cx,
                                            Confirm {
                                                icon: IconName::ScrollText,
                                                title: "Reset every prompt field?".into(),
                                                body: format!(
                                                    "{dirty} field(s) go back to the engine's \
                                                     calibrated default wording. Your edits save \
                                                     only when you press Save & apply."
                                                )
                                                .into(),
                                                action: "Reset fields".into(),
                                            },
                                            move |window, cx| {
                                                let Some(view) = view.upgrade() else {
                                                    return;
                                                };
                                                view.update(cx, |this, cx| {
                                                    this.reset_all_prompt_fields(window, cx);
                                                    cx.notify();
                                                });
                                            },
                                        );
                                    })),
                            )
                            .child(
                                Button::new("btn-prompts-save")
                                    .primary()
                                    .label("Save & apply")
                                    .icon(Icon::new(IconName::Check))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save_prompt_settings(cx);
                                    })),
                            ),
                    ),
            )
            .child(divider())
            .child(
                div().px(px(CARD_PAD)).py(px(12.0)).child(
                    muted(
                        "Open a group to see its prompts. A field counts as edited \
                             only when its text differs from the engine's calibrated \
                             original. The chips, the row figures, and the diff view \
                             compare against the same original, so only a real \
                             difference shows. Arrange the Jev questions your way: \
                             reorder, disable, remove, rename, or add. Edits and \
                             resets stay drafts until you press Save & apply, which \
                             rebuilds both auditors. Connection settings (keys, \
                             endpoints, models) live in Model settings.",
                    )
                    .whitespace_normal(),
                ),
            )
    }
}
