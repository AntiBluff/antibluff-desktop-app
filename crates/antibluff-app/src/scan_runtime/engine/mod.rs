//! The scan-session state machine: drives the job queue, follows the SSE stream, and
//! records each finished job onto the inventory, the activity log, and the recent list.

mod aggregate;
mod batch;
mod driver;
mod reporting;
mod step;

#[cfg(test)]
pub(super) use aggregate::SessionAccumulator;
pub use driver::run_persisted_session_with;
#[cfg(test)]
pub(super) use driver::wait_for_inventory;
#[cfg(test)]
pub(super) use reporting::{apply_registry_report, log_entries, mark_scan_failed};
