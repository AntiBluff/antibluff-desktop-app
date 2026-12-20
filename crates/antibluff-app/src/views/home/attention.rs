//! The "Needs attention" card at the bottom of the home page.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px, rgb,
};

use crate::views::finding_window::open_block_window;
use crate::views::ui::{
    fs_md, fs_sm, fs_xs, card_flush, card_header, card_title, divider, empty_state, fmt_count,
    kind_icon_tile, link_arrow, list_row, live, status_chip, verdict_chip,
};

use super::super::AntiBluffMainWindow;
use super::cache::HomeAttentionVm;
use super::view::open_attention;

impl AntiBluffMainWindow {
    /// Renders the "Needs attention" card: count chip, the cached rows, an empty
    /// state, and a "View all" link when the list is capped at eight.
    pub(super) fn render_attention(
        &mut self,
        settled: bool,
        total: usize,
        rows: &[HomeAttentionVm],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let shown = rows.len();
        let empty_copy = if settled {
            "Nothing needs attention. Blocked and suspicious items will show up here."
        } else {
            "Still finding your libraries. Blocked and suspicious items will show up here once \
             the inventory is complete."
        };
        card_flush()
            .child(
                card_header()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .child(card_title(IconName::CircleAlert, "Needs attention"))
                            .when(total > 0, |h| {
                                h.child(status_chip(live().red, fmt_count(total)))
                            }),
                    )
                    .when(total > shown, |header| {
                        header.child(
                            link_arrow(
                                "home-attention-inventory",
                                format!("View all {}", fmt_count(total)),
                            )
                            .on_click(cx.listener(|this, _, _, cx| open_attention(this, cx))),
                        )
                    }),
            )
            .child(divider())
            .when(rows.is_empty(), |card| {
                card.child(empty_state(
                    if settled {
                        IconName::ShieldCheck
                    } else {
                        IconName::RefreshCw
                    },
                    empty_copy,
                ))
            })
            .children(rows.iter().enumerate().map(|(index, item)| {
                let spec = item.scan_spec.clone();
                let verdict = item.verdict.clone();
                div()
                    .w_full()
                    .when(index > 0, |d| d.child(divider()))
                    .child(
                        list_row()
                            .id(("home-attention", index))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(live().card_inner)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let found = this.state.lock().ok().and_then(|guard| {
                                    guard
                                        .discovered_items
                                        .iter()
                                        .find(|item| item.scan_spec == spec)
                                        .cloned()
                                });
                                if let Some(found) = found {
                                    open_block_window(this.state.clone(), found, cx);
                                }
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(12.0))
                                    .min_w_0()
                                    .flex_1()
                                    .child(kind_icon_tile(item.kind, 28.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .min_w_0()
                                            .flex_1()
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
                                                            .text_size(px(fs_md()))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(rgb(live().ink))
                                                            .child(item.name.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_shrink_0()
                                                            .text_size(px(fs_sm()))
                                                            .text_color(rgb(live().muted))
                                                            .child(item.version.clone()),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(fs_xs()))
                                                    .text_color(rgb(live().faint))
                                                    .child(item.subline.clone()),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .flex_shrink_0()
                                    .child(verdict_chip(&verdict))
                                    .child(
                                        Icon::new(IconName::ChevronRight)
                                            .xsmall()
                                            .text_color(rgb(live().faint)),
                                    ),
                            ),
                    )
            }))
    }
}
