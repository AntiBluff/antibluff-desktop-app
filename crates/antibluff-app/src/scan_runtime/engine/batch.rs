//! Parallel registry-only head-job batch execution.

use antibluff_ipc::{PersistedScanSession, ScanJobResponseDto};

use crate::state::SharedAppState;

use super::super::plumbing::persist_progress_soon;
use super::super::progress::upsert_session;
use super::super::queue::{run_registry_job, settle_head_job};
use super::super::records::sync_item_records_of;
use super::reporting::{mark_scan_failed, note_completed_job};

/// Download and scan `width` registry-only head jobs concurrently, settling each in order.
pub(super) fn run_parallel_batch(
    state: &SharedAppState,
    session: &mut PersistedScanSession,
    width: usize,
    last_ok: &mut Option<ScanJobResponseDto>,
    last_err: &mut Option<String>,
) {
    let batch: Vec<Vec<String>> = session.remaining_jobs.iter().take(width).cloned().collect();
    if let Ok(mut guard) = state.lock() {
        let names: Vec<&str> = batch
            .iter()
            .filter_map(|job| job.first().map(String::as_str))
            .collect();
        guard.status_banner = format!("Downloading {} in parallel · {}", width, names.join(", "));
    }
    let trigger = session.trigger_source.clone();
    // Every job of this session runs with the session's cache stance.
    let force_refresh = session.force_refresh;
    let handles: Vec<_> = batch
        .into_iter()
        .map(|targets| {
            let state = state.clone();
            let trigger = trigger.clone();
            std::thread::spawn(move || run_registry_job(&state, targets, &trigger, force_refresh))
        })
        .collect();
    let results: Vec<Result<ScanJobResponseDto, String>> = handles
        .into_iter()
        .map(|handle| {
            handle
                .join()
                .unwrap_or_else(|_| Err("scan thread panicked".to_string()))
        })
        .collect();
    for result in results {
        let targets = session.remaining_jobs[0].clone();
        match result {
            Ok(mut job) => {
                note_completed_job(state, &session.trigger_source, &targets, false, &mut job);
                settle_head_job(session, job.status == "failed");
                *last_ok = Some(job);
                *last_err = None;
            }
            Err(message) => {
                if let Ok(mut guard) = state.lock() {
                    guard.status_banner = format!("Scan failed: {message}");
                    mark_scan_failed(&mut guard.discovered_items, &targets);
                    sync_item_records_of(&mut guard, &targets);
                }
                settle_head_job(session, true);
                *last_err = Some(message);
            }
        }
        if let Ok(mut guard) = state.lock() {
            upsert_session(&mut guard, session);
        }
    }
    persist_progress_soon(state);
}
