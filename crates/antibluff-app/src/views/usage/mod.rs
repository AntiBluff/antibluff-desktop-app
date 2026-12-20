//! The Settings page's Usage section: what the audits have cost, drawn from the
//! usage ledger.
//!
//! The page carries figures, not prose: a label, a number, and at most a few
//! words under it. Totals come from [`crate::usage_db::UsageTotals`]; the
//! charts lay the ledger's per-day history on a window of
//! [`crate::usage_db::HISTORY_DAYS`] days ending today. Money is never stored: the cost is the recorded tokens
//! at your prices when set, else at the tracked pricepertoken.com snapshot,
//! else at the built-in list-price catalog — [`crate::usage_db::CostEstimate`]
//! says which.

mod blocks;
mod charts;
mod data;

use super::{AntiBluffMainWindow, ui::*};
use crate::usage_db::{CostEstimate, UsageHistory, UsageRow, UsageTotals};
use blocks::{last_audit_row, stat_tile, token_block};
use charts::{
    CHART_H, DayChartSpec, LEAD_CHART_H, block, block_title, chart_row, day_chart, in_window_aside,
    split_block,
};
use chrono::Local;
use data::{DayVm, day_window, fmt_duration, fmt_tokens, verdict_mix};
use gpui_kit::{Div, ParentElement as _, Styled as _, div};

/// Minimum Settings pane width for 4 summary tiles in one row.
const SUMMARY_FOUR_UP_W: f32 = 680.0;
/// Minimum Settings pane width for placing a split block beside a bar chart.
const CHART_SIDE_BY_SIDE_W: f32 = 640.0;

impl AntiBluffMainWindow {
    /// The Usage section: all-time figures, the per-day charts with their
    /// splits, and the last audit that spent anything.
    pub(crate) fn render_usage_section(&self) -> Div {
        let pane_w = self.rail_content_width(Pane::SettingsRail);
        let summary_two_up = pane_w < SUMMARY_FOUR_UP_W;
        let stack_charts = pane_w < CHART_SIDE_BY_SIDE_W;
        let (totals, last, history, cost): (
            UsageTotals,
            Option<UsageRow>,
            UsageHistory,
            CostEstimate,
        ) = {
            let guard = self.state.lock().unwrap_or_else(|err| err.into_inner());
            (
                guard.usage_totals.clone(),
                guard.last_spending_scan.clone(),
                guard.usage_history.clone(),
                guard.usage_totals.estimated_cost_detailed(
                    &guard.config.jev_settings,
                    &guard.config.llm_settings,
                    guard.live_prices.as_ref(),
                ),
            )
        };
        let days = day_window(&history.days, Local::now().date_naive());

        let fresh = totals.scans.saturating_sub(totals.cache_hits);
        let requests = totals.jev_requests + totals.llm_requests;
        let tokens = totals.jev_input_tokens
            + totals.jev_output_tokens
            + totals.llm_input_tokens
            + totals.llm_output_tokens;
        let audits_in_window: u64 = days.iter().map(|day| day.day.scans).sum();
        let cpu_in_window: u64 = days.iter().map(|day| day.day.cpu_ms).sum();
        let (cost_value, cost_caption) = cost_readout(&cost);

        let audits_tile = stat_tile(
            "Audits",
            fmt_count(totals.scans as usize),
            format!("{} cached", fmt_count(totals.cache_hits as usize)),
            live().ink,
            false,
        );
        let tokens_tile = stat_tile(
            "Model tokens",
            fmt_tokens(tokens),
            plural(requests as usize, "request", "requests"),
            live().ink,
            summary_two_up,
        );
        let cpu_tile = stat_tile(
            "Engine CPU",
            fmt_duration(totals.cpu_ms),
            match totals.cpu_ms.checked_div(fresh) {
                Some(per_audit) => format!("{} / audit", fmt_duration(per_audit)),
                // No fresh audits yet: no average to show.
                None => "—".to_string(),
            },
            live().ink,
            false,
        );
        // The cost is the section's headline figure, so it alone
        // carries the brand signal colour.
        let cost_tile = stat_tile(
            "Estimated cost",
            cost_value,
            cost_caption,
            live().signal,
            true,
        );
        let summary_strip = if summary_two_up {
            div()
                .flex()
                .flex_col()
                .w_full()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .w_full()
                        .child(audits_tile)
                        .child(tokens_tile),
                )
                .child(divider())
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .w_full()
                        .child(cpu_tile)
                        .child(cost_tile),
                )
        } else {
            div()
                .flex()
                .flex_row()
                .w_full()
                .child(audits_tile)
                .child(tokens_tile)
                .child(cpu_tile)
                .child(cost_tile)
        };

        pane_group()
            .child(
                band_header()
                    .child(card_title(IconName::Activity, "Audit usage"))
                    .child(label("All time")),
            )
            .child(divider())
            // ── Summary ───────────────────────────────────────────────────
            .child(summary_strip)
            .child(divider())
            // ── Audits per day ────────────────────────────────────────────
            .child(
                block()
                    .child(block_title(
                        "Audits per day",
                        in_window_aside(&fmt_count(audits_in_window as usize)),
                    ))
                    .child(day_chart(
                        DayChartSpec {
                            id: "usage-audits",
                            name: "Audits",
                            color: live().accent,
                            height: LEAD_CHART_H,
                        },
                        &days,
                        |day: &DayVm| day.day.scans as f64,
                        |day: &DayVm| {
                            format!(
                                "{} · {} cached",
                                fmt_count(day.day.scans as usize),
                                fmt_count(day.day.cache_hits as usize)
                            )
                        },
                        |value| fmt_count(value.round() as usize),
                    )),
            )
            .child(divider())
            // ── Engine CPU beside the verdict mix ─────────────────────────
            .child(chart_row(
                block()
                    .child(block_title(
                        "Engine CPU per day",
                        in_window_aside(&fmt_duration(cpu_in_window)),
                    ))
                    .child(day_chart(
                        DayChartSpec {
                            id: "usage-cpu",
                            name: "CPU",
                            color: live().muted,
                            height: CHART_H,
                        },
                        &days,
                        |day: &DayVm| day.day.cpu_ms as f64,
                        |day: &DayVm| fmt_duration(day.day.cpu_ms),
                        |value| fmt_duration(value.round() as u64),
                    )),
                split_block(
                    "Verdicts",
                    &verdict_mix(&history.verdicts),
                    |count| fmt_count(count as usize),
                    stack_charts,
                ),
                stack_charts,
            ))
            .child(divider())
            // ── Model tokens beside the model split ───────────────────────
            .child(token_block(&totals, &days, stack_charts))
            .child(divider())
            // ── Last audit ────────────────────────────────────────────────
            .child(last_audit_row(last.as_ref()))
    }
}
