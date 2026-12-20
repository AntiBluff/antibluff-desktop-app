//! Pure data formatting and aggregation helpers for the Usage section.

use crate::usage_db::{HISTORY_DAYS, UsageDay};
use crate::views::ui::{VerdictCategory, live};
use chrono::{Duration, NaiveDate};
use gpui_kit::SharedString;

/// 1000-ish token counts as `1.2k`; bigger as `3.4M`.
pub(super) fn fmt_tokens(tokens: u64) -> String {
    if tokens >= 1_000_000 {
        format!("{:.1}M", tokens as f64 / 1_000_000.0)
    } else if tokens >= 1_000 {
        format!("{:.1}k", tokens as f64 / 1_000.0)
    } else {
        tokens.to_string()
    }
}

/// Milliseconds as `742ms`, `6s`, `3m 41s`, or `1h 02m`.
pub(super) fn fmt_duration(ms: u64) -> String {
    let secs = ms / 1000;
    if secs < 60 {
        if ms < 1000 {
            format!("{ms}ms")
        } else {
            format!("{secs}s")
        }
    } else if secs < 3600 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    }
}

/// One bar of a per-day chart.
#[derive(Clone)]
pub(super) struct DayVm {
    /// Band-axis label, unique within the window: `22 Nov`.
    pub label: SharedString,
    /// Tooltip title: `Sun 22 Nov`.
    pub title: SharedString,
    /// The ledger's figures for the day.
    pub day: UsageDay,
}

/// The ledger's days laid on [`HISTORY_DAYS`] consecutive days ending `today`,
/// oldest first. A day with no audits is an empty bar, not a gap in the axis.
pub(super) fn day_window(days: &[UsageDay], today: NaiveDate) -> Vec<DayVm> {
    (0..HISTORY_DAYS)
        .map(|index| {
            let date = today - Duration::days((HISTORY_DAYS - 1 - index) as i64);
            let day = days
                .iter()
                .find(|day| day.date == date)
                .cloned()
                .unwrap_or_else(|| UsageDay::empty(date));
            DayVm {
                label: date.format("%-d %b").to_string().into(),
                title: date.format("%a %-d %b").to_string().into(),
                day,
            }
        })
        .collect()
}

/// Audits per verdict category over the whole ledger, in the inventory's
/// colours and words — the style guide's verdict semantics: green passed,
/// neutral low, red suspicious, yellow blocked. Verdicts that are not a
/// category (a failed scan) count as "No verdict".
pub(super) fn verdict_mix(verdicts: &[(String, u64)]) -> [(&'static str, u32, u64); 5] {
    let mut mix = [
        ("Clean", live().green, 0),
        ("Low risk", live().ink_soft, 0),
        ("Suspicious", live().red, 0),
        ("Blocked", live().signal, 0),
        ("No verdict", live().faint, 0),
    ];
    for (verdict, count) in verdicts {
        let slot = match VerdictCategory::from_verdict(verdict) {
            Some(VerdictCategory::Clean) => 0,
            Some(VerdictCategory::LowRisk) => 1,
            Some(VerdictCategory::Suspicious) => 2,
            Some(VerdictCategory::Blocked) => 3,
            None => 4,
        };
        mix[slot].2 += count;
    }
    mix
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_ends_today_and_fills_days_without_audits() {
        let today = NaiveDate::from_ymd_opt(2026, 3, 2).unwrap();
        let mut scanned = UsageDay::empty(today - Duration::days(1));
        scanned.scans = 4;
        let window = day_window(&[scanned], today);

        assert_eq!(window.len(), HISTORY_DAYS);
        assert_eq!(window.last().unwrap().day.date, today);
        assert_eq!(window[HISTORY_DAYS - 2].day.scans, 4);
        assert_eq!(window[0].day.scans, 0);
        // February is short: the window holds two 1sts and two 2nds, so a band
        // label needs the month to stay unique.
        let labels: std::collections::HashSet<_> =
            window.iter().map(|day| day.label.clone()).collect();
        assert_eq!(labels.len(), HISTORY_DAYS);
    }

    #[test]
    fn verdicts_fold_into_the_inventory_categories() {
        let mix = verdict_mix(&[
            ("CLEAN".to_string(), 5),
            ("MARKED_SAFE".to_string(), 1),
            ("LOW_RISK".to_string(), 2),
            ("MALICIOUS_OR_CRITICAL".to_string(), 1),
            ("SCAN_FAILED".to_string(), 3),
        ]);
        let counts: Vec<u64> = mix.iter().map(|(_, _, count)| *count).collect();
        assert_eq!(counts, vec![6, 2, 0, 1, 3]);
    }
}
