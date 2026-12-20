//! The stat cards under the hero: the attention breakdown with Clean in it,
//! the estimated spend from the usage ledger, unscanned, and the placeholders
//! shown while the inventory is still loading.

use gpui_kit::{Div, ParentElement as _, Styled as _, div, px, rgb};

use crate::usage_db::CostEstimate;
use crate::views::ui::{
    InventorySummary, Level, card, cost_readout, count_legend, figure_caption, figure_row,
    fmt_count, label, live, progress_line, stacked_line,
};

use super::cache::{PENDING_CAPTION, PENDING_FIGURE};

/// One colour dot and label pair in the activity chart's legend.
pub(super) fn legend(color: u32, label: &'static str) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .child(div().size(px(6.0)).bg(rgb(color)))
        .child(label)
}

/// "Needs attention": the Blocked + Suspicious total the header and the
/// attention list also use, broken down by verdict in the verdicts' colours —
/// Clean included, so the split reads as a share of the inventory and not
/// just the worst two counts — over a line showing the same split. The
/// legends wrap rather than overflow when the card is narrow.
pub(super) fn attention_card(summary: &InventorySummary) -> Div {
    // The verdicts' colours, straight from verdict_meta's semantics: blocked
    // in the hazard yellow, suspicious in caution red, clean in all-clear
    // green.
    let (signal, red, green) = (live().signal, live().red, live().green);
    let attention = summary.attention();
    card()
        .flex_1()
        .min_w_0()
        .gap(px(10.0))
        .child(label("Needs attention"))
        .child(figure_row(
            fmt_count(attention),
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(12.0))
                .child(count_legend(
                    signal,
                    format!("{} blocked", fmt_count(summary.blocked)),
                ))
                .child(count_legend(
                    red,
                    format!("{} suspicious", fmt_count(summary.suspicious)),
                ))
                .child(count_legend(
                    green,
                    format!("{} clean", fmt_count(summary.clean)),
                )),
        ))
        .child(stacked_line(&[
            (summary.blocked, signal),
            (summary.suspicious, red),
            (summary.clean, green),
        ]))
}

/// What the recorded audits are estimated to have cost: the ledger's figure
/// with the pricing basis under it. No bar — dollars have no share of a
/// whole to show, so the figure is the whole card.
pub(super) fn spend_card(spend: &CostEstimate) -> Div {
    let (value, caption) = cost_readout(spend);
    card()
        .flex_1()
        .min_w_0()
        .gap(px(10.0))
        .child(label("Estimated spend"))
        .child(figure_row(value, figure_caption(caption)))
}

/// Label, figure, caption, and a progress line coloured by level.
pub(super) fn stat_card(
    title: &'static str,
    value: String,
    caption: String,
    percent: u32,
    level: Level,
) -> Div {
    card()
        .flex_1()
        .min_w_0()
        .gap(px(10.0))
        .child(label(title))
        .child(figure_row(value, figure_caption(caption)))
        .child(progress_line(percent, level.color()))
}

/// Same shape as [`stat_card`] and [`attention_card`], with no figure: the inventory
/// is still being discovered, so any number here would be wrong rather than low.
pub(super) fn pending_card(title: &'static str) -> Div {
    card()
        .flex_1()
        .min_w_0()
        .gap(px(10.0))
        .child(label(title))
        .child(figure_row(PENDING_FIGURE, figure_caption(PENDING_CAPTION)))
        .child(progress_line(0, live().faint))
}
