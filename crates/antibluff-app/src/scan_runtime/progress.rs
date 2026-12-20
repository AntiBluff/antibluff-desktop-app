//! Progress derivation and session bookkeeping: the activity card, the `N/M` batch counter,
//! the session/recent-scan slots on [`RuntimeAppState`], and the per-target phase index the
//! inventory row marks rotate by.

use std::collections::HashSet;

use antibluff_ipc::{
    DiscoveredItem, PersistedScanProgress, PersistedScanSession, ScanJobResponseDto,
    ScanSseEventDto,
};

use crate::state::{ActiveScanProgress, RuntimeAppState};

use super::queue::{head_job_summary, parallel_fetch_width};
use super::targets::item_target_keys;

/// The activity-card view of a session: its live progress snapshot when one has landed,
/// otherwise the `N/M` position of the head job as a queued placeholder.
pub fn active_from_session(session: &PersistedScanSession) -> ActiveScanProgress {
    if let Some(progress) = &session.progress {
        return ActiveScanProgress {
            trigger_source: session.trigger_source.clone(),
            target_summary: progress.target_summary.clone(),
            stage: progress.stage.clone(),
            progress_pct: progress.progress_pct,
            message: progress.message.clone(),
            current_item: progress.current_item.clone(),
            partial_findings_count: progress.partial_findings_count,
        };
    }
    let summary = head_job_summary(session).unwrap_or_default();
    let done = session.completed + session.failed;
    let position = (done + 1).min(session.total.max(1));
    let progress_pct = if session.total > 1 {
        crate::views::ui::batch_progress_pct(position, session.total)
    } else {
        1
    };
    let current_item = if session.total > 1 && !summary.is_empty() {
        Some(format!("{position}/{} · {summary}", session.total))
    } else {
        session
            .remaining_jobs
            .first()
            .and_then(|targets| targets.first().cloned())
    };
    let message = if session.in_flight_job_id.is_some() {
        format!("Resuming scan for {summary}…")
    } else if session.total > 1 {
        format!("Scanning {position}/{} · {summary}", session.total)
    } else {
        format!("Scanning {summary}…")
    };
    ActiveScanProgress {
        trigger_source: session.trigger_source.clone(),
        target_summary: summary.clone(),
        stage: "queued".to_string(),
        progress_pct,
        message,
        current_item,
        partial_findings_count: 0,
    }
}

/// Fold one progress event into the session's persisted snapshot, keeping the batch's
/// `N/M` counter and batch percent instead of the single job's own percent.
pub(super) fn remember_progress(session: &mut PersistedScanSession, ev: &ScanSseEventDto) {
    let target_summary = head_job_summary(session)
        .or_else(|| {
            session
                .progress
                .as_ref()
                .map(|progress| progress.target_summary.clone())
        })
        .unwrap_or_default();
    let done = session.completed + session.failed;
    let position = (done + 1).min(session.total.max(1));
    let progress_pct = if session.total > 1 {
        // The counter shows the item being scanned (`position/total`), so the
        // percent is that fraction — not completed items, truncated.
        crate::views::ui::batch_progress_pct(position, session.total)
    } else {
        ev.progress_pct
    };
    let raw_item = ev
        .current_item
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(&target_summary);
    let current_item = if session.total > 1 && !raw_item.is_empty() {
        Some(format!("{position}/{} · {raw_item}", session.total))
    } else if !raw_item.is_empty() {
        Some(raw_item.to_string())
    } else {
        ev.current_item.clone()
    };
    session.progress = Some(PersistedScanProgress {
        target_summary,
        stage: ev.stage.clone(),
        progress_pct,
        message: ev.message.clone(),
        current_item,
        partial_findings_count: ev.partial_findings_count,
    });
}

/// Insert or replace a session in the state's session list and refresh the activity card.
pub(super) fn upsert_session(guard: &mut RuntimeAppState, session: &PersistedScanSession) {
    if let Some(slot) = guard
        .scan_sessions
        .iter_mut()
        .find(|existing| existing.local_id == session.local_id)
    {
        *slot = session.clone();
    } else {
        guard.scan_sessions.push(session.clone());
    }
    guard.scan_busy = true;
    show_front_session(guard);
}

