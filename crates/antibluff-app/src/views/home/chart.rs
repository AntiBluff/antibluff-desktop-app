//! The scan-activity bar chart with hover tooltips.

use gpui_kit::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px, rgb,
};

use crate::views::ui::{CHIP_RADIUS, CTRL_RADIUS, fs_xs, live};

use super::cache::{CHART_H, HomeBucketVm};

impl super::super::AntiBluffMainWindow {
    /// Renders the activity bars from the cached buckets, anchoring each tooltip
    /// toward the nearer screen edge.
    pub(super) fn render_activity_chart(
        &self,
        buckets: &[HomeBucketVm],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let n = buckets.len();
        let dense = n > 12;
        const TOOLTIP_ROOM: f32 = 44.0;
        div()
            .flex()
            .flex_row()
            .items_end()
            .justify_between()
            .w_full()
            .pt(px(TOOLTIP_ROOM))
            .children(buckets.iter().enumerate().map(|(i, b)| {
                let hovered = self.hovered_bucket == Some(i);
                let tooltip_right = i > n / 2;
                let label = b.label.clone();
                let line1 = b.tooltip_line1.clone();
                let line2 = b.tooltip_line2.clone();
                let total_h = b.total_h;
                let is_now = b.is_now;
                let bar_w = 4.0;
                // Blocked is hazard yellow everywhere; a day with a blocked
                // scan paints the alarm colour.
                let fill = if b.blocked_h > 0.0 {
                    live().signal
                } else {
                    live().ink_soft
                };

                div()
                    .id(("bucket", i))
                    .relative()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_end()
                    .gap(px(10.0))
                    .flex_1()
                    .pt(px(6.0))
                    .rounded(px(CHIP_RADIUS))
                    .cursor_default()
                    .when(hovered, |d| d.bg(rgb(live().card_inner)))
                    .on_hover(cx.listener(move |this, is_hovered, _, cx| {
                        let next = if *is_hovered { Some(i) } else { None };
                        if this.hovered_bucket != next
                            && (next.is_some() || this.hovered_bucket == Some(i))
                        {
                            this.hovered_bucket = next;
                            cx.notify();
                        }
                    }))
                    .when(hovered, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top(px(-TOOLTIP_ROOM + 4.0))
                                .when(tooltip_right, |t| t.right(px(0.0)))
                                .when(!tooltip_right, |t| t.left(px(0.0)))
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(CTRL_RADIUS))
                                .bg(rgb(live().card_inner))
                                .border_1()
                                .border_color(rgb(live().outline))
                                .whitespace_nowrap()
                                .text_size(px(fs_xs()))
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(live().ink))
                                        .child(line1),
                                )
                                .child(div().text_color(rgb(live().muted)).child(line2)),
                        )
                    })
                    .child(
                        div()
                            .relative()
                            .w(px(bar_w))
                            .h(px(CHART_H))
                            .child(
                                div()
                                    .absolute()
                                    .bottom(px(0.0))
                                    .w(px(bar_w))
                                    .h(px(CHART_H))
                                    .bg(rgb(live().card_hover)),
                            )
                            .when(total_h > 0.0, |track| {
                                track.child(
                                    div()
                                        .absolute()
                                        .bottom(px(0.0))
                                        .w(px(bar_w))
                                        .h(px(total_h))
                                        .bg(rgb(if hovered { live().ink } else { fill })),
                                )
                            }),
                    )
                    .child(
                        div()
                            .h(px(14.0))
                            .text_size(px(if dense { 10.0 } else { fs_xs() }))
                            .font_weight(if hovered || is_now {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(rgb(if hovered {
                                live().ink
                            } else if is_now {
                                live().ink_soft
                            } else {
                                live().faint
                            }))
                            .child(label),
                    )
            }))
    }
}
