//! Presence state machine for the sidebar activity card (open / hold / dismiss).

use std::time::{Duration, Instant};

use antibluff_ipc::{APP_NAME, banner_shield_active};

use super::snapshot::FooterSnapshot;

/// How long a finished scan or other message stays in the status bar.
const FOOTER_NOTICE_HOLD: Duration = Duration::from_secs(4);

/// Whether the bottom bar should be on screen. Idle welcome text does not open it.
pub(crate) struct FooterPresence {
    notice: String,
    dismissed: String,
    hide_at: Option<Instant>,
    pub(crate) activity_dismissed: bool,
    pub(super) last_activity_key: Option<String>,
    pub(crate) open: bool,
    pub(super) last_snapshot: Option<FooterSnapshot>,
    pub(super) live_activity: bool,
    pub(super) live_banner: String,
}

impl FooterPresence {
    /// The closed state; `banner` is the idle text a later notice must differ
    /// from to open the card.
    pub(crate) fn resting(banner: impl Into<String>) -> Self {
        Self {
            notice: String::new(),
            dismissed: banner.into(),
            hide_at: None,
            activity_dismissed: false,
            last_activity_key: None,
            open: false,
            last_snapshot: None,
            live_activity: false,
            live_banner: String::new(),
        }
    }

    /// `activity` is a scan or disk rescan still running. A new message stays up
    /// until [`FOOTER_NOTICE_HOLD`] elapses, then the same text does not reopen it.
    pub(crate) fn sync(&mut self, activity: bool, banner: &str, now: Instant) -> bool {
        if activity {
            self.hide_at = None;
            self.notice.clear();
            self.open = !self.activity_dismissed;
            return self.open;
        }
        self.activity_dismissed = false;
        if !notable_status(banner) || banner == self.dismissed {
            self.open = false;
            return false;
        }
        if self.notice != banner {
            self.notice = banner.to_string();
            self.hide_at = Some(now + FOOTER_NOTICE_HOLD);
            self.open = true;
            return true;
        }
        if self.hide_at.is_some_and(|hide_at| now >= hide_at) {
            self.dismissed = banner.to_string();
            self.notice.clear();
            self.hide_at = None;
            self.open = false;
            return false;
        }
        self.open = true;
        true
    }

    /// The card's X: closes it until the next activity or a different banner.
    pub(super) fn dismiss(&mut self, activity: bool, banner: &str) {
        if activity {
            self.activity_dismissed = true;
        } else {
            self.dismissed = banner.to_string();
            self.notice.clear();
            self.hide_at = None;
        }
        self.open = false;
    }
}

/// Whether a banner is worth showing at all, ignoring the idle welcome and
/// shield-active texts.
fn notable_status(banner: &str) -> bool {
    let banner = banner.trim();
    !banner.is_empty()
        && !banner.starts_with(&banner_shield_active())
        && !banner.starts_with(&format!("Welcome to {APP_NAME}"))
}

#[cfg(test)]
mod footer_tests {
    use super::{FOOTER_NOTICE_HOLD, FooterPresence, notable_status};
    use antibluff_ipc::{banner_shield_active, banner_signed_out};
    use std::time::{Duration, Instant};

    #[test]
    fn idle_status_keeps_the_bar_closed() {
        let now = Instant::now();
        let mut footer = FooterPresence::resting(banner_signed_out());
        assert!(!footer.sync(false, &banner_signed_out(), now));
        assert!(!footer.sync(false, &banner_shield_active(), now));
        assert!(!notable_status(""));
    }

    #[test]
    fn activity_opens_the_bar_and_a_result_hides_after_the_hold() {
        let now = Instant::now();
        let mut footer = FooterPresence::resting(banner_shield_active());
        assert!(footer.sync(true, "Scanning seaborn", now));
        assert!(footer.sync(false, "Scan finished", now));
        assert!(footer.sync(
            false,
            "Scan finished",
            now + FOOTER_NOTICE_HOLD - Duration::from_millis(1)
        ));
        assert!(!footer.sync(false, "Scan finished", now + FOOTER_NOTICE_HOLD));
        assert!(!footer.sync(
            false,
            "Scan finished",
            now + FOOTER_NOTICE_HOLD + Duration::from_secs(1)
        ));
        assert!(footer.sync(false, "Marked seaborn safe on this Mac", now));
    }

    #[test]
    fn manual_dismiss_hides_active_or_notice_bar_until_next_event() {
        let now = Instant::now();
        let mut footer = FooterPresence::resting(banner_shield_active());
        assert!(footer.sync(true, "Rescanning disk", now));
        footer.dismiss(true, "Rescanning disk");
        assert!(!footer.sync(true, "Rescanning disk", now));

        // When the activity finishes and posts a completion notice, the bar reopens.
        assert!(footer.sync(false, "Rediscovered 373 packages", now));
        footer.dismiss(false, "Rediscovered 373 packages");
        assert!(!footer.sync(false, "Rediscovered 373 packages", now));
    }
}
