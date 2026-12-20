//! The home page's top row: the coverage hero card beside the activity card.

use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, IntoElement, ParentElement as _, SharedString, Styled as _, div,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::views::ui::{
    CARD_PAD, FONT_MONO, fs_base, fs_lg, fs_xs, Level, SECTION_GAP, card, card_flush, card_header,
    card_title, divider, heading, live, ring_gauge, status_chip,
};

use super::cache::PENDING_FIGURE;
use super::cards::legend;

/// Inputs for rendering the home hero card.
pub(super) struct HeroCardProps {
    pub settled: bool,
    pub coverage_pct: u32,
    pub status_title: SharedString,
    pub hero_detail: SharedString,
    pub shield_on: bool,
    pub stage4_models: bool,
}

/// Minimum content width that fits the coverage hero and activity chart side by side.
const HERO_SIDE_BY_SIDE_W: f32 = 780.0;

/// Renders the coverage hero card and the activity chart card side by side, or
/// stacked when the content column is narrow.
pub(super) fn render_hero_row(
    hero: HeroCardProps,
    chart_el: AnyElement,
    content_w: f32,
) -> impl IntoElement {
    let coverage_level = Level::from_health(hero.coverage_pct);
    let stacked = content_w < HERO_SIDE_BY_SIDE_W;
    div()
        .flex()
        .when(stacked, |row| row.flex_col())
        .when(!stacked, |row| row.flex_row())
        .gap(px(SECTION_GAP))
        .w_full()
        .child(
            card()
                .when(!stacked, |c| c.flex_1())
                .when(stacked, |c| c.w_full())
                .min_w_0()
                .flex_row()
                .items_center()
                .gap(px(24.0))
                .p(px(22.0))
                .child(if hero.settled {
                    ring_gauge(
                        hero.coverage_pct,
                        coverage_level.color(),
                        112.0,
                        format!("{}%", hero.coverage_pct),
                        "covered",
                    )
                } else {
                    ring_gauge(0, live().faint, 112.0, PENDING_FIGURE, "finding")
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .min_w_0()
                        .flex_1()
                        .child(
                            heading(hero.status_title)
                                .truncate()
                                .text_size(px(fs_lg()))
                                .line_height(px(24.0)),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(fs_base()))
                                .text_color(rgb(live().muted))
                                .child(hero.hero_detail),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap(px(8.0))
                                .pt(px(6.0))
                                .child(status_chip(
                                    if hero.shield_on {
                                        live().green
                                    } else {
                                        live().faint
                                    },
                                    if hero.shield_on {
                                        "Shield live"
                                    } else {
                                        "Shield paused"
                                    },
                                ))
                                .child(status_chip(
                                    if hero.stage4_models {
                                        live().green
                                    } else {
                                        live().muted
                                    },
                                    if hero.stage4_models {
                                        "Audit models on"
                                    } else {
                                        "Offline engine"
                                    },
                                )),
                        ),
                ),
        )
        .child(
            card_flush()
                .when(!stacked, |c| c.flex_1())
                .when(stacked, |c| c.w_full())
                .min_w_0()
                .child(
                    card_header()
                        .child(card_title(IconName::Activity, "Activity"))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(14.0))
                                .font_family(FONT_MONO)
                                .text_size(px(fs_xs()))
                                .text_color(rgb(live().muted))
                                .child(legend(live().ink_soft, "SCANS"))
                                .child(legend(live().signal, "BLOCKED")),
                        ),
                )
                .child(divider())
                .child(div().w_full().px(px(CARD_PAD)).pb(px(14.0)).child(chart_el)),
        )
}
