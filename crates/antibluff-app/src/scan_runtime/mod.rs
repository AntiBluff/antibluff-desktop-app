//! Scan sessions stored in `~/.antibluff/state.json`.
//!
//! Closing the app drops the live event stream and any job that was mid-flight. The
//! next launch resumes each persisted session by re-running its head job and continues
//! the targets not yet submitted.
//!
//! * [`api`] — public entry points: spawn a scan or a queue, resume at launch.
//! * [`engine`] — the state machine that drives jobs and follows the SSE stream.
//! * [`queue`] — job-list algebra: splitting bundles, grouping cached targets.
//! * [`progress`] — the activity card, the session slots, and the row-mark phase index.
//! * [`records`] — applying reports back onto inventory items and persisting them.
//! * [`adopt`] — clearing stale in-flight markers so persisted sessions resume.
//! * [`claim`] — reentrancy guard for `run_persisted_session_with`.
//! * [`plumbing`] — the caller's scan options and throttled persistence.

mod adopt;
mod api;
mod claim;
mod engine;
mod plumbing;
mod progress;
mod queue;
mod records;
mod targets;
#[cfg(test)]
mod tests;

pub(crate) use api::dedupe_scan_targets;
pub use api::{
    checkpoint_session, execute_remote_scan_blocking, resume_all, spawn_remote_scan,
    spawn_scan_queue,
};
pub use engine::run_persisted_session_with;
pub use progress::{ScanPhaseIndex, ScanTargetPhase, active_from_session};
pub use records::{decorate_discovered, sync_item_records};
pub use targets::{on_device_target, target_matches_item, targets_under_folder};
