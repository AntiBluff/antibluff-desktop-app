//! Per-target scan report, resource usage, and installed-copy location DTOs.

use super::FindingDto;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// The scan result for one target of a job.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanReportDto {
    /// When the report was produced.
    pub scanned_at: DateTime<Utc>,
    /// Package name the target resolved to.
    pub resolved_name: String,
    /// Version the target resolved to.
    pub resolved_version: String,
    /// SHA-256 of the scanned artifact — the key safe marks are looked up by.
    pub archive_sha256: String,
    /// Files the pipeline opened inside the artifact.
    pub files_scanned: usize,
    /// Engine risk score for this target; higher is worse.
    pub risk_score: u32,
    /// Verdict label: `CLEAN` / `LOW_RISK` / `SUSPICIOUS` / `MALICIOUS_OR_CRITICAL`.
    pub verdict: String,
    /// Issues found in this target, most severe first.
    pub findings: Vec<FindingDto>,
    /// Detection-engine build that produced this report. Empty on reports persisted before
    /// the local engine ran scans (treat as "unknown older engine").
    #[serde(default)]
    pub engine_version: String,
    /// True when this report was served from the local result cache instead of a fresh
    /// pipeline run.
    #[serde(default)]
    pub cache_hit: bool,
    /// Live model + CPU resources the scan consumed (replay-cache hits excluded). `None` on
    /// reports persisted before usage accounting existed and on cache hits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<ScanUsageDto>,
}

/// Resources one scan consumed, mirrored from the engine's `ScanUsage`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanUsageDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// What the Jev questioner spent, when it ran.
    pub jev: Option<ModelUsageDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// What the generative auditor spent, when it ran.
    pub llm: Option<ModelUsageDto>,
    #[serde(default)]
    /// CPU time spent across worker threads.
    pub cpu_ms: u64,
    #[serde(default)]
    /// Wall-clock duration of the pipeline run.
    pub wall_ms: u64,
}

/// One model's live spend during a scan, mirrored from the engine's `ModelUsage`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModelUsageDto {
    /// Model name the auditor endpoint was configured with.
    pub model: String,
    /// Completed chat requests (retries included).
    pub requests: u64,
    /// Prompt/input tokens billed by the endpoint.
    pub input_tokens: u64,
    /// Completion/output tokens billed by the endpoint.
    pub output_tokens: u64,
}

/// One installed copy of a discovered package. A spec (`npm:name@version`) is routinely
/// installed in several places; the inventory keeps one item per spec and lists every copy here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemLocation {
    /// Install directory (npm `node_modules/<name>`, extension `<id>/<version>_N`) or the
    /// `*.dist-info` directory for PyPI.
    pub path: String,
    /// Where it was found ("Global npm", "Project node_modules", "Chrome Extension", ...).
    pub source_label: String,
    /// Version read from the installed manifest at this location.
    pub installed_version: String,
}

impl ItemLocation {
    /// Plain field-by-field constructor the discovery walkers build locations with.
    #[must_use]
    pub fn new(
        path: impl Into<String>,
        source_label: impl Into<String>,
        installed_version: impl Into<String>,
    ) -> Self {
        Self {
            path: path.into(),
            source_label: source_label.into(),
            installed_version: installed_version.into(),
        }
    }
}
