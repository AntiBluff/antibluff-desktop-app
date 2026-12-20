//! Scan-progress copy, batch item parsing, and cost readout formatting.

use crate::views::ui::text::{fmt_count, title_case};

/// Human label for a scan pipeline stage id such as `llm_audit`.
pub fn stage_label(stage: &str) -> String {
    match stage {
        "queued" => "Queued".to_string(),
        "fetching" => "Fetching".to_string(),
        "version_check" => "Checking versions".to_string(),
        "static_analysis" => "Static analysis".to_string(),
        "entrypoint_audit" => "Auditing entry points".to_string(),
        "llm_audit" => "AI review".to_string(),
        "folder_scan" => "Scanning folder".to_string(),
        "completed" => "Done".to_string(),
        "failed" => "Failed".to_string(),
        other => title_case(&other.replace('_', " ")),
    }
}

/// Batch scans store the live item as `761/14989 · package`.
/// Returns `(position, total, package name)`.
pub fn parse_batch_item(raw: &str) -> Option<(usize, usize, &str)> {
    let (count, name) = raw.split_once(" · ")?;
    let (done, total) = count.split_once('/')?;
    let done = done.parse::<usize>().ok()?;
    let total = total.parse::<usize>().ok()?;
    if total == 0 {
        return None;
    }
    Some((done, total, name))
}

/// Batch scans store the live item as `761/14989 · package`. Split that into
/// a formatted count (`761 / 14,989`) and the package name.
pub fn split_batch_item(raw: &str) -> (Option<String>, String) {
    match parse_batch_item(raw) {
        Some((done, total, name)) => (
            Some(format!("{} / {}", fmt_count(done), fmt_count(total))),
            name.to_string(),
        ),
        None => (None, raw.to_string()),
    }
}

/// The `N / M` counter on the activity card.
pub fn batch_count_label(count: String, _trigger_source: &str) -> String {
    count
}

/// Line under the home headline while `name` is being scanned.
pub fn scanning_line(_trigger_source: &str, name: &str) -> String {
    format!("Scanning {name}")
}

/// The ledger's estimated cost as a figure and a few words saying what it was
/// priced at: your prices when set; the tracked pricepertoken.com snapshot
/// (marked `≈` under "Tracked prices") otherwise; the built-in list catalog
/// when the feed does not know the model; and honesty markers for spend that
/// was local (free) or has no price at all. One wording everywhere a cost
/// figure appears.
pub fn cost_readout(cost: &crate::usage_db::CostEstimate) -> (String, &'static str) {
    if cost.dollars > 0.0 {
        if cost.at_live_prices {
            (format!("≈ ${:.2}", cost.dollars), "Tracked prices")
        } else if cost.at_catalog_prices {
            (format!("≈ ${:.2}", cost.dollars), "List prices")
        } else if cost.unpriced {
            (format!("${:.2}", cost.dollars), "Partly unpriced")
        } else {
            (format!("${:.2}", cost.dollars), "Your prices")
        }
    } else if cost.unpriced {
        ("—".to_string(), "No price set")
    } else if cost.local_free {
        ("—".to_string(), "Local · free")
    } else {
        ("—".to_string(), "No spend yet")
    }
}
