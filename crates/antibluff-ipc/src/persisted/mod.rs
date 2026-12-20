//! Runtime state the app keeps in `~/.antibluff/state.json` so a restart restores the
//! inventory verdicts, resumes running scans, and reopens the window as it was.

mod runtime;
#[cfg(test)]
mod tests;
mod ui;

pub use runtime::PersistedRuntime;
pub use ui::PersistedUi;

use crate::scan::{FindingDto, ItemLocation};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Scan result remembered for a discovered package so a restart can paint it again.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedItemRecord {
    /// Verdict label of the last scan of this spec (`SCAN_FAILED` on a lost report).
    pub last_verdict: Option<String>,
    /// Risk score from the same scan as [`Self::last_verdict`].
    pub last_risk_score: Option<u32>,
    /// When this spec was last scanned, if a scan completed for it.
    #[serde(default)]
    pub last_scanned_at: Option<DateTime<Utc>>,
    /// SHA-256 of the scanned artifact, when a report was produced.
    pub content_hash: Option<String>,
    /// Findings of the last scan, most severe first.
    pub findings: Vec<FindingDto>,
    /// Installed copies (path, source, version) so a restart can list them again.
    #[serde(default)]
    pub locations: Vec<ItemLocation>,
}

/// Last known progress for a scan that was still running when the app last wrote state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedScanProgress {
    /// One-line summary of what the session is still scanning, e.g. `3 of 12 jobs`.
    pub target_summary: String,
    /// Short machine stage name, e.g. `downloading`.
    pub stage: String,
    /// 0–100 completion estimate.
    pub progress_pct: u8,
    /// Human-readable line for the footer.
    pub message: String,
    /// The target currently being scanned, when the stage works on one at a time.
    pub current_item: Option<String>,
    /// Findings visible before the interruption.
    pub partial_findings_count: usize,
}

/// An extension held in quarantine while its scan is in flight.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedQuarantine {
    /// Where the folder now lives under `~/.antibluff/quarantine`.
    pub quarantine_path: String,
    /// The extension's original install directory, where it returns on completion.
    pub original_dir: String,
    /// Whether the move completed before the state was written.
    pub moved_to_quarantine: bool,
}

/// One local scan task. `remaining_jobs` head is the active service job when `in_flight_job_id` is set.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedScanSession {
    /// Session id; regenerated per enqueue.
    pub local_id: Uuid,
    /// Who started this scan: a click in the app, a shim install, or the scheduled audit.
    pub trigger_source: String,
    /// Jobs still to run, each a group of target specs.
    pub remaining_jobs: Vec<Vec<String>>,
    /// The engine job id currently being served, when one is.
    pub in_flight_job_id: Option<Uuid>,
    /// Set once the finished job has been written into the log and inventory, so a resume does not record it twice.
    #[serde(default)]
    pub recorded_job_id: Option<Uuid>,
    /// A scan the user started from the app: every target is re-scanned, never answered
    /// from the local result cache. The cache only serves the automated paths (install
    /// checks, scheduled audits), where an instant repeat answer is the point.
    #[serde(default)]
    pub force_refresh: bool,
    /// Jobs that finished with a report.
    pub completed: usize,
    /// Jobs that errored out.
    pub failed: usize,
    /// Jobs the session started with.
    pub total: usize,
    /// Live progress of the in-flight job, when one is running.
    pub progress: Option<PersistedScanProgress>,
    /// The extension this session is holding, when it was started by the guard.
    pub quarantine: Option<PersistedQuarantine>,
}

impl PersistedScanSession {
    /// A fresh session with every job still queued, nothing run or recorded yet.
    #[must_use]
    pub fn enqueue(
        jobs: Vec<Vec<String>>,
        trigger_source: String,
        quarantine: Option<PersistedQuarantine>,
    ) -> Self {
        let total = jobs.len();
        Self {
            local_id: Uuid::new_v4(),
            trigger_source,
            remaining_jobs: jobs,
            in_flight_job_id: None,
            recorded_job_id: None,
            force_refresh: false,
            completed: 0,
            failed: 0,
            total,
            progress: None,
            quarantine,
        }
    }
}

/// One intercepted install in the shield log: what was requested, the verdict, and
/// whether it was allowed to proceed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterceptionLogEntry {
    /// When the shim asked.
    pub timestamp: DateTime<Utc>,
    /// Which package manager's shim asked ("npm", "pip", "brew", …).
    pub source: String,
    /// The target spec the install was gate-checked against.
    pub target: String,
    /// Worst verdict of the pre-install scan.
    pub verdict: String,
    /// Highest risk score of that scan.
    pub risk_score: u32,
    /// Whether the gate let the install run.
    pub allowed: bool,
    /// How many findings backed the verdict.
    pub findings_count: usize,
}
