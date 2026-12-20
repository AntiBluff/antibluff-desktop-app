//! Translation between engine domain types and IPC wire DTOs.

use antibluff_core::{ScanOptions, ScanProgressUpdate, ScanReport};
use antibluff_ipc::{
    FindingDto, ModelUsageDto, ScanOptionsDto, ScanReportDto, ScanSseEventDto, ScanUsageDto,
};
use uuid::Uuid;

/// The verdict order for a job's overall verdict: the worst of its reports.
pub(crate) fn verdict_rank(verdict: &str) -> u8 {
    match verdict {
        "MALICIOUS_OR_CRITICAL" => 4,
        "SUSPICIOUS" => 3,
        "LOW_RISK" => 2,
        "CLEAN" => 1,
        _ => 0,
    }
}

/// Translate the app's scan options into the engine's, always enabling registry metadata.
pub(crate) fn engine_scan_options(options: &ScanOptionsDto) -> ScanOptions {
    ScanOptions {
        enable_cve: options.enable_cve,
        enable_static: options.enable_static,
        enable_binary: options.enable_binary,
        enable_ghidra: options.enable_ghidra,
        enable_llm: options.enable_llm,
        enable_registry_metadata: true,
        force_refresh: options.force_refresh,
        block_on_suspicious: options.block_on_suspicious,
    }
}

/// Adapt a `ScanProgressUpdate` into the SSE event shape the app's views consume.
pub(crate) fn progress_event(
    scan_id: Uuid,
    update: &ScanProgressUpdate,
    current_item: Option<String>,
) -> ScanSseEventDto {
    ScanSseEventDto {
        scan_id,
        status: "running".to_string(),
        stage: update.stage.to_string(),
        progress_pct: update.progress_pct,
        message: update.message.clone(),
        current_item: update.current_item.clone().or(current_item),
        partial_findings_count: update.partial_findings_count,
        final_result: None,
    }
}

/// Convert an engine report into the wire DTO the app consumes, stamped with the engine build.
pub(crate) fn report_to_dto(report: ScanReport, engine_version: &str) -> ScanReportDto {
    ScanReportDto {
        scanned_at: report.scanned_at,
        resolved_name: report.resolved_name,
        resolved_version: report.resolved_version,
        archive_sha256: report.archive_sha256,
        files_scanned: report.files_scanned,
        risk_score: report.risk_score,
        verdict: report.verdict.to_string(),
        findings: report
            .findings
            .into_iter()
            .map(|finding| FindingDto {
                rule_id: finding.rule_id,
                title: finding.title,
                description: finding.description,
                severity: finding.severity.to_string(),
                confidence: finding.confidence.to_string(),
                category: finding.category.to_string(),
                engine: finding.engine.to_string(),
                file_path: finding.file_path,
                start_line: finding.start_line,
                end_line: finding.end_line,
                evidence_snippet: finding.evidence_snippet,
                cve_ids: finding.cve_ids,
                remediation: finding.remediation,
            })
            .collect(),
        engine_version: engine_version.to_string(),
        cache_hit: report.cache_hit,
        usage: report.usage.map(|usage| ScanUsageDto {
            jev: usage.jev.map(|spend| ModelUsageDto {
                model: spend.model,
                requests: spend.requests,
                input_tokens: spend.input_tokens,
                output_tokens: spend.output_tokens,
            }),
            llm: usage.llm.map(|spend| ModelUsageDto {
                model: spend.model,
                requests: spend.requests,
                input_tokens: spend.input_tokens,
                output_tokens: spend.output_tokens,
            }),
            cpu_ms: usage.cpu_ms,
            wall_ms: usage.wall_ms,
        }),
    }
}
