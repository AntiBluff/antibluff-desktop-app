//! The home page's cached snapshot: greeting, status sentence, activity
//! buckets, and the needs-attention rows.

use chrono::{Local, Timelike as _};
use gpui_kit::SharedString;

use crate::usage_db::CostEstimate;
use crate::views::activity::Period;
use crate::views::ui::InventorySummary;

use super::snapshot::{build_attention_rows, build_buckets, build_status, greeting_for_hour};

/// Pixel height of a full-height activity bar.
pub(super) const CHART_H: f32 = 88.0;
/// Shown in place of an inventory figure until the first full disk walk has finished.
pub(super) const PENDING_FIGURE: &str = "—";
/// Sentence shown beside [`PENDING_FIGURE`] while that walk runs.
pub(super) const PENDING_CAPTION: &str = "Finding your libraries…";

/// Rebuild key for the home snapshot: the state's change counter and the chart period.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct HomeCacheKey {
    pub stamp_seq: u64,
    pub period: Period,
}

/// One activity bar: label, tooltip lines, and pre-computed pixel heights.
#[derive(Clone)]
pub(crate) struct HomeBucketVm {
    pub label: SharedString,
    pub tooltip_line1: SharedString,
    pub tooltip_line2: SharedString,
    pub total_h: f32,
    pub blocked_h: f32,
    pub is_now: bool,
}

/// One row of the "Needs attention" card.
#[derive(Clone)]
pub(crate) struct HomeAttentionVm {
    pub scan_spec: SharedString,
    pub kind: antibluff_ipc::DiscoveredKind,
    pub name: SharedString,
    pub version: SharedString,
    pub subline: SharedString,
    pub verdict: SharedString,
}

/// The home page's render snapshot, rebuilt only when the key changes.
#[derive(Clone)]
pub(crate) struct HomeViewCache {
    pub key: HomeCacheKey,
    /// Whether the audit models (Jev / generative LLM) are configured in settings.
    pub stage4_models: bool,
    pub greeting_line: SharedString,
    /// True while a scan is running. The headline stays the full inventory;
    /// the line under it names the package currently being scanned.
    pub scanning: bool,
    /// Largest line in the card: scanned / total once the inventory is complete.
    pub status_title: SharedString,
    /// Sentence under the title, or the line naming the package currently being scanned.
    pub status_detail: Option<SharedString>,
    /// False while the first full disk walk is still running. `summary` then covers
    /// only the quick startup pass, so inventory figures are replaced by placeholders.
    pub inventory_settled: bool,
    /// Every number on the page comes from this one summary of the inventory.
    pub summary: InventorySummary,
    /// What the recorded audits are estimated to have cost, at the current
    /// prices. From the usage ledger, so it is real even before the first
    /// disk walk settles.
    pub spend: CostEstimate,
    pub buckets: Vec<HomeBucketVm>,
    pub attention_rows: Vec<HomeAttentionVm>,
}

impl super::super::AntiBluffMainWindow {
    /// Rebuilds [`HomeViewCache`] under the state lock unless the cached key
    /// still matches the current stamp and chart period.
    pub(super) fn ensure_home_cache(&mut self) {
        let probe_key = HomeCacheKey {
            stamp_seq: self.stamp_seq,
            period: self.chart_period,
        };
        if self
            .home_cache
            .as_ref()
            .is_some_and(|cache| cache.key == probe_key)
        {
            return;
        }

        let cache = {
            let g = self.state.lock().unwrap_or_else(|err| err.into_inner());
            let stage4_models =
                g.config.jev_settings.is_configured() || g.config.llm_settings.is_configured();
            let inventory_settled = g.inventory_settled;
            let summary = InventorySummary::of(&g.discovered_items);
            let spend = g.usage_totals.estimated_cost_detailed(
                &g.config.jev_settings,
                &g.config.llm_settings,
                g.live_prices.as_ref(),
            );

            let now = Local::now();
            let greeting_line = SharedString::from(greeting_for_hour(now.hour()));
            let buckets = build_buckets(self.chart_period, &g.recent_scans, now);
            let scanning = g.active_scan.is_some();
            let (status_title, status_detail) =
                build_status(inventory_settled, summary, g.active_scan.as_ref());
            let attention_rows =
                build_attention_rows(&g.discovered_items, inventory_settled, summary);

            HomeViewCache {
                key: probe_key,
                stage4_models,
                greeting_line,
                scanning,
                status_title,
                status_detail,
                inventory_settled,
                summary,
                spend,
                buckets,
                attention_rows,
            }
        };

        self.home_cache = Some(cache);
    }
}
