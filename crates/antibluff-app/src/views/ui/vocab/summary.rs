//! Inventory counting, finding counts, and share percentages.
//!
//! Every page derives its words and numbers from the functions here,
//! so one word always means one thing:
//!
//!   Blocked          item whose effective verdict is MALICIOUS_OR_CRITICAL
//!   Suspicious       item whose effective verdict is SUSPICIOUS
//!   Needs attention  Blocked or Suspicious
//!   Low risk         item whose effective verdict is LOW_RISK
//!   Clean            CLEAN, or MARKED_SAFE by the user
//!   Scanned          item in one of the five states above
//!   Failed           item whose last scan ended without a report (SCAN_FAILED)
//!   Unscanned        total − scanned (failed items are unscanned)
//!   Not scanned      the inventory Status filter over the Unscanned set: rows
//!                    whose chip reads Not scanned or Scan failed
//!   Finding          one issue a scan reported; an "open" finding is a finding
//!                    on an item that is not Clean
//!
//! Pages never count from the scan-job history or the interception log, which
//! are capped and only describe recent jobs.

use super::verdict::VerdictCategory;

/// Findings from the item's scan.
pub fn item_findings(
    item: &antibluff_ipc::DiscoveredItem,
) -> impl Iterator<Item = &antibluff_ipc::FindingDto> {
    item.findings.iter()
}

/// Category of an item's effective verdict. `None` for unscanned and failed items.
pub fn item_category(item: &antibluff_ipc::DiscoveredItem) -> Option<VerdictCategory> {
    item.effective_verdict()
        .as_deref()
        .and_then(VerdictCategory::from_verdict)
}

/// Findings that still count against an item. A Clean or marked-safe item has none.
pub fn open_findings(item: &antibluff_ipc::DiscoveredItem) -> usize {
    match item_category(item) {
        Some(VerdictCategory::Clean) | None => 0,
        Some(_) => item_findings(item).count(),
    }
}

/// Counts over the inventory. Built once per render by every page that shows numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InventorySummary {
    pub total: usize,
    pub scanned: usize,
    pub failed: usize,
    pub clean: usize,
    pub low_risk: usize,
    pub suspicious: usize,
    pub blocked: usize,
    /// Open findings across all items.
    pub findings: usize,
    /// Items with at least one open finding.
    pub items_with_findings: usize,
}

impl InventorySummary {
    /// Tally a slice of inventory items by effective verdict; failed scans
    /// land in `failed` and stay unscanned.
    pub fn of(items: &[antibluff_ipc::DiscoveredItem]) -> Self {
        let mut s = Self {
            total: items.len(),
            ..Self::default()
        };
        for item in items {
            match item_category(item) {
                Some(VerdictCategory::Clean) => s.clean += 1,
                Some(VerdictCategory::LowRisk) => s.low_risk += 1,
                Some(VerdictCategory::Suspicious) => s.suspicious += 1,
                Some(VerdictCategory::Blocked) => s.blocked += 1,
                None => {
                    if item.effective_verdict().as_deref()
                        == Some(antibluff_ipc::SCAN_FAILED_VERDICT)
                    {
                        s.failed += 1;
                    }
                    continue;
                }
            }
            s.scanned += 1;
            let open = open_findings(item);
            if open > 0 {
                s.findings += open;
                s.items_with_findings += 1;
            }
        }
        s
    }

    /// Blocked + Suspicious.
    pub fn attention(&self) -> usize {
        self.blocked + self.suspicious
    }

    /// Items with no verdict yet, failed scans included.
    pub fn unscanned(&self) -> usize {
        self.total.saturating_sub(self.scanned)
    }

    /// Scanned share of the inventory, 0–100.
    ///
    /// What is left after the unscanned share, so the ring and the Unscanned card add up to
    /// 100 and the ring reads 100% only when every item has a verdict.
    pub fn coverage_pct(&self) -> u32 {
        if self.total == 0 {
            return 0;
        }
        100 - share_pct(self.unscanned(), self.total)
    }
}

/// `part` as a whole percentage of `whole`. Rounds up so one item out of
/// thousands still shows as 1%, and never exceeds 100.
pub fn share_pct(part: usize, whole: usize) -> u32 {
    if whole == 0 || part == 0 {
        return 0;
    }
    ((part * 100).div_ceil(whole)).min(100) as u32
}

/// Percent drawn next to a batch counter `position/total` on the activity card.
///
/// Same rounding as [`share_pct`], so the percent agrees with the `N / M`
/// beside it. Held at 1–99 while the batch is still running; 100 is reserved
/// for when the scan actually finishes. The home ring is inventory coverage
/// and does not use this.
pub fn batch_progress_pct(position: usize, total: usize) -> u8 {
    if total <= 1 {
        return u8::from(position > 0);
    }
    share_pct(position.min(total), total).clamp(1, 99) as u8
}
