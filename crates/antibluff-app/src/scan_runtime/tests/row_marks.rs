//! Tests for `ScanPhaseIndex` row-mark states across sequential, parallel, and grouped jobs.

use antibluff_ipc::{PersistedScanProgress, PersistedScanSession};

use super::super::progress::{ScanPhaseIndex, ScanTargetPhase};
use super::{item, runtime_with};

#[test]
fn row_marks_rotate_green_for_the_head_job_and_grey_for_the_rest() {
    // On-disk targets, the shape an inventory batch submits: the queue drives
    // them one at a time rather than fetching them in parallel.
    let root = std::env::temp_dir().join(format!("hz-row-marks-{}", std::process::id()));
    let msw_dir = root.join("msw");
    let left_pad_dir = root.join("left-pad");
    std::fs::create_dir_all(&msw_dir).unwrap();
    std::fs::create_dir_all(&left_pad_dir).unwrap();
    let (msw_path, left_pad_path) = (
        msw_dir.to_string_lossy().to_string(),
        left_pad_dir.to_string_lossy().to_string(),
    );
    let mut session = PersistedScanSession::enqueue(
        vec![
            vec![format!("npm:{msw_path}")],
            vec![format!("npm:{left_pad_path}")],
        ],
        "inventory_batch".to_string(),
        None,
    );
    // The engine is driving the head job: its progress snapshot has landed.
    session.progress = Some(PersistedScanProgress {
        target_summary: msw_path.clone(),
        stage: "static_analysis".to_string(),
        progress_pct: 40,
        message: "Scan status: static_analysis".to_string(),
        current_item: Some(msw_path.clone()),
        partial_findings_count: 0,
    });
    let mut state = runtime_with(vec![session]);

    let index = ScanPhaseIndex::collect(&state);
    let head = item("npm:msw@1.3.2", "msw", &[msw_path.as_str()]);
    let next = item("npm:left-pad@1.0.0", "left-pad", &[left_pad_path.as_str()]);
    let untouched = item(
        "pypi:requests==2.31.0",
        "requests",
        &["/definitely/not/installed/requests"],
    );
    assert_eq!(index.phase_for(&head), ScanTargetPhase::Scanning);
    assert_eq!(index.phase_for(&next), ScanTargetPhase::Queued);
    assert_eq!(index.phase_for(&untouched), ScanTargetPhase::Idle);

    // The session ends: every mark settles back to the ecosystem glyph.
    state.scan_sessions.clear();
    let index = ScanPhaseIndex::collect(&state);
    assert_eq!(index.phase_for(&head), ScanTargetPhase::Idle);
    assert_eq!(index.phase_for(&next), ScanTargetPhase::Idle);
}

#[test]
fn a_session_that_has_not_started_yet_is_grey_not_green() {
    // `wait_for_inventory` holds a fresh queue like this one until the disk
    // walk lists its items; its head job is queued, not being scanned.
    let session = PersistedScanSession::enqueue(
        vec![vec!["/definitely/not/started".to_string()]],
        "home_scan".to_string(),
        None,
    );
    let state = runtime_with(vec![session]);
    let index = ScanPhaseIndex::collect(&state);
    let row = item("npm:foo@1.0.0", "foo", &["/definitely/not/started"]);
    assert_eq!(index.phase_for(&row), ScanTargetPhase::Queued);
}

#[test]
fn parallel_registry_fetches_rotate_green_together() {
    // Registry-only jobs at the head of a queue are downloaded four at a
    // time, so those rows read as the ones being scanned.
    let session = PersistedScanSession::enqueue(
        vec![
            vec!["npm:one@1.0.0".to_string()],
            vec!["npm:two@1.0.0".to_string()],
            vec!["npm:three@1.0.0".to_string()],
            vec!["npm:four@1.0.0".to_string()],
            vec!["npm:five@1.0.0".to_string()],
        ],
        "tray_quick_scan".to_string(),
        None,
    );
    let state = runtime_with(vec![session]);
    let index = ScanPhaseIndex::collect(&state);
    for spec in [
        "npm:one@1.0.0",
        "npm:two@1.0.0",
        "npm:three@1.0.0",
        "npm:four@1.0.0",
    ] {
        assert_eq!(
            index.phase_for(&item(spec, "x", &[])),
            ScanTargetPhase::Scanning,
            "{spec} is one of the parallel fetches"
        );
    }
    assert_eq!(
        index.phase_for(&item("npm:five@1.0.0", "x", &[])),
        ScanTargetPhase::Queued,
        "the fifth waits for the next batch"
    );
}

#[test]
fn a_grouped_cached_job_scans_every_target_it_stands_for() {
    let mut session = PersistedScanSession::enqueue(
        vec![vec![
            "npm:one@1.0.0".to_string(),
            "npm:two@1.0.0".to_string(),
        ]],
        "scheduled_audit".to_string(),
        None,
    );
    session.total = 2;
    // A grouped job answers from the local result cache in one pass; its
    // progress snapshot covers both targets while it runs.
    session.progress = Some(PersistedScanProgress {
        target_summary: "2 items".to_string(),
        stage: "fetching".to_string(),
        progress_pct: 1,
        message: "Scan status: fetching".to_string(),
        current_item: None,
        partial_findings_count: 0,
    });
    let state = runtime_with(vec![session]);
    let index = ScanPhaseIndex::collect(&state);
    assert_eq!(
        index.phase_for(&item("npm:one@1.0.0", "one", &[])),
        ScanTargetPhase::Scanning
    );
    assert_eq!(
        index.phase_for(&item("npm:two@1.0.0", "two", &[])),
        ScanTargetPhase::Scanning
    );
}
