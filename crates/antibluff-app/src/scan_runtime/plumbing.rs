//! Local scan plumbing: the caller's scan options and throttled persistence.
//!
//! The service credentials and endpoint that used to live here are gone: the scan engine
//! runs inside the app (`antibluff_local`), and an active license is no longer a precondition
//! for scanning.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::state::{self, SharedAppState};

/// Epoch milliseconds of the last progress-triggered persist, for the one-per-second rule.
static LAST_PROGRESS_PERSIST_MS: AtomicU64 = AtomicU64::new(0);

/// The scan options to run a job with, straight from the app's config. Always available:
/// there is no license gate on scanning. `force_refresh` marks a scan the user asked for:
/// its targets are re-scanned even when the local result cache already holds a report.
pub(super) fn scan_options(
    state: &SharedAppState,
    force_refresh: bool,
) -> Option<antibluff_ipc::ScanOptionsDto> {
    state.lock().ok().map(|guard| {
        let mut options = guard.config.scan_options.clone();
        options.force_refresh |= force_refresh;
        options
    })
}

/// Write `state.json` at most once a second while progress events stream in.
pub(super) fn persist_progress_soon(state: &SharedAppState) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0);
    let previous = LAST_PROGRESS_PERSIST_MS.load(Ordering::Relaxed);
    if now.saturating_sub(previous) < 1000 {
        return;
    }
    if LAST_PROGRESS_PERSIST_MS
        .compare_exchange(previous, now, Ordering::Relaxed, Ordering::Relaxed)
        .is_ok()
    {
        state::persist_runtime_async(state);
    }
}
