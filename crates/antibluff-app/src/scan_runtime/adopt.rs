//! Resuming scan sessions after a restart.
//!
//! The engine runs inside the app now, so a job that was mid-flight when the process exited
//! is simply gone — there is no service-side queue to reattach to. The session's head job
//! is re-run instead: any stale in-flight marker is cleared so the queue starts the head
//! target again instead of waiting for a job nothing is running anymore.

use crate::state::{SharedAppState, persist_runtime};

use super::progress::show_front_session;

/// Drop stale in-flight job markers so every persisted session resumes by re-running its
/// head job. Called once at launch, before [`super::api::resume_all`] spawns the sessions.
pub(super) fn adopt_remote_scans(state: &SharedAppState) {
    let mut changed = false;
    if let Ok(mut guard) = state.lock() {
        for session in &mut guard.scan_sessions {
            if session.in_flight_job_id.take().is_some() {
                changed = true;
            }
        }
        if !guard.scan_sessions.is_empty() {
            guard.scan_busy = true;
            show_front_session(&mut guard);
        }
    }
    if changed {
        persist_runtime(state);
    }
}
