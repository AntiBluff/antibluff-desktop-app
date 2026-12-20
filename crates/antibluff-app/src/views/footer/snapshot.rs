//! Content snapshot derived from live scan, discovery, and banner state.

use std::time::Instant;

use crate::views::AntiBluffMainWindow;
use crate::views::ui::{
    batch_count_label, batch_progress_pct, fmt_count, live, parse_batch_item, plural, shorten_path,
    split_batch_item, stage_label,
};

/// Snapshot of the activity card's content, kept alive while the spring
/// animates the card out so its text and progress bar do not snap back to
/// the idle banner mid-exit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FooterSnapshot {
    pub(super) dot_color: u32,
    pub(super) pulsing: bool,
    pub(super) title: String,
    pub(super) detail: Option<String>,
    pub(super) meta_prefix: Option<String>,
    pub(super) meta_accent: Option<String>,
    pub(super) bar_pct: Option<u8>,
}

/// Whether the banner reads as a failure, by keyword.
fn status_is_error(banner: &str) -> bool {
    let lower = banner.to_ascii_lowercase();
    lower.contains("failed") || lower.contains("error") || lower.contains("could not")
}

impl AntiBluffMainWindow {
    /// Feeds the current banner and progress into the presence machine, then
    /// snapshots the card's content while it is open.
    pub(crate) fn prepare_footer(
        &mut self,
        status_banner: &str,
        active_scan: Option<&crate::state::ActiveScanProgress>,
        discovery: Option<&crate::state::DiscoveryProgress>,
    ) {
        let activity_key = match (active_scan, discovery) {
            (Some(scan), _) => Some(format!("scan:{}", scan.target_summary)),
            (None, Some(_)) => Some("discovery".to_string()),
            (None, None) => None,
        };
        if activity_key != self.footer.last_activity_key {
            self.footer.last_activity_key = activity_key;
            self.footer.activity_dismissed = false;
        }
        let activity = active_scan.is_some() || discovery.is_some();
        self.footer.sync(activity, status_banner, Instant::now());
        self.footer.live_activity = activity;
        self.footer.live_banner = status_banner.to_string();
        if self.footer.open {
            self.footer.last_snapshot =
                Some(build_footer_snapshot(status_banner, active_scan, discovery));
        }
    }
}

/// The card's content for this render: a scan's stage, item, and bar when
/// one is running; discovery progress when the disk is being walked;
/// otherwise the banner as a notice, with a red dot when it reads as a
/// failure.
fn build_footer_snapshot(
    status_banner: &str,
    active_scan: Option<&crate::state::ActiveScanProgress>,
    discovery: Option<&crate::state::DiscoveryProgress>,
) -> FooterSnapshot {
    match (active_scan, discovery) {
        (Some(scan), _) => {
            let raw = scan
                .current_item
                .as_deref()
                .filter(|item| !item.is_empty())
                .unwrap_or(&scan.target_summary);
            let (count, name) = split_batch_item(raw);
            // The card prints `N / M`. Its percent is that same fraction.
            let pct = parse_batch_item(raw)
                .map(|(position, total, _)| batch_progress_pct(position, total))
                .unwrap_or(scan.progress_pct);
            FooterSnapshot {
                // The machine is live: the same all-clear green as the
                // sidebar's LIVE dot, pulsing while the scan runs.
                dot_color: live().green,
                pulsing: true,
                title: stage_label(&scan.stage),
                detail: (!name.is_empty()).then_some(name),
                meta_prefix: count
                    .map(|count| batch_count_label(count, &scan.trigger_source))
                    .or_else(|| {
                        (scan.partial_findings_count > 0)
                            .then(|| plural(scan.partial_findings_count, "finding", "findings"))
                    }),
                meta_accent: Some(format!("{pct}%")),
                bar_pct: Some(pct),
            }
        }
        (None, Some(disc)) => FooterSnapshot {
            dot_color: live().green,
            pulsing: true,
            title: "Finding libraries".to_string(),
            detail: Some(shorten_path(&disc.folder, 2)),
            meta_prefix: Some(format!("{} found", fmt_count(disc.found))),
            meta_accent: Some(format!("{}%", disc.progress_pct)),
            bar_pct: Some(disc.progress_pct),
        },
        (None, None) => {
            let dot_color = if status_is_error(status_banner) {
                live().red
            } else {
                live().accent
            };
            FooterSnapshot {
                dot_color,
                pulsing: false,
                title: status_banner.to_string(),
                detail: None,
                meta_prefix: None,
                meta_accent: None,
                bar_pct: None,
            }
        }
    }
}
