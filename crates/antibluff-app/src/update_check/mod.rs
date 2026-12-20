//! The update mechanism: poll GitHub for a release newer than the running
//! build, record it in `config.json`, and on request download, verify, swap,
//! and restart into it.
//!
//! The cadence mirrors the scheduled audit's: a poll runs at most once per
//! local day — at every open, guarded by `last_update_check_day`, and again
//! inside the daily audit's headless run, so a release published while the app
//! was closed is already recorded when the window next opens. A poll that
//! fails (offline, GitHub down) leaves the day unset so the next open retries.
//!
//! The whole automatic side is one preference,
//! [`AppPersistedConfig::auto_update_enabled`] — on by default. Off, nothing
//! phones home and nothing installs on its own; the Settings card's
//! "Check now" and "Update & restart" stay as the manual path. On, a poll's
//! (or the headless audit's) recorded release is installed at the next open:
//! download, verify, swap, restart.
//!
//! * [`version`] — release-tag parsing and comparison against the running build.
//! * [`policy`] — cadence, version filtering, and automatic-apply rules.
//! * [`github`] / [`release_assets`] — the `/releases/latest` poll and platform-asset pick.
//! * [`download`] / [`extract`] / [`apply`] — download, checksum, extract, swap, and restart.

mod apply;
mod download;
mod extract;
mod github;
mod policy;
mod release_assets;
mod version;

pub use version::{display_version, running_version};

use antibluff_ipc::{APP_NAME, AppPersistedConfig};
use anyhow::Result;

use crate::state::SharedAppState;

use policy::{release_record, should_auto_apply, today, update_banner, update_check_due};

/// Clear a recorded release the running build has caught up to. The restart
/// after a self-update lands here with the record still in place, and the
/// startup poll's day guard would otherwise keep the card advertising the
/// version it just became.
fn retire_caught_up_release(state: &SharedAppState) {
    if let Ok(mut guard) = state.lock()
        && let Some(update) = guard.config.available_update.as_ref()
        && !version::is_newer_version(&update.version, version::running_version())
    {
        guard.config.available_update = None;
        guard.save_config();
    }
}

/// The automatic pipeline, run at every open: clear a caught-up record first,
/// poll GitHub when today's check has not run (and the toggle is on), then —
/// with the toggle on — install whatever release stands recorded, whether this
/// poll or an earlier one found it. Turning the toggle off leaves the manual
/// "Check now" and "Update & restart" working.
pub fn spawn_startup_check(state: SharedAppState) {
    std::thread::spawn(move || {
        apply::cleanup_replaced_binary();
        retire_caught_up_release(&state);
        let (repo, last_day, auto) = {
            let Ok(guard) = state.lock() else {
                return;
            };
            (
                guard.config.update_repo.clone(),
                guard.config.last_update_check_day.clone(),
                guard.config.auto_update_enabled,
            )
        };
        if auto && update_check_due(chrono::Local::now(), last_day.as_deref()) {
            match github::fetch_latest_release(&repo) {
                Ok(release) => record_poll(&state, release, false),
                Err(err) => tracing::debug!("the update check was skipped: {err:#}"),
            }
        }
        // The install decision reads the record as it stands now, so a release
        // the headless audit recorded overnight is applied at this open too.
        let apply = {
            let Ok(guard) = state.lock() else {
                return;
            };
            should_auto_apply(
                auto,
                guard.config.available_update.as_ref(),
                version::running_version(),
            )
        };
        if apply {
            spawn_self_update(state);
        }
    });
}

/// The Settings card's "Check now": the same poll with the day guard bypassed
/// and every outcome posted to the banner.
pub fn spawn_manual_check(state: SharedAppState) {
    if !begin_activity(&state, true) {
        return;
    }
    std::thread::spawn(move || {
        let repo = poll_repo(&state);
        let result = github::fetch_latest_release(&repo);
        if let Ok(mut guard) = state.lock() {
            guard.update_in_flight = false;
        }
        match result {
            Ok(release) => record_poll(&state, release, true),
            Err(err) => {
                let message = format!("The update check failed: {err:#}");
                tracing::warn!("{message}");
                if let Ok(mut guard) = state.lock() {
                    guard.update_error = message.clone();
                    guard.status_banner = message;
                }
            }
        }
    });
}

/// The "Update & restart" action: re-poll, download, verify, swap, restart.
/// Only a failure returns; a success ends inside `apply::restart_app`.
pub fn spawn_self_update(state: SharedAppState) {
    if !begin_activity(&state, false) {
        return;
    }
    std::thread::spawn(move || {
        let repo = poll_repo(&state);
        if let Err(err) = apply::self_update(&repo, &state) {
            let message = format!("The update failed: {err:#}");
            tracing::warn!("{message}");
            if let Ok(mut guard) = state.lock() {
                guard.update_in_flight = false;
                guard.update_error = message.clone();
                guard.status_banner = message;
            }
        }
    });
}

/// Claim the one activity slot shared by the check and the update; a second
/// click while one runs does nothing. `announce` posts the starting banner.
fn begin_activity(state: &SharedAppState, announce: bool) -> bool {
    let Ok(mut guard) = state.lock() else {
        return false;
    };
    if guard.update_in_flight {
        return false;
    }
    guard.update_in_flight = true;
    guard.update_error.clear();
    if announce {
        guard.status_banner = "Checking for updates…".to_string();
    } else {
        guard.status_banner = format!("Preparing the {APP_NAME} update…");
    }
    true
}

/// The repo the next poll should read, under a short-lived lock.
fn poll_repo(state: &SharedAppState) -> String {
    state
        .lock()
        .map(|guard| guard.config.update_repo.clone())
        .unwrap_or_default()
}

/// Land one poll's outcome: the release record and the day go to config.json,
/// and the banner posts when a release appears, disappears, or the poll was
/// manual (so "Check now" always answers). A startup poll that re-finds
/// yesterday's release stays quiet — the Settings card keeps showing it.
fn record_poll(state: &SharedAppState, release: Option<github::FetchedRelease>, manual: bool) {
    let available = release_record(release);
    if let Ok(mut guard) = state.lock() {
        let changed = guard.config.available_update != available;
        guard.config.available_update = available.clone();
        guard.config.last_update_check_day = Some(today(chrono::Local::now()));
        // A poll that landed clears the last attempt's failure line.
        guard.update_error.clear();
        guard.save_config();
        if manual {
            guard.status_banner = match &available {
                Some(update) => update_banner(&update.version),
                None => format!(
                    "{APP_NAME} {} is the latest release.",
                    version::running_version()
                ),
            };
        } else if changed && let Some(update) = &available {
            guard.status_banner = update_banner(&update.version);
        }
    }
}

/// The daily audit's once-a-day poll: the same rule as the on-open check,
/// minus the window. The record it leaves in config.json is what the next open
/// paints — and, with the toggle on, installs. A failure is the caller's to
/// log — the audit itself must not fail for it.
pub fn refresh_for_scheduled_audit() -> Result<()> {
    let mut config = AppPersistedConfig::load();
    // The toggle off means no automatic polls at all; the card's "Check now"
    // remains the manual path in the open app.
    if !config.auto_update_enabled {
        return Ok(());
    }
    if !update_check_due(
        chrono::Local::now(),
        config.last_update_check_day.as_deref(),
    ) {
        return Ok(());
    }
    let release = github::fetch_latest_release(&config.update_repo)?;
    config.available_update = release_record(release);
    config.last_update_check_day = Some(today(chrono::Local::now()));
    config.save()
}
