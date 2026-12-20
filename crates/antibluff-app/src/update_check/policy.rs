//! Pure update-check policy rules: once-per-day cadence, version filtering,
//! banner formatting, and automatic-apply gating.

use antibluff_ipc::{APP_NAME, AvailableUpdate};
use chrono::{DateTime, TimeZone};

use super::github;
use super::version;

/// True when `last_day` is missing or earlier than today: the poll is owed.
///
/// The comparison is on `YYYY-MM-DD` strings, so it only reads dates this
/// module wrote.
pub(super) fn update_check_due<Tz: TimeZone>(now: DateTime<Tz>, last_day: Option<&str>) -> bool {
    let today = now.naive_local().date().format("%Y-%m-%d").to_string();
    !last_day.is_some_and(|day| day >= today.as_str())
}

/// Today's local `YYYY-MM-DD`, the value `last_update_check_day` stores.
pub(super) fn today<Tz: TimeZone>(now: DateTime<Tz>) -> String {
    now.naive_local().date().format("%Y-%m-%d").to_string()
}

/// Reduce a fetched release to the config record: `Some` when it is newer than
/// the running build, `None` when it is not, or when there is no release to
/// hold. A release without a title keeps its tag as the one-line summary.
pub(super) fn release_record(release: Option<github::FetchedRelease>) -> Option<AvailableUpdate> {
    let release = release?;
    if !version::is_newer_version(&release.version, version::running_version()) {
        return None;
    }
    let notes = if release.notes.trim().is_empty() {
        format!("Release {}", release.tag)
    } else {
        release.notes
    };
    Some(AvailableUpdate {
        version: release.version,
        url: release.url,
        notes,
    })
}

/// The banner a found release posts.
pub(super) fn update_banner(version: &str) -> String {
    format!("{APP_NAME} {version} is available — update in Settings.")
}

/// Whether the automatic pipeline should install the recorded release on its
/// own: the toggle is on and the record names a version newer than the
/// running one. A manual "Check now" records the same fields without
/// triggering this — the user asked to look, not to install.
pub(super) fn should_auto_apply(
    auto: bool,
    available: Option<&AvailableUpdate>,
    running: &str,
) -> bool {
    auto && available.is_some_and(|update| version::is_newer_version(&update.version, running))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    /// A fixed-offset datetime on 2026-11-`day` at 10:00.
    fn at(day: u32) -> DateTime<FixedOffset> {
        FixedOffset::east_opt(0)
            .unwrap()
            .with_ymd_and_hms(2026, 11, day, 10, 0, 0)
            .single()
            .unwrap()
    }

    fn fetched(version: &str, notes: &str) -> github::FetchedRelease {
        github::FetchedRelease {
            tag: format!("v{version}"),
            version: version.to_string(),
            url: format!("https://github.com/acme/antibluff/releases/tag/v{version}"),
            notes: notes.to_string(),
            asset: github::ReleaseAsset {
                name: format!("antibluff-app-{version}-aarch64-apple-darwin.zip"),
                url: "https://github.com/acme/antibluff/releases/download/x.zip".to_string(),
                size: 1024,
            },
            checksum: None,
        }
    }

    #[test]
    fn the_poll_runs_at_most_once_per_local_day() {
        assert!(update_check_due(at(18), None));
        assert!(update_check_due(at(18), Some("2026-11-17")));
        assert!(!update_check_due(at(18), Some("2026-11-18")));
        assert!(!update_check_due(at(18), Some("2026-11-19")));
    }

    #[test]
    fn a_release_is_recorded_only_when_newer() {
        let running = version::running_version();
        let newer = newer_than(running);
        assert!(release_record(Some(fetched(&newer, "Faster scans"))).is_some());
        assert_eq!(
            release_record(Some(fetched(running, "Same"))),
            None,
            "the running version is not an update"
        );
        assert!(release_record(None).is_none());
        // A tag that does not parse never becomes a record.
        assert!(release_record(Some(fetched("latest", "x"))).is_none());
    }

    #[test]
    fn a_titleless_release_keeps_its_tag_as_the_summary() {
        let record =
            release_record(Some(fetched(&newer_than(version::running_version()), ""))).unwrap();
        assert_eq!(record.notes, format!("Release v{}", record.version));
    }

    #[test]
    fn the_banner_names_the_release_and_the_way_to_it() {
        let banner = update_banner("0.2.0");
        assert!(banner.contains(APP_NAME));
        assert!(banner.contains("0.2.0"));
        assert!(banner.contains("Settings"));
    }

    #[test]
    fn the_automatic_install_follows_the_toggle_and_the_record() {
        let running = version::running_version();
        let newer = newer_than(running);
        let update = AvailableUpdate {
            version: newer,
            url: "https://github.com/acme/antibluff/releases/tag/v0.2.0".to_string(),
            notes: "Faster scans".to_string(),
        };
        // On: a recorded newer release installs on its own.
        assert!(should_auto_apply(true, Some(&update), running));
        // The toggle off means the same record waits for a manual click.
        assert!(!should_auto_apply(false, Some(&update), running));
        // Nothing recorded, or a record the running build has caught up to,
        // never triggers even with the toggle on.
        assert!(!should_auto_apply(true, None, running));
        let caught_up = AvailableUpdate {
            version: running.to_string(),
            url: "https://github.com/acme/antibluff/releases/tag/v0.1.0".to_string(),
            notes: String::new(),
        };
        assert!(!should_auto_apply(true, Some(&caught_up), running));
    }

    /// A version strictly newer than `running` by its last number.
    fn newer_than(running: &str) -> String {
        let mut parts: Vec<u64> = running
            .split('.')
            .map(|part| part.parse().unwrap_or(0))
            .collect();
        let last = parts.len().saturating_sub(1);
        parts[last] += 1;
        parts
            .iter()
            .map(|part| part.to_string())
            .collect::<Vec<_>>()
            .join(".")
    }
}
