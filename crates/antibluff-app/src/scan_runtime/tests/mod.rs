//! Unit tests for the scan runtime: queue algebra, progress derivation, report
//! application, and record persistence.

mod progress;
mod queue;
mod reporting;
mod row_marks;
mod targets;

use crate::state::RuntimeAppState;
use antibluff_ipc::{
    AppPersistedConfig, DiscoveredItem, DiscoveredKind, FindingDto, ItemLocation,
    PersistedScanSession, PersistedUi, ScanJobResponseDto, ScanOptionsDto, ScanReportDto,
    ScanSseEventDto,
};
use chrono::Utc;
use std::collections::{HashMap, HashSet};

/// A job row with these targets, trigger, and status, carrying no reports.
pub(super) fn job(targets: Vec<String>, trigger: &str, status: &str) -> ScanJobResponseDto {
    ScanJobResponseDto {
        id: uuid::Uuid::new_v4(),
        trigger_source: trigger.to_string(),
        targets,
        options: ScanOptionsDto::default(),
        status: status.to_string(),
        current_stage: "static_analysis".to_string(),
        progress_pct: 40,
        current_item: None,
        overall_verdict: None,
        max_risk_score: 0,
        allow_installation: true,
        reports: Vec::new(),
        error_message: None,
        created_at: Utc::now(),
        completed_at: None,
    }
}

/// A report for `name` with `verdict`; a non-zero score carries exactly one finding.
pub(super) fn report(name: &str, verdict: &str, score: u32) -> ScanReportDto {
    ScanReportDto {
        scanned_at: Utc::now(),
        resolved_name: name.to_string(),
        resolved_version: "1.0.0".to_string(),
        archive_sha256: "ab".repeat(32),
        files_scanned: 3,
        risk_score: score,
        verdict: verdict.to_string(),
        findings: if score > 0 {
            vec![FindingDto {
                rule_id: "TEST-001".into(),
                title: "test finding".into(),
                description: String::new(),
                severity: "HIGH".into(),
                confidence: "High".into(),
                category: "behavioral".into(),
                engine: "static".into(),
                file_path: Some("index.js".into()),
                start_line: Some(1),
                end_line: None,
                evidence_snippet: None,
                cve_ids: Vec::new(),
                remediation: None,
            }]
        } else {
            Vec::new()
        },
        engine_version: "test-engine".to_string(),
        cache_hit: false,
        usage: None,
    }
}

/// A discovered npm item with `spec` and one install location per entry of `paths`.
pub(super) fn item(spec: &str, name: &str, paths: &[&str]) -> DiscoveredItem {
    let locations: Vec<ItemLocation> = paths
        .iter()
        .map(|p| ItemLocation::new((*p).to_string(), "test", "1.0.0"))
        .collect();
    DiscoveredItem {
        kind: DiscoveredKind::NpmPackage,
        name: name.to_string(),
        version: "1.0.0".to_string(),
        source_label: "test".to_string(),
        location_path: paths.first().map(|p| (*p).to_string()).unwrap_or_default(),
        scan_spec: spec.to_string(),
        last_verdict: None,
        last_risk_score: None,
        last_scanned_at: None,
        content_hash: None,
        findings: Vec::new(),
        locations,
    }
}

/// A running-stage event for `item` at `pct` with `findings` partial findings.
pub(super) fn running_event(stage: &str, pct: u8, item: &str, findings: usize) -> ScanSseEventDto {
    ScanSseEventDto {
        scan_id: uuid::Uuid::new_v4(),
        status: "running".to_string(),
        stage: stage.to_string(),
        progress_pct: pct,
        message: format!("Scan status: {stage}"),
        current_item: Some(item.to_string()),
        partial_findings_count: findings,
        final_result: None,
    }
}

/// A home scan that has finished 372 of 15,253 items and is on the 373rd.
pub(super) fn home_scan_in_progress() -> PersistedScanSession {
    let mut session = PersistedScanSession::enqueue(
        vec![
            vec!["obsidian:copilot@4.0.19".to_string()],
            vec!["obsidian:obsidian-excalidraw-plugin@2.29.2".to_string()],
        ],
        "home_scan".to_string(),
        None,
    );
    session.total = 15_253;
    session.completed = 372;
    session
}

/// A runtime state holding exactly these scan sessions, inventory already settled.
pub(super) fn runtime_with(sessions: Vec<PersistedScanSession>) -> RuntimeAppState {
    RuntimeAppState {
        config: AppPersistedConfig::default(),
        discovered_items: Vec::new(),
        inventory_settled: true,
        loaded_sources: HashSet::new(),
        loading_sources: HashSet::new(),
        recent_scans: Vec::new(),
        active_scan: None,
        discovery: None,
        scan_busy: true,
        scan_sessions: sessions,
        item_records: HashMap::new(),
        interception_log: Vec::new(),
        ui: PersistedUi::default(),
        status_banner: String::new(),
        audit_schedule_error: String::new(),
        update_in_flight: false,
        update_error: String::new(),
        model_test_result: None,
        jev_models: crate::state::ModelCatalog::default(),
        llm_models: crate::state::ModelCatalog::default(),
        local_servers: crate::state::LocalServersSnapshot::default(),
        usage_totals: crate::usage_db::UsageTotals::default(),
        last_spending_scan: None,
        usage_history: crate::usage_db::UsageHistory::default(),
        live_prices: None,
        skills_snapshot: None,
        bring_to_front_requested: false,
    }
}

/// One single-target job per spec.
pub(super) fn singles(specs: &[&str]) -> Vec<Vec<String>> {
    specs.iter().map(|spec| vec![(*spec).to_string()]).collect()
}

/// The specs as a hash set, the shape a cache-probe result comes back in.
pub(super) fn set(specs: &[&str]) -> HashSet<String> {
    specs.iter().map(|spec| (*spec).to_string()).collect()
}
