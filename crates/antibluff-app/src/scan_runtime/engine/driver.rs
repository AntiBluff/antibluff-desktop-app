//! Session execution loop: inventory readiness wait, parallel registry batches,
//! sequential head-job driving, quarantine settlement, and session teardown.

use std::time::{Duration, Instant};
use uuid::Uuid;

use antibluff_ipc::{PersistedScanSession, ScanJobResponseDto, ScanSseEventDto};

use crate::state::{SharedAppState, persist_runtime};

use super::super::api::checkpoint_session;
use super::super::claim::claim_session;
use super::super::plumbing::persist_progress_soon;
use super::super::progress::{active_from_session, upsert_session};
use super::super::queue::{
    answers_each_target, is_grouped_job, parallel_fetch_width, regroup_cached_jobs,
    settle_head_job, split_head_job, split_registry_bundle,
};
use super::super::records::sync_item_records_of;
use super::batch::run_parallel_batch;
use super::reporting::{mark_scan_failed, note_completed_job};
use super::step::{Drive, drive_one};

/// Longest a queue waits for the startup disk walk before it scans anyway.
const INVENTORY_WAIT: Duration = Duration::from_secs(600);

/// Hold a queue of inventory items until the startup disk walk has listed them. Returns
/// whether the inventory is complete.
///
/// A report is written onto the matching inventory item. At launch the inventory holds only
/// the quick pass (global installs) for the minutes the full walk takes, so a queue resumed
/// straight away finished packages of nested projects before they were listed: each counted
/// as done, its verdict dropped. A single job (an install check, a quarantined extension) is
/// not held, because its answer is wanted now.
pub(in crate::scan_runtime) fn wait_for_inventory(
    state: &SharedAppState,
    session: &PersistedScanSession,
    limit: Duration,
) -> bool {
    let settled = || {
        state
            .lock()
            .map(|guard| guard.inventory_settled)
            .unwrap_or(true)
    };
    if session.total <= 1 || session.trigger_source.starts_with("cli_intercept:") {
        return settled();
    }
    let started = Instant::now();
    while !settled() {
        if started.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

/// Drive a persisted session's remaining jobs to completion on the calling thread and
/// return the last successful job, recording every finished one onto the inventory, the
/// activity log, and the recent list. Bails if the session id is already running.
pub fn run_persisted_session_with<F>(
    state: &SharedAppState,
    mut session: PersistedScanSession,
    mut on_sse: F,
) -> anyhow::Result<ScanJobResponseDto>
where
    F: FnMut(&ScanSseEventDto),
{
    let Some(_claim) = claim_session(session.local_id) else {
        anyhow::bail!("scan session already running");
    };
    wait_for_inventory(state, &session, INVENTORY_WAIT);
    regroup_cached_jobs(state, &mut session);
    // A tray scan or an install check arrives as one job with many registry targets.
    // Split those so the downloads overlap, the same way an inventory queue already does.
    split_registry_bundle(&mut session);
    checkpoint_session(state, &session);

    let mut last_ok: Option<ScanJobResponseDto> = None;
    let mut last_err: Option<String> = None;

    while !session.remaining_jobs.is_empty() {
        if session.in_flight_job_id.is_none() {
            let width = parallel_fetch_width(&session.remaining_jobs);
            if width >= 2 {
                run_parallel_batch(state, &mut session, width, &mut last_ok, &mut last_err);
                continue;
            }
        }
        let targets = session.remaining_jobs[0].clone();
        let grouped = is_grouped_job(&session, &targets);
        if let Ok(mut guard) = state.lock() {
            upsert_session(&mut guard, &session);
        }
        match drive_one(state, &mut session, &mut on_sse) {
            Drive::Done(job) if grouped && !answers_each_target(&job, &targets) => {
                split_head_job(&mut session);
            }
            Drive::Done(mut job) => {
                if session.recorded_job_id != Some(job.id) {
                    note_completed_job(state, &session.trigger_source, &targets, grouped, &mut job);
                    session.recorded_job_id = Some(job.id);
                }
                // A job the engine gave up on is a failure for the session too, so the
                // "N failed" in the final banner matches the inventory's failed count.
                settle_head_job(&mut session, job.status == "failed");
                last_ok = Some(*job);
                last_err = None;
            }
            Drive::Failed(_) if grouped => {
                split_head_job(&mut session);
            }
            Drive::Failed(message) => {
                if let Ok(mut guard) = state.lock() {
                    guard.status_banner = format!("Scan failed: {message}");
                    mark_scan_failed(&mut guard.discovered_items, &targets);
                    sync_item_records_of(&mut guard, &targets);
                }
                settle_head_job(&mut session, true);
                last_err = Some(message);
            }
        }
        if let Ok(mut guard) = state.lock() {
            upsert_session(&mut guard, &session);
        }
        persist_progress_soon(state);
    }

    if let Some(hold) = session.quarantine.as_ref() {
        let allow = last_ok
            .as_ref()
            .is_some_and(|job| job.status == "completed" && job.allow_installation);
        crate::ext_watcher::settle_quarantine(hold, allow);
    }

    let detailed = state
        .lock()
        .map(|guard| guard.status_banner.clone())
        .unwrap_or_default();
    let banner = if session.total > 1 {
        if session.failed == 0 {
            format!("Scanned {} items", session.total)
        } else {
            format!(
                "Scanned {} items · {} failed",
                session.total.saturating_sub(session.failed),
                session.failed
            )
        }
    } else {
        detailed
    };
    finish_session(state, session.local_id, banner);

    if let Some(job) = last_ok {
        return Ok(job);
    }
    Err(anyhow::anyhow!(
        last_err.unwrap_or_else(|| "Scan produced no result".to_string())
    ))
}

/// Remove the finished session, promote the next one to the card, and persist.
fn finish_session(state: &SharedAppState, local_id: Uuid, banner: String) {
    if let Ok(mut guard) = state.lock() {
        guard
            .scan_sessions
            .retain(|session| session.local_id != local_id);
        if let Some(next) = guard.scan_sessions.first() {
            let active = active_from_session(next);
            guard.scan_busy = true;
            guard.status_banner = active.message.clone();
            guard.active_scan = Some(active);
        } else {
            guard.scan_busy = false;
            guard.active_scan = None;
            guard.status_banner = banner;
        }
    }
    persist_runtime(state);
}
