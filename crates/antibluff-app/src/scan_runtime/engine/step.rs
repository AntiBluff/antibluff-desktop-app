//! Single-job execution through the local scan runner and SSE progress forwarding.

use antibluff_ipc::{PersistedScanSession, ScanJobResponseDto, ScanSseEventDto};

use crate::state::{self, SharedAppState};

use super::super::plumbing::{persist_progress_soon, scan_options};
use super::super::progress::{is_front_session, remember_progress, upsert_session};

/// Outcome of driving one head job: its finished row, or the failure message.
/// The row variant is boxed — a `ScanJobResponseDto` is hundreds of bytes and the
/// failure is a `String`, so boxing keeps the enum cheap to move around.
pub(super) enum Drive {
    Done(Box<ScanJobResponseDto>),
    Failed(String),
}

/// Scan the session's head job to completion with the local engine, remembering and
/// forwarding each progress event.
pub(super) fn drive_one<F>(
    state: &SharedAppState,
    session: &mut PersistedScanSession,
    on_sse: &mut F,
) -> Drive
where
    F: FnMut(&ScanSseEventDto),
{
    // The scan engine runs inside the app: one call scans the job's targets to completion,
    // streaming the same progress events the service's SSE endpoint streamed. An on-disk
    // path target is scanned in place — nothing is packed, uploaded, or downloaded.
    let Some(targets) = session.remaining_jobs.first().cloned() else {
        return Drive::Failed("Scan queue was empty".to_string());
    };
    let Some(options) = scan_options(state, session.force_refresh) else {
        return Drive::Failed("Failed to read scan options".to_string());
    };
    let runner = antibluff_local::runner();
    let trigger_source = session.trigger_source.clone();
    match runner.scan_job(&targets, &options, &trigger_source, &mut |ev| {
        remember_progress(session, ev);
        emit_progress(state, session, ev, on_sse);
    }) {
        Ok(job) => Drive::Done(Box::new(job)),
        Err(message) => Drive::Failed(message),
    }
}

/// Forward one event to the caller, upsert the session and its recent-scan row, and touch
/// the banner, Dock, and persistence only when what is shown actually changed.
fn emit_progress<F>(
    state: &SharedAppState,
    session: &PersistedScanSession,
    ev: &ScanSseEventDto,
    on_sse: &mut F,
) where
    F: FnMut(&ScanSseEventDto),
{
    on_sse(ev);
    let effective_pct = session
        .progress
        .as_ref()
        .map_or(ev.progress_pct, |p| p.progress_pct);
    let (changed, shown) = {
        let Ok(mut guard) = state.lock() else {
            return;
        };
        let changed = guard
            .scan_sessions
            .iter()
            .find(|existing| existing.local_id == session.local_id)
            .and_then(|existing| existing.progress.as_ref())
            .is_none_or(|progress| {
                progress.progress_pct != effective_pct
                    || progress.stage != ev.stage
                    || progress.current_item != ev.current_item
            });
        upsert_session(&mut guard, session);
        if let Some(job) = guard
            .recent_scans
            .iter_mut()
            .find(|job| job.id == ev.scan_id)
        {
            job.status = ev.status.clone();
            job.current_stage = ev.stage.clone();
            job.progress_pct = ev.progress_pct;
            job.current_item = ev.current_item.clone();
        }
        // The banner and the Dock follow the same session as the activity card.
        let shown = is_front_session(&guard, session);
        if shown {
            guard.status_banner = format!("[{}%] {} · {}", effective_pct, ev.stage, ev.message);
        }
        (changed, shown)
    };
    if shown {
        state::update_os_dock_from_bg(Some(effective_pct), None);
    }
    if changed {
        persist_progress_soon(state);
    }
}
