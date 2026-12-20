//! Pure builders for the home page snapshot: activity buckets, status text,
//! attention rows, greeting, and ecosystem monograms.

use chrono::{DateTime, Local};
use gpui_kit::SharedString;

use antibluff_ipc::{DiscoveredItem, ScanJobResponseDto};

use crate::state::ActiveScanProgress;

use crate::views::activity::{self, Period};
use crate::views::ui::{
    InventorySummary, VerdictCategory, fmt_count, installs_summary, item_category, plural,
    scanning_line, split_batch_item,
};

use super::cache::{CHART_H, HomeAttentionVm, HomeBucketVm};

/// The home page is a summary; the full list lives in Inventory.
const ATTENTION_LIMIT: usize = 8;

/// Computes the pre-scaled activity bar view-models for the chosen period.
pub(super) fn build_buckets(
    period: Period,
    recent_scans: &[ScanJobResponseDto],
    now: DateTime<Local>,
) -> Vec<HomeBucketVm> {
    let raw_buckets = activity::buckets(period, recent_scans, now);
    let max_scans = raw_buckets
        .iter()
        .map(|b| b.scans)
        .max()
        .unwrap_or(0)
        .max(1);

    raw_buckets
        .into_iter()
        .map(|b| {
            let frac = b.scans as f32 / max_scans as f32;
            let total_h = if b.scans == 0 {
                0.0
            } else {
                (frac * CHART_H).max(3.0)
            };
            let blocked_h = if b.blocked == 0 {
                0.0
            } else {
                ((b.blocked as f32 / max_scans as f32) * CHART_H).max(3.0)
            };
            HomeBucketVm {
                label: SharedString::from(b.label),
                tooltip_line1: SharedString::from(format!(
                    "{} · {}",
                    b.full_label,
                    plural(b.scans, "scan", "scans")
                )),
                tooltip_line2: SharedString::from(format!(
                    "{} blocked · {}",
                    b.blocked,
                    plural(b.findings, "finding", "findings")
                )),
                total_h,
                blocked_h,
                is_now: b.is_now,
            }
        })
        .collect()
}

/// Computes the hero card's title and optional subline from the inventory
/// summary and active scan state.
pub(super) fn build_status(
    inventory_settled: bool,
    summary: InventorySummary,
    active_scan: Option<&ActiveScanProgress>,
) -> (SharedString, Option<SharedString>) {
    let scanning = active_scan.is_some();
    // Queue progress stays on the activity card. This card is the full inventory.
    let scanning_name = active_scan.and_then(|scan| {
        let raw = scan
            .current_item
            .as_deref()
            .filter(|item| !item.is_empty())
            .unwrap_or(&scan.target_summary);
        let (_count, name) = split_batch_item(raw);
        (!name.is_empty()).then(|| scanning_line(&scan.trigger_source, &name))
    });

    let status_sentence = if !inventory_settled {
        "Finding your libraries.".to_string()
    } else if summary.blocked > 0 {
        format!(
            "{}.",
            plural(summary.blocked, "item is Blocked", "items are Blocked")
        )
    } else if summary.attention() > 0 {
        format!(
            "{} {} a look.",
            plural(summary.attention(), "item", "items"),
            if summary.attention() == 1 {
                "needs"
            } else {
                "need"
            }
        )
    } else {
        "Your system looks clean.".to_string()
    };

    let (title, detail) = if inventory_settled {
        (
            format!(
                "{} / {}",
                fmt_count(summary.scanned),
                fmt_count(summary.total)
            ),
            if scanning {
                scanning_name
            } else {
                Some(status_sentence)
            },
        )
    } else {
        (status_sentence, None)
    };

    (SharedString::from(title), detail.map(SharedString::from))
}

/// Builds the top attention rows, worst severity first, once the inventory
/// has settled.
pub(super) fn build_attention_rows(
    items: &[DiscoveredItem],
    inventory_settled: bool,
    summary: InventorySummary,
) -> Vec<HomeAttentionVm> {
    // Same set the inventory's "Needs attention" filter shows, worst first.
    let mut attention: Vec<(&DiscoveredItem, VerdictCategory)> = items
        .iter()
        .filter_map(|item| {
            item_category(item)
                .filter(|category| category.needs_attention())
                .map(|category| (item, category))
        })
        .collect();
    attention.sort_by(|(a, ca), (b, cb)| {
        ca.severity_rank()
            .cmp(&cb.severity_rank())
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.version.cmp(&b.version))
    });
    debug_assert_eq!(attention.len(), summary.attention());
    // A partial inventory would list some of the items and promise "View all N"
    // for the wrong N, so the list waits with the rest of the figures.
    if inventory_settled {
        attention
            .into_iter()
            .take(ATTENTION_LIMIT)
            .map(|(item, _)| attention_row(item))
            .collect()
    } else {
        Vec::new()
    }
}

/// Flattens one discovered item into an attention row, summarising every place
/// it is installed into the subline.
fn attention_row(item: &DiscoveredItem) -> HomeAttentionVm {
    let verdict = item.effective_verdict().unwrap_or_default();
    let place_refs: Vec<(&str, &str)> = item
        .locations
        .iter()
        .map(|loc| (loc.source_label.as_str(), loc.path.as_str()))
        .collect();
    let (subline, _) = installs_summary(&item.source_label, &item.location_path, &place_refs);
    HomeAttentionVm {
        scan_spec: SharedString::from(item.scan_spec.clone()),
        kind: item.kind,
        name: SharedString::from(item.name.clone()),
        version: SharedString::from(item.version.clone()),
        subline: SharedString::from(subline),
        verdict: SharedString::from(verdict),
    }
}

/// "Good morning" until noon, "Good afternoon" until six, then "Good evening".
pub(super) fn greeting_for_hour(hour: u32) -> &'static str {
    match hour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
}
