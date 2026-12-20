//! Scan job options, job response, and streamed progress event DTOs.

use super::ScanReportDto;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Pipeline toggles for one scan job, shared by the app, the shim, and the engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOptionsDto {
    /// Match manifests against published CVE advisories.
    pub enable_cve: bool,
    /// Run static/AST analysis on the artifact's source.
    pub enable_static: bool,
    /// Scan binary payloads inside the artifact.
    pub enable_binary: bool,
    /// Run the Ghidra-assisted binary stage.
    pub enable_ghidra: bool,
    /// Run the Stage-4 generative auditors when configured.
    pub enable_llm: bool,
    /// Skip the local result cache and re-run the pipeline.
    pub force_refresh: bool,
    /// When true, a SUSPICIOUS verdict blocks the install too, not just a malicious one.
    pub block_on_suspicious: bool,
}

impl Default for ScanOptionsDto {
    /// Every stage on, cache on, suspicious installs blocked.
    fn default() -> Self {
        Self {
            enable_cve: true,
            enable_static: true,
            enable_binary: true,
            enable_ghidra: true,
            enable_llm: true,
            force_refresh: false,
            block_on_suspicious: true,
        }
    }
}

/// One scan job: options, live progress, a report per target, and the final
/// allow/block answer the shim and the UI both act on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanJobResponseDto {
    /// Job id; stable across the SSE stream.
    pub id: Uuid,
    /// What started the job ("app", "shim", "scheduled_audit", …).
    pub trigger_source: String,
    /// Target specs this job scans, e.g. `npm:left-pad@1.3.0`.
    pub targets: Vec<String>,
    /// Pipeline toggles the job ran with.
    pub options: ScanOptionsDto,
    /// `queued` / `running` / `completed` / `failed`.
    pub status: String,
    /// Short machine stage name, e.g. `downloading`.
    pub current_stage: String,
    /// 0–100 completion estimate.
    pub progress_pct: u8,
    /// The target currently being scanned, when the stage works on one at a time.
    pub current_item: Option<String>,
    /// Worst verdict across all reports, once every target finished.
    pub overall_verdict: Option<String>,
    /// Highest per-target `risk_score` in the job.
    pub max_risk_score: u32,
    /// Fail-closed gate answer for pre-install scans.
    pub allow_installation: bool,
    /// One report per target, in target order.
    pub reports: Vec<ScanReportDto>,
    /// Why the job failed, when it did.
    pub error_message: Option<String>,
    /// When the job was created.
    pub created_at: DateTime<Utc>,
    /// When every target finished, on success and failure alike.
    pub completed_at: Option<DateTime<Utc>>,
}

/// One streamed progress tick; the finished frame carries the whole job in `final_result`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSseEventDto {
    /// Job id this tick belongs to.
    pub scan_id: Uuid,
    /// `queued` / `running` / `completed` / `failed`.
    pub status: String,
    /// Short machine stage name, e.g. `downloading`.
    pub stage: String,
    /// 0–100 completion estimate.
    pub progress_pct: u8,
    /// Human-readable line for the tick.
    pub message: String,
    /// The target currently being scanned, when the stage works on one at a time.
    pub current_item: Option<String>,
    /// Findings visible so far, before the job finishes.
    pub partial_findings_count: usize,
    /// The full job, only on the final `completed` frame.
    pub final_result: Option<ScanJobResponseDto>,
}
