//! The home page: greeting, the hero ring beside the activity chart, stat
//! cards, and the attention list.

use chrono::Local;
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{Context, IntoElement, ParentElement as _, SharedString, Styled as _, div, px};

use crate::state::spawn_discover_environment;
use crate::views::ui::{
    BTN_GAP, Button, Level, SECTION_GAP, fmt_count, page_header, plural, share_pct,
};

use super::super::ActiveTab;
use super::super::activity::Period;
use super::super::inventory::InventoryStatusFilter;
use super::cache::PENDING_CAPTION;
use super::cards::{attention_card, pending_card, spend_card, stat_card};
use super::hero::{HeroCardProps, render_hero_row};
use super::scan::start_home_scan;

impl super::super::AntiBluffMainWindow {
    /// Renders the whole Home tab from the cached snapshot, pinning the chart to
    /// the month period.
    pub(crate) fn render_home(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        self.chart_period = Period::Month;
        self.ensure_home_cache();
        // `ensure_home_cache` above always leaves a cache in place; a `None` here
        // would be a bug in that method, not a condition to handle.
        let cache = self
            .home_cache
            .as_ref()
            .expect("ensure_home_cache populated the cache");
        let stage4_models = cache.stage4_models;
        let greeting_line = cache.greeting_line.clone();
        let scanning = cache.scanning;
        let status_title = cache.status_title.clone();
        let status_detail = cache.status_detail.clone();
        let settled = cache.inventory_settled;
        let summary = cache.summary;
        // Zero until the inventory is complete: a partial total would be wrong, not low.
        let attention_total = if settled { summary.attention() } else { 0 };
        let attention_rows = cache.attention_rows.clone();
        let shield_on = self
            .state
            .lock()
            .map(|g| g.config.cli_shims_enabled || g.config.browser_ext_guard_enabled)
            .unwrap_or(false);

        let chart_el = self
            .render_activity_chart(&cache.buckets, cx)
            .into_any_element();

        // The ring is always the share of the full inventory that has a verdict.
        // A running scan does not replace it with that scan's own queue.
        let coverage_pct = summary.coverage_pct();
        let unscanned_pct = share_pct(summary.unscanned(), summary.total);
        let spend = cache.spend;

        let hero_detail: SharedString = match (scanning, status_detail) {
            (true, Some(detail)) => detail,
            (true, None) => "Scanning your libraries".into(),
            (false, _) if !settled => PENDING_CAPTION.into(),
            (false, Some(detail)) => detail,
            (false, None) => format!(
                "{} of {} items scanned",
                fmt_count(summary.scanned),
                fmt_count(summary.total)
            )
            .into(),
        };

        let subtitle = format!(
            "{} · {}",
            Local::now().format("%A, %-d %B"),
            if !settled {
                "finding your libraries".to_string()
            } else if attention_total == 0 {
                "nothing needs your attention".to_string()
            } else {
                plural(attention_total, "item needs a look", "items need a look")
            }
        );

        div()
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .w_full()
            // ── Header ────────────────────────────────────────────────────
            .child(
                page_header(greeting_line, Some(subtitle.into())).child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(BTN_GAP))
                        .flex_shrink_0()
                        .child(
                            Button::new("home-discover")
                                .label("Find libraries")
                                .icon(Icon::new(IconName::RefreshCw))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    spawn_discover_environment(this.state.clone(), true);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("home-scan")
                                .primary()
                                .label(if scanning {
                                    "Scanning…"
                                } else {
                                    "Scan libraries"
                                })
                                .icon(Icon::new(IconName::FileScan))
                                .disabled(scanning || (settled && summary.total == 0))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    start_home_scan(this, window, cx)
                                })),
                        ),
                ),
            )
            // ── Hero + Activity, side by side (stacked when narrow) ───────
            .child(render_hero_row(
                HeroCardProps {
                    settled,
                    coverage_pct,
                    status_title,
                    hero_detail,
                    shield_on,
                    stage4_models,
                },
                chart_el,
                self.content_width(),
            ))
            // ── Stats ─────────────────────────────────────────────────────
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(SECTION_GAP))
                    .w_full()
                    // The spend tile is real in every state: it comes from the
                    // usage ledger, not from the still-settling inventory.
                    .child(if settled {
                        attention_card(&summary).into_any_element()
                    } else {
                        pending_card("Needs attention").into_any_element()
                    })
                    .child(spend_card(&spend))
                    .child(if settled {
                        stat_card(
                            "Unscanned",
                            fmt_count(summary.unscanned()),
                            format!("{unscanned_pct}% of all items"),
                            unscanned_pct,
                            Level::from_pressure(unscanned_pct),
                        )
                        .into_any_element()
                    } else {
                        pending_card("Unscanned").into_any_element()
                    }),
            )
            .child(self.render_attention(settled, attention_total, &attention_rows, cx))
    }
}

/// Inventory filtered to the same set the home page counted as needing attention.
/// With nothing to show, the unfiltered list is less confusing than an empty one.
pub(super) fn open_attention(
    this: &mut super::super::AntiBluffMainWindow,
    cx: &mut Context<super::super::AntiBluffMainWindow>,
) {
    let any = this
        .home_cache
        .as_ref()
        .is_some_and(|cache| cache.inventory_settled && cache.summary.attention() > 0);
    let filter = if any {
        InventoryStatusFilter::Attention
    } else {
        InventoryStatusFilter::All
    };
    open_inventory_with(this, filter, cx);
}

/// Opens the Inventory tab preset with a status filter, resetting page and
/// scroll before the switch.
fn open_inventory_with(
    this: &mut super::super::AntiBluffMainWindow,
    status: InventoryStatusFilter,
    cx: &mut Context<super::super::AntiBluffMainWindow>,
) {
    this.inventory_status = status;
    this.inventory_location = None;
    this.inventory_page = 0;
    this.reset_inventory_scroll();
    this.persist_view();
    this.go_to(ActiveTab::Inventory, cx);
}
