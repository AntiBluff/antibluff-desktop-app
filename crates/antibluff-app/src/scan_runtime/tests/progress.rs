//! Tests for batch progress scaling, front-session card tracking, and startup inventory wait.

use antibluff_ipc::{PersistedScanSession, ScanSseEventDto};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::super::{
    engine::wait_for_inventory,
    progress::{active_from_session, is_front_session, remember_progress, upsert_session},
};
use super::{home_scan_in_progress, running_event, runtime_with};

#[test]
fn batch_session_progress_scales_across_total_items() {
    let mut session = PersistedScanSession::enqueue(
        vec![
            vec!["pypi:PyQt6_sip==13.10.0".to_string()],
            vec!["pypi:idna==3.11".to_string()],
        ],
        "inventory_batch".to_string(),
        None,
    );
    session.total = 151;
    session.completed = 145;

    let ev = ScanSseEventDto {
        scan_id: uuid::Uuid::new_v4(),
        status: "running".to_string(),
        stage: "fetching".to_string(),
        progress_pct: 5,
        message: "Scan status: fetching".to_string(),
        current_item: Some("pypi:PyQt6_sip==13.10.0".to_string()),
        partial_findings_count: 0,
        final_result: None,
    };
    remember_progress(&mut session, &ev);
    let active = active_from_session(&session);
    // 146/151 rounds up to 97, the same way the activity card rounds.
    assert_eq!(active.progress_pct, 97);
    assert_eq!(
        active.current_item.as_deref(),
        Some("146/151 · pypi:PyQt6_sip==13.10.0")
    );
}

#[test]
fn batch_percent_matches_the_counter_the_activity_card_shows() {
    let mut session = PersistedScanSession::enqueue(
        vec![vec!["npm:msw@1.3.2".to_string()]],
        "inventory_batch".to_string(),
        None,
    );
    session.total = 15_172;
    session.completed = 12_895;

    let ev = ScanSseEventDto {
        scan_id: uuid::Uuid::new_v4(),
        status: "running".to_string(),
        stage: "llm_audit".to_string(),
        progress_pct: 40,
        message: "Scan status: llm_audit".to_string(),
        current_item: Some("msw@1.3.2".to_string()),
        partial_findings_count: 0,
        final_result: None,
    };
    remember_progress(&mut session, &ev);
    let active = active_from_session(&session);
    // 12,896 / 15,172 is 84.998%. Truncating the completed count showed 84
    // next to a percent that had rounded up to 85.
    assert_eq!(active.progress_pct, 85);
    assert_eq!(
        active.current_item.as_deref(),
        Some("12896/15172 · msw@1.3.2")
    );
}

#[test]
fn activity_card_stays_on_the_front_session_while_another_reports_progress() {
    let mut home = home_scan_in_progress();
    remember_progress(
        &mut home,
        &running_event("llm_audit", 60, "copilot@4.0.19", 0),
    );
    // A job the service started by itself, adopted at launch as a second session.
    let mut reevaluation = PersistedScanSession::enqueue(
        vec![vec!["npm:wget@1.25.0".to_string()]],
        "reevaluation".to_string(),
        None,
    );
    let mut guard = runtime_with(vec![home.clone(), reevaluation.clone()]);
    upsert_session(&mut guard, &home);

    remember_progress(
        &mut reevaluation,
        &running_event("llm_audit", 27, "wget@1.25.0", 12),
    );
    upsert_session(&mut guard, &reevaluation);

    let shown = guard.active_scan.as_ref().expect("a scan is on the card");
    assert_eq!(shown.trigger_source, "home_scan");
    assert_eq!(
        shown.current_item.as_deref(),
        Some("373/15253 · copilot@4.0.19")
    );
    assert_eq!(shown.progress_pct, 3);
    assert!(is_front_session(&guard, &home));
    assert!(!is_front_session(&guard, &reevaluation));
    // The second session's progress is still recorded, ready to show once it is in front.
    let stored = guard.scan_sessions[1].progress.as_ref().unwrap();
    assert_eq!(stored.current_item.as_deref(), Some("wget@1.25.0"));
    assert_eq!(stored.partial_findings_count, 12);
}

#[test]
fn a_queue_waits_for_the_startup_disk_walk_and_a_single_job_does_not() {
    let mut unsettled = runtime_with(Vec::new());
    unsettled.inventory_settled = false;
    let state = Arc::new(Mutex::new(unsettled));
    let queue = home_scan_in_progress();
    let install_check = PersistedScanSession::enqueue(
        vec![vec!["npm:left-pad@1.3.0".to_string()]],
        "shim".to_string(),
        None,
    );

    // The single job goes ahead; the queue gives up only at its limit.
    assert!(!wait_for_inventory(
        &state,
        &install_check,
        Duration::from_secs(60)
    ));
    assert!(!wait_for_inventory(
        &state,
        &queue,
        Duration::from_millis(150)
    ));

    let walk = state.clone();
    let finished = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        walk.lock().unwrap().inventory_settled = true;
    });
    assert!(wait_for_inventory(&state, &queue, Duration::from_secs(60)));
    assert!(state.lock().unwrap().inventory_settled);
    finished.join().unwrap();
}
