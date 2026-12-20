//! Unit tests for the usage ledger and cost estimation.

mod ledger;
mod pricing;

use antibluff_ipc::{FindingDto, ModelUsageDto, ScanReportDto, ScanUsageDto};
use chrono::Utc;

/// A minimal clean report carrying the given usage.
pub(super) fn report(usage: Option<ScanUsageDto>) -> ScanReportDto {
    ScanReportDto {
        scanned_at: Utc::now(),
        resolved_name: "tiny-pkg".into(),
        resolved_version: "1.0.0".into(),
        archive_sha256: "ab".repeat(32),
        files_scanned: 2,
        risk_score: 0,
        verdict: "CLEAN".into(),
        findings: vec![FindingDto {
            rule_id: "T".into(),
            title: "t".into(),
            description: String::new(),
            severity: "LOW".into(),
            confidence: "High".into(),
            category: "behavioral".into(),
            engine: "static".into(),
            file_path: None,
            start_line: None,
            end_line: None,
            evidence_snippet: None,
            cve_ids: Vec::new(),
            remediation: None,
        }],
        engine_version: "test-engine".into(),
        cache_hit: false,
        usage,
    }
}

/// Spend for both channels; a zero token count omits that channel's model.
pub(super) fn usage(jev_in: u64, llm_in: u64, cpu: u64) -> ScanUsageDto {
    ScanUsageDto {
        jev: (jev_in > 0).then(|| ModelUsageDto {
            model: "sarvam-prism".into(),
            requests: 2,
            input_tokens: jev_in,
            output_tokens: jev_in / 10,
        }),
        llm: (llm_in > 0).then(|| ModelUsageDto {
            model: "deepseekv4.1-flash-1017".into(),
            requests: 1,
            input_tokens: llm_in,
            output_tokens: llm_in / 10,
        }),
        cpu_ms: cpu,
        wall_ms: cpu + 5,
    }
}
