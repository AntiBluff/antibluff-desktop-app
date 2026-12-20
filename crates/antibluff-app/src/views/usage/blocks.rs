//! Summary stat tiles, the model-tokens block, and the last-audit footer row
//! for the Usage section.

use super::charts::{
    CHART_H, DayChartSpec, block, block_title, chart_row, day_chart, in_window_aside, split_block,
};
use super::data::{DayVm, fmt_duration, fmt_tokens};
use crate::usage_db::{UsageRow, UsageTotals};
use crate::views::ui::*;
use gpui_kit::{
    Div, ParentElement as _, SharedString, Styled as _, div, prelude::FluentBuilder as _, px, rgb,
};

/// One figure of the summary strip: label, figure, and a few words under it.
/// `figure_color` is the ink for ordinary stats and the brand signal for the
/// one figure the page is about: the estimated cost.
pub(super) fn stat_tile(
    title: &'static str,
    value: impl Into<SharedString>,
    caption: impl Into<SharedString>,
    figure_color: u32,
    last: bool,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .flex_1()
        .min_w_0()
        .px(px(CARD_PAD))
        .py(px(16.0))
        .when(!last, |tile| {
            tile.border_r_1().border_color(rgb(live().hairline))
        })
        .child(label(title))
        .child(
            figure(value)
                .truncate()
                .text_size(px(fs_title()))
                .line_height(px(28.0))
                .text_color(rgb(figure_color)),
        )
        .child(muted(caption).truncate())
}

/// Tokens per day, with each model's share beside it. With no model request
/// on record it is one line, not an empty chart.
pub(super) fn token_block(totals: &UsageTotals, days: &[DayVm], stacked: bool) -> Div {
    let jev = totals.jev_input_tokens + totals.jev_output_tokens;
    let llm = totals.llm_input_tokens + totals.llm_output_tokens;
    if totals.jev_requests + totals.llm_requests == 0 && jev + llm == 0 {
        return block()
            .child(block_title("Model tokens", ""))
            .child(muted("No model requests yet"));
    }
    let in_window: u64 = days
        .iter()
        .map(|day| day.day.input_tokens + day.day.output_tokens)
        .sum();
    chart_row(
        block()
            .child(block_title(
                "Model tokens per day",
                in_window_aside(&fmt_tokens(in_window)),
            ))
            .child(day_chart(
                DayChartSpec {
                    id: "usage-tokens",
                    name: "Tokens",
                    color: live().signal,
                    height: CHART_H,
                },
                days,
                |day: &DayVm| (day.day.input_tokens + day.day.output_tokens) as f64,
                |day: &DayVm| {
                    format!(
                        "{} in / {} out",
                        fmt_tokens(day.day.input_tokens),
                        fmt_tokens(day.day.output_tokens)
                    )
                },
                |value| fmt_tokens(value.round() as u64),
            )),
        split_block(
            "By model",
            &[
                ("Jev", live().signal, jev),
                ("Generative LLM", live().muted, llm),
            ],
            fmt_tokens,
            stacked,
        ),
        stacked,
    )
}

/// The last audit that spent anything, on one line: package, verdict, time.
pub(super) fn last_audit_row(last: Option<&UsageRow>) -> Div {
    let row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .w_full()
        .px(px(CARD_PAD))
        .py(px(12.0))
        .child(
            label("Last audit")
                .flex_shrink_0()
                .text_color(rgb(live().ink_soft)),
        );
    let Some(last) = last else {
        return row.child(muted("None yet"));
    };
    row.child(
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(fs_base()))
            .text_color(rgb(live().ink))
            .child(format!("{}@{}", last.resolved_name, last.resolved_version)),
    )
    .child(verdict_chip(&last.verdict))
    .child(
        muted(format!(
            "{} · {} CPU",
            fmt_duration(last.wall_ms),
            fmt_duration(last.cpu_ms)
        ))
        .flex_shrink_0(),
    )
}
