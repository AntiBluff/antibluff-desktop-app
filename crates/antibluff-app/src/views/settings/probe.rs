//! Connection probing for both Stage-4 auditors and probe spend recording.

use super::actions::rebuild_engine_from_state;
use crate::state::SharedAppState;
use antibluff_ipc::{ModelUsageDto, ScanReportDto, ScanUsageDto};
use antibluff_local::{AuditorProbe, LocalRunner};
use chrono::Utc;
use std::path::PathBuf;

/// Runs on a background thread: rebuild and install the runner from the persisted
/// settings, then probe that exact runner so the test never races against an older
/// endpoint or API key.
pub(super) fn rebuild_and_test_connections(state: &SharedAppState) {
    rebuild_and_test_connections_in(state, None);
}

/// Same as [`rebuild_and_test_connections`], with an optional cache-directory override
/// for tests.
pub(super) fn rebuild_and_test_connections_in(
    state: &SharedAppState,
    cache_dir_override: Option<PathBuf>,
) {
    if let Ok(mut guard) = state.lock() {
        guard.model_test_result = Some("Testing...".to_string());
        guard.status_banner =
            "Applying settings and testing audit model connections...".to_string();
    }
    crate::state::persist_runtime_async(state);

    let runner = match rebuild_engine_from_state(state, cache_dir_override) {
        Ok(runner) => runner,
        Err(err) => {
            if let Ok(mut guard) = state.lock() {
                guard.model_test_result = Some(format!("Failed to apply settings: {err}"));
            }
            crate::state::persist_runtime_async(state);
            return;
        }
    };

    test_connections_with_runner(state, &runner);
}

/// Probe the provided `runner`, record any live spend, and publish the formatted summary.
pub(super) fn test_connections_with_runner(state: &SharedAppState, runner: &LocalRunner) {
    if let Ok(mut guard) = state.lock() {
        guard.model_test_result = Some("Testing...".to_string());
        guard.status_banner = "Testing audit model connections...".to_string();
    }
    crate::state::persist_runtime_async(state);

    let probes = runner.test_auditors();
    let mut probe_reports = Vec::new();
    for probe in &probes {
        // The probe is a real billed request: record its spend like any audit.
        if probe.input_tokens > 0 || probe.output_tokens > 0 || probe.requests > 0 {
            probe_reports.push(probe_report(probe));
        }
    }
    let now = Utc::now();
    for report in &probe_reports {
        crate::usage_db::record("settings:connection-test", report, now);
    }
    let result = format_probe_summary(&probes);
    if let Ok(mut guard) = state.lock() {
        guard.model_test_result = Some(result);
        guard.status_banner = "Audit model test finished.".to_string();
        guard.usage_totals = crate::usage_db::totals();
        guard.last_spending_scan = crate::usage_db::last_spending_row();
        guard.usage_history = crate::usage_db::history();
    }
    crate::state::persist_runtime_async(state);
}

/// Format elapsed probe latency cleanly for the Settings summary line.
pub(super) fn format_latency_ms(latency_ms: u64) -> String {
    if latency_ms < 1_000 {
        format!("{latency_ms} ms")
    } else {
        format!("{:.1} s", latency_ms as f64 / 1_000.0)
    }
}

/// Format per-auditor probe status, latency, and concise failure details for the Settings UI.
pub(super) fn format_probe_summary(probes: &[AuditorProbe]) -> String {
    probes
        .iter()
        .map(|probe| {
            if !probe.configured {
                format!("{} off", probe.auditor)
            } else if probe.ok {
                format!(
                    "{} OK ({})",
                    probe.auditor,
                    format_latency_ms(probe.latency_ms)
                )
            } else if probe.latency_ms > 0 {
                format!(
                    "{} failed ({}): {}",
                    probe.auditor,
                    format_latency_ms(probe.latency_ms),
                    probe.message
                )
            } else {
                format!("{} failed: {}", probe.auditor, probe.message)
            }
        })
        .collect::<Vec<_>>()
        .join("  ·  ")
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