/// Point the activity card and banner at the front session.
///
/// More than one session can be live: a scan started here plus a long scheduled audit
/// running behind it. There is one card, and it follows the front session until that
/// session finishes. A session further back must not put itself on the card, or the card
/// flips between the two on every event.
pub(super) fn show_front_session(guard: &mut RuntimeAppState) {
    if let Some(front) = guard.scan_sessions.first() {
        let active = active_from_session(front);
        guard.status_banner = active.message.clone();
        guard.active_scan = Some(active);
    }
}

/// Whether this session is the front one the activity card is currently following.
pub(super) fn is_front_session(guard: &RuntimeAppState, session: &PersistedScanSession) -> bool {
    guard
        .scan_sessions
        .first()
        .is_some_and(|front| front.local_id == session.local_id)
}

/// Insert or replace a job in the recent-scans list, newest first and capped at 50 rows.
pub(super) fn upsert_recent(guard: &mut RuntimeAppState, job: ScanJobResponseDto) {
    if let Some(existing) = guard.recent_scans.iter_mut().find(|scan| scan.id == job.id) {
        *existing = job;
    } else {
        guard.recent_scans.insert(0, job);
    }
    if guard.recent_scans.len() > 50 {
        guard.recent_scans.truncate(50);
    }
}

// ── Row marks ───────────────────────────────────────────────────────────────
//
// The inventory rows rotate their ecosystem mark while a scan covers them:
// grey for a job still waiting in a queue, green for the one being scanned.
// The index is one pass over the live queues; each row asks for its item.

/// Where one library's scan stands in the live queues. Row marks rotate grey
/// for [`Queued`](Self::Queued) and green for [`Scanning`](Self::Scanning).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScanTargetPhase {
    /// No live job covers the item: the row keeps its ecosystem glyph.
    #[default]
    Idle,
    /// A live job covers the item but has not been driven yet.
    Queued,
    /// The job covering the item is one of those being scanned right now.
    Scanning,
}

/// Live per-target scan phases, collected from every session's queue.
///
/// A session's head job is the one being scanned while it is in flight — a
/// marker carried over from a persisted session, or a locally driven one
/// whose progress snapshot has landed. Registry-only jobs at the head of
/// the queue are fetched and
/// scanned `FETCH_PARALLEL` at a time, so those positions count as scanning
/// too. Every other remaining job is still waiting.
#[derive(Default)]
pub struct ScanPhaseIndex {
    scanning: HashSet<String>,
    queued: HashSet<String>,
}

impl ScanPhaseIndex {
    /// One pass over every live session's queue, bucketing each covered target as being
    /// scanned or still queued.
    pub fn collect(state: &RuntimeAppState) -> Self {
        let mut index = Self::default();
        for session in &state.scan_sessions {
            // The engine runs the parallel fetch only while no adopted job is in flight.
            let fetch_width = if session.in_flight_job_id.is_none() {
                parallel_fetch_width(&session.remaining_jobs)
            } else {
                0
            };
            let head_live = session.in_flight_job_id.is_some() || session.progress.is_some();
            for (position, job) in session.remaining_jobs.iter().enumerate() {
                let scanning =
                    (position == 0 && head_live) || (fetch_width >= 2 && position < fetch_width);
                let bucket = if scanning {
                    &mut index.scanning
                } else {
                    &mut index.queued
                };
                for target in job {
                    bucket.insert(target.clone());
                }
            }
        }
        index
    }

    /// Phase for one item, matched against every target spelling a job could
    /// have named it by. A target queued in one session and scanned in
    /// another counts as being scanned.
    pub fn phase_for(&self, item: &DiscoveredItem) -> ScanTargetPhase {
        let mut phase = ScanTargetPhase::Idle;
        for key in item_target_keys(item) {
            if self.scanning.contains(&key) {
                return ScanTargetPhase::Scanning;
            }
            if self.queued.contains(&key) {
                phase = ScanTargetPhase::Queued;
            }
        }
        phase
    }
}
