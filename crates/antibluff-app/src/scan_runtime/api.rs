//! Public entry points: spawning scan sessions and resuming them at launch.

use antibluff_ipc::{PersistedScanSession, ScanJobResponseDto, ScanSseEventDto};

use crate::state::{SharedAppState, persist_runtime};

use super::adopt::adopt_remote_scans;
use super::engine::run_persisted_session_with;
use super::progress::{active_from_session, upsert_session};

/// Upsert the session into the state's session list and persist the runtime snapshot.
pub fn checkpoint_session(state: &SharedAppState, session: &PersistedScanSession) {
    if let Ok(mut guard) = state.lock() {
        upsert_session(&mut guard, session);
    }
    persist_runtime(state);
}

/// Start a single-job session for all `targets` on a background thread. The session is
/// forced to re-scan: the local result cache never answers a scan the user asked for.
pub fn spawn_remote_scan(state: SharedAppState, targets: Vec<String>, trigger_source: String) {
    if targets.is_empty() {
        return;
    }
    let mut session = PersistedScanSession::enqueue(vec![targets], trigger_source, None);
    // A scan the user starts from the app re-scans its targets; the local result cache
    // only serves the automated paths (install checks, scheduled audits).
    session.force_refresh = true;
    spawn_session(state, session);
}

/// Start a queue session with one job per deduped `target` on a background thread. Like
/// every user-started scan, the session is forced to re-scan its targets.
pub fn spawn_scan_queue(state: SharedAppState, targets: Vec<String>, trigger_source: String) {
    let targets = dedupe_scan_targets(targets);
    if targets.is_empty() {
        return;
    }
    let jobs = targets.into_iter().map(|target| vec![target]).collect();
    let mut session = PersistedScanSession::enqueue(jobs, trigger_source, None);
    // A scan the user starts from the app re-scans its targets; the local result cache
    // only serves the automated paths (install checks, scheduled audits).
    session.force_refresh = true;
    spawn_session(state, session);
}

/// Drop repeated targets while keeping first-seen order.
///
/// The same package version is routinely installed in several environments (two virtualenvs,
/// a global and a project `node_modules`, …). Every one of them maps to the same `scan_spec`
/// (`ecosystem:name@version`), and the completed job is fanned out to every inventory item
/// with that spec, so submitting the spec once is enough.
pub(crate) fn dedupe_scan_targets(targets: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    targets
        .into_iter()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .filter(|t| seen.insert(t.clone()))
        .collect()
}

/// Run `targets` synchronously on the calling thread, one job per target, and return the
/// aggregated outcome across all targets while streaming progress to `on_sse`. The scheduled
/// audit and the shim's install check both block on the verdict; unlike a user scan, cache
/// hits are allowed.
pub fn execute_remote_scan_blocking<F>(
    state: &SharedAppState,
    targets: Vec<String>,
    trigger_source: &str,
    on_sse: F,
) -> anyhow::Result<ScanJobResponseDto>
where
    F: FnMut(&ScanSseEventDto),
{
    // One job per target, never one job holding them all. The service caps a scan request
    // at 200 targets, and `split_registry_bundle` refuses to split a bundle that mixes
    // registry specs with local paths — a scheduled audit's whole inventory in one job is
    // rejected outright and every item it stood for is marked failed. Per-target jobs also
    // let `regroup_cached_jobs` fold the service's cached targets into grouped requests.
    let jobs = targets.into_iter().map(|target| vec![target]).collect();
    let session = PersistedScanSession::enqueue(jobs, trigger_source.to_string(), None);
    run_persisted_session_with(state, session, on_sse)
}

/// Resume every persisted session at launch: clear the stale in-flight markers, then
/// re-run each session on its own thread and put the front one back on the card.
pub fn resume_all(state: SharedAppState) {
    adopt_remote_scans(&state);
    let sessions = state
        .lock()
        .map(|guard| guard.scan_sessions.clone())
        .unwrap_or_default();
    if let Ok(mut guard) = state.lock() {
        guard.scan_busy = !guard.scan_sessions.is_empty();
        if guard.scan_sessions.is_empty() {
            guard.active_scan = None;
        } else if guard.active_scan.is_none() {
            guard.active_scan = guard.scan_sessions.first().map(active_from_session);
        }
    }
    for session in sessions {
        let state = state.clone();
        std::thread::spawn(move || {
            let _ = run_persisted_session_with(&state, session, |_| {});
        });
    }
}

/// Register a session in the state and start its engine thread. The session goes to the
/// front of the list so the activity card follows it; if an existing session already
/// holds the same head target, the new session is dropped instead of run twice.
fn spawn_session(state: SharedAppState, session: PersistedScanSession) {
    {
        let Ok(mut guard) = state.lock() else {
            return;
        };
        // Sessions may run side by side: the engine is reentrant (shared, content-addressed
        // caches) and a long scheduled audit must not lock a manual scan out of the app —
        // with the service gone, an audit occupies the queue for hours, and dropping user
        // clicks silently reads as "the scan failed". Two guards instead:
        //  1. The same head target is not submitted twice while a session for it exists.
        //  2. The manual session goes to the FRONT, so the activity card follows the scan
        //     the user just asked for, not the audit churning behind it.
        let head = session.remaining_jobs.first().cloned();
        let duplicate = head.as_ref().is_some_and(|target| {
            guard
                .scan_sessions
                .iter()
                .any(|existing| existing.remaining_jobs.first() == Some(target))
        });
        if duplicate {
            return;
        }
        if let Some(slot) = guard
            .scan_sessions
            .iter_mut()
            .find(|existing| existing.local_id == session.local_id)
        {
            *slot = session.clone();
        } else {
            guard.scan_sessions.insert(0, session.clone());
        }
        guard.scan_busy = true;
    }
    persist_runtime(&state);
    std::thread::spawn(move || {
        let _ = run_persisted_session_with(&state, session, |_| {});
    });
}
