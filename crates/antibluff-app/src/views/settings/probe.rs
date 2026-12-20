//! Connection probing for both Stage-4 auditors and probe spend recording.

use crate::state::SharedAppState;
use antibluff_ipc::{ModelUsageDto, ScanReportDto, ScanUsageDto};
use chrono::Utc;

/// Runs on a background thread: probe, record the probe's spend, publish the result.
pub(super) fn test_connections(state: &SharedAppState) {
    let runner = antibluff_local::runner();
    if let Ok(mut guard) = state.lock() {
        guard.model_test_result = Some("Testing…".to_string());
        guard.status_banner = "Testing audit model connections…".to_string();
    }
    crate::state::persist_runtime_async(state);

    let probes = runner.test_auditors();
    let mut lines = Vec::new();
    let mut probe_reports = Vec::new();
    for probe in &probes {
        let line = if !probe.configured {
            format!("{} off", probe.auditor)
        } else if probe.ok {
            format!("{} OK", probe.auditor)
        } else {
            format!("{} failed: {}", probe.auditor, probe.message)
        };
        lines.push(line);
        // The probe is a real billed request: record its spend like any audit.
        if probe.input_tokens > 0 || probe.output_tokens > 0 || probe.requests > 0 {
            probe_reports.push(probe_report(probe));
        }
    }
    let now = Utc::now();
    for report in &probe_reports {
        crate::usage_db::record("settings:connection-test", report, now);
    }
    let result = lines.join("  ·  ");
    if let Ok(mut guard) = state.lock() {
        guard.model_test_result = Some(result);
        guard.status_banner = "Audit model test finished.".to_string();
        guard.usage_totals = crate::usage_db::totals();
        guard.last_spending_scan = crate::usage_db::last_spending_row();
        guard.usage_history = crate::usage_db::history();
    }
    crate::state::persist_runtime_async(state);
}

/// A ledger row for a probe's spend. The tokens are the probe's; nothing else is claimed.
fn probe_report(probe: &antibluff_local::AuditorProbe) -> ScanReportDto {
    let is_jev = probe.auditor == "Jev";
    let spend = ModelUsageDto {
        model: probe.model.clone(),
        requests: probe.requests,
        input_tokens: probe.input_tokens,
        output_tokens: probe.output_tokens,
    };
    let (jev, llm) = if is_jev {
        (Some(spend), None)
    } else {
        (None, Some(spend))
    };
    ScanReportDto {
        scanned_at: Utc::now(),
        resolved_name: "connection-test".to_string(),
        resolved_version: "1.0.0".to_string(),
        archive_sha256: String::new(),
        files_scanned: 0,
        risk_score: 0,
        verdict: "CLEAN".to_string(),
        findings: Vec::new(),
        engine_version: String::new(),
        cache_hit: false,
        usage: Some(ScanUsageDto {
            jev,
            llm,
            cpu_ms: 0,
            wall_ms: 0,
        }),
    }
}
