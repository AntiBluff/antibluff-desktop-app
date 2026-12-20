//! Per-day bar chart and split-bar layout primitives for the Usage section.

use super::data::DayVm;
use crate::usage_db::HISTORY_DAYS;
use crate::views::ui::*;
use gpui_kit::component::chart::BarChart;
use gpui_kit::{
    Div, Hsla, ParentElement as _, SharedString, Styled as _, div, linear_color_stop,
    prelude::FluentBuilder as _, px, rgb,
};

/// Height of the audits chart, the section's lead.
pub(super) const LEAD_CHART_H: f32 = 168.0;
/// Height of the charts under it.
pub(super) const CHART_H: f32 = 132.0;
/// Width of a split beside its chart.
pub(super) const SPLIT_W: f32 = 264.0;

/// The fixed identity of a per-day bar chart: its element id, accessible name,
/// bar color, and height. The data and the reading rules are separate
/// [`day_chart`] arguments.
pub(super) struct DayChartSpec {
    /// Stable element id for the chart's interactive area.
    pub id: &'static str,
    /// Accessible name announced to screen readers.
    pub name: &'static str,
    /// Bar color, from the live palette.
    pub color: u32,
    /// Chart height in px.
    pub height: f32,
}

/// A per-day bar chart. Bars fade up from the baseline in `color`; the hover
/// tooltip names the day and reads `readout`. `tick` words the value axis; the
/// baseline tick is left blank, since its label would sit on the first day's.
pub(super) fn day_chart(
    spec: DayChartSpec,
    days: &[DayVm],
    value: fn(&DayVm) -> f64,
    readout: fn(&DayVm) -> String,
    tick: fn(f64) -> String,
) -> Div {
    let tip: Hsla = rgb(spec.color).into();
    div().w_full().h(px(spec.height)).child(
        BarChart::new(days.to_vec())
            .id(spec.id)
            .name(spec.name)
            .band(|day: &DayVm| day.label.clone())
            .value(value)
            .fill_gradient(move |_, _, _| {
                [
                    linear_color_stop(tip.opacity(0.28), 0.0),
                    linear_color_stop(tip, 1.0),
                ]
            })
            .padding_inner(0.36)
            .band_tick_count(7)
            .value_axis(true)
            .value_tick_count(3)
            .value_tick_format(move |value| {
                if value > 0.0 {
                    tick(value)
                } else {
                    String::new()
                }
            })
            .tooltip_title(|day: &DayVm| day.title.clone())
            .tooltip_value(move |day: &DayVm, _| readout(day).into()),
    )
}

/// Caps title of a block, with a quiet readout on the right.
pub(super) fn block_title(title: &'static str, aside: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .w_full()
        .child(label(title).text_color(rgb(live().ink_soft)))
        .child(
            div()
                .truncate()
                .text_size(px(fs_xs()))
                .text_color(rgb(live().muted))
                .child(aside.into()),
        )
}

/// A padded block inside the pane: title row, then its content.
pub(super) fn block() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .min_w_0()
        .px(px(CARD_PAD))
        .py(px(16.0))
}

/// A per-day chart with the split of the same subject beside it, or stacked
/// vertically when the pane is narrow.
pub(super) fn chart_row(chart: Div, split: Div, stacked: bool) -> Div {
    if stacked {
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(chart.w_full())
            .child(divider())
            .child(split)
    } else {
        div()
            .flex()
            .flex_row()
            .w_full()
            .child(
                chart
                    .flex_1()
                    .border_r_1()
                    .border_color(rgb(live().hairline)),
            )
            .child(split)
    }
}

/// A whole split into named parts over the entire ledger: one bar, then a row
/// per part that has any — name, amount, share.
pub(super) fn split_block(
    title: &'static str,
    parts: &[(&'static str, u32, u64)],
    amount: fn(u64) -> String,
    full_width: bool,
) -> Div {
    let total: u64 = parts.iter().map(|(_, _, value)| value).sum();
    let bar: Vec<(usize, u32)> = parts
        .iter()
        .map(|(_, color, value)| (*value as usize, *color))
        .collect();
    block()
        .when(full_width, |b| b.w_full())
        .when(!full_width, |b| b.w(px(SPLIT_W)).flex_shrink_0())
        .child(block_title(title, "All time"))
        .child(stacked_bar(&bar, 10.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .when(total == 0, |rows| rows.child(muted("No data yet")))
                .children(parts.iter().filter(|(_, _, value)| *value > 0).map(
                    |(name, color, value)| {
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(fs_sm()))
                            .child(dot(*color))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(rgb(live().ink_soft))
                                    .child(*name),
                            )
                            .child(div().text_color(rgb(live().ink)).child(amount(*value)))
                            .child(
                                div()
                                    .w(px(36.0))
                                    .text_right()
                                    .text_color(rgb(live().muted))
                                    .child(format!(
                                        "{}%",
                                        share_pct(*value as usize, total as usize)
                                    )),
                            )
                    },
                )),
        )
}

/// A chart's total over its window: `412 · 30 days`.
pub(super) fn in_window_aside(total: &str) -> String {
    format!("{total} · {HISTORY_DAYS} days")
}
