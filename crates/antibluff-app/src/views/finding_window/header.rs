//! The finding-review window header bar: package title, verdict chip,
//! install locations, and editor / mark-safe actions.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px, rgb};

use crate::state::{mark_item_safe, unmark_item_safe};
use crate::views::ui::{
    BTN_GAP, Button, fs_base, fs_lg, kind_icon_tile, live, status_chip, verdict_meta,
};

use super::places::installed_at_list;
use super::window::FindingReview;

impl FindingReview {
    /// Renders the top bar with package metadata and action buttons.
    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let marked_safe = self.marked_safe;
        let can_mark_safe = self.can_mark_safe;

        div()
            .flex_shrink_0()
            .flex()
            .flex_row()
            .items_start()
            .justify_between()
            .gap(px(16.0))
            .px(px(20.0))
            .py(px(14.0))
            .bg(rgb(live().sidebar))
            .border_b_1()
            .border_color(rgb(live().hairline))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .min_w_0()
                            .child(kind_icon_tile(self.kind, 28.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_baseline()
                                    .gap(px(8.0))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(fs_lg()))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .line_height(px(24.0))
                                            .child(self.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(px(fs_base()))
                                            .text_color(rgb(live().muted))
                                            .child(self.version.clone()),
                                    ),
                            )
                            .child(status_chip(self.verdict_color, self.verdict_label)),
                    )
                    .child(installed_at_list(&self.scan_spec, &self.locations)),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(BTN_GAP))
                    .flex_shrink_0()
                    .child(
                        Button::new("finding-open-editor")
                            .label("Open in editor")
                            .icon(Icon::new(IconName::FileCode))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_in_editor();
                                cx.notify();
                            })),
                    )
                    .child(if marked_safe {
                        Button::new("finding-undo-safe")
                            .label("Undo safe mark")
                            .icon(Icon::new(IconName::Undo2))
                            .on_click(cx.listener(|this, _, _, cx| {
                                match unmark_item_safe(this.state.clone(), this.scan_spec.clone()) {
                                    Some(verdict) => {
                                        let (color, label) = verdict_meta(&verdict);
                                        this.verdict_color = color;
                                        this.verdict_label = label;
                                        this.marked_safe = false;
                                        this.can_mark_safe = true;
                                        this.notice = Some(
                                            "Safe mark removed on this Mac. \
                                             A scan will confirm the verdict."
                                                .to_string(),
                                        );
                                    }
                                    None => {
                                        this.notice = Some(
                                            "No safe mark to undo on this Mac.".to_string(),
                                        );
                                    }
                                }
                                cx.notify();
                            }))
                    } else {
                        let spec = self.scan_spec.clone();
                        Button::new("finding-mark-safe")
                            .primary()
                            .label("Mark safe")
                            .icon(Icon::new(IconName::ShieldCheck))
                            .disabled(!can_mark_safe)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                mark_item_safe(this.state.clone(), spec.clone());
                                this.marked_safe = true;
                                this.can_mark_safe = false;
                                this.verdict_label = "Marked safe";
                                this.verdict_color = live().green;
                                this.notice = Some(
                                    "Marked safe on this Mac. Later scans of this hash stay allowed."
                                        .to_string(),
                                );
                                cx.notify();
                            }))
                    }),
            )
    }
}
