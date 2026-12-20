//! Tests for queue algebra: parallel width, bundle splitting, deduplication,
//! scan options, cached-target grouping, and group fallback splitting.

use antibluff_ipc::PersistedScanSession;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use super::super::{
    api::dedupe_scan_targets,
    plumbing::scan_options,
    progress::active_from_session,
    queue::{
        CACHED_GROUP_SIZE, answers_each_target, group_cached_jobs, is_grouped_job,
        parallel_fetch_width, settle_head_job, split_head_job, split_registry_bundle,
    },
};
use super::{job, report, runtime_with, set, singles};

#[test]
fn inventory_downloads_overlap_until_a_local_path_or_a_group() {
    let jobs = vec![
        vec!["brew:curl".into()],
        vec!["brew:z3".into()],
        vec!["pypi:requests".into()],
        vec!["npm:left-pad".into()],
        vec!["brew:hwloc".into()],
    ];
    assert_eq!(parallel_fetch_width(&jobs), 4);
    let with_upload = vec![
        vec!["brew:curl".into()],
        vec!["/tmp".into()],
        vec!["brew:z3".into()],
    ];
    assert_eq!(parallel_fetch_width(&with_upload), 1);
    let grouped = vec![vec!["brew:curl".into(), "brew:z3".into()]];
    assert_eq!(parallel_fetch_width(&grouped), 0);
}

#[test]
fn a_multi_target_registry_job_is_split_so_downloads_overlap() {
    let mut session = PersistedScanSession::enqueue(
        vec![vec![
            "npm:left-pad".into(),
            "pypi:requests".into(),
            "brew:curl".into(),
        ]],
        "tray_quick_scan".into(),
        None,
    );
    split_registry_bundle(&mut session);
    assert_eq!(session.total, 3);
    assert_eq!(parallel_fetch_width(&session.remaining_jobs), 3);

    let mut upload = PersistedScanSession::enqueue(
        vec![vec!["/tmp".into(), "brew:curl".into()]],
        "home_scan".into(),
        None,
    );
    split_registry_bundle(&mut upload);
    assert_eq!(upload.remaining_jobs.len(), 1);
}

#[test]
fn inventory_targets_are_deduped_before_submission() {
    let deduped = dedupe_scan_targets(vec![
        "pypi:lark-parser==0.12.0".to_string(),
        "npm:openai@4.0.0".to_string(),
        " pypi:lark-parser==0.12.0 ".to_string(),
        "".to_string(),
        "npm:openai@4.0.0".to_string(),
    ]);
    assert_eq!(
        deduped,
        vec![
            "pypi:lark-parser==0.12.0".to_string(),
            "npm:openai@4.0.0".to_string()
        ]
    );
}

#[test]
fn a_session_the_user_started_asks_for_a_fresh_scan() {
    let state = Arc::new(Mutex::new(runtime_with(Vec::new())));
    // The config default lets the automated paths answer from the local result cache.
    assert!(!scan_options(&state, false).unwrap().force_refresh);
    // A user-run scan re-scans its targets instead of replaying a cached report.
    assert!(scan_options(&state, true).unwrap().force_refresh);
}

#[test]
fn cached_targets_are_grouped_ahead_of_the_ones_that_need_a_scan() {
    let jobs = singles(&["npm:a@1", "npm:new@1", "npm:b@1", "npm:c@1", "npm:new@2"]);

    let grouped = group_cached_jobs(jobs, &set(&["npm:a@1", "npm:b@1", "npm:c@1"]));

    assert_eq!(
        grouped,
        vec![
            vec![
                "npm:a@1".to_string(),
                "npm:b@1".to_string(),
                "npm:c@1".to_string()
            ],
            vec!["npm:new@1".to_string()],
            vec!["npm:new@2".to_string()],
        ]
    );
}

#[test]
fn a_cached_group_holds_at_most_the_group_size() {
    let specs: Vec<String> = (0..CACHED_GROUP_SIZE * 2 + 3)
        .map(|n| format!("npm:pkg{n}@1.0.0"))
        .collect();
    let jobs: Vec<Vec<String>> = specs.iter().map(|spec| vec![spec.clone()]).collect();
    let cached: HashSet<String> = specs.iter().cloned().collect();

    let grouped = group_cached_jobs(jobs, &cached);

    let sizes: Vec<usize> = grouped.iter().map(Vec::len).collect();
    assert_eq!(sizes, vec![CACHED_GROUP_SIZE, CACHED_GROUP_SIZE, 3]);
    let flat: Vec<String> = grouped.into_iter().flatten().collect();
    assert_eq!(flat, specs, "every target is kept, in its original order");
}

#[test]
fn a_grouped_job_counts_one_item_per_target() {
    let mut session = PersistedScanSession::enqueue(
        singles(&["npm:a@1", "npm:b@1", "npm:c@1", "npm:new@1"]),
        "home_scan".to_string(),
        None,
    );
    session.remaining_jobs = group_cached_jobs(
        std::mem::take(&mut session.remaining_jobs),
        &set(&["npm:a@1", "npm:b@1", "npm:c@1"]),
    );
    assert_eq!(session.total, 4);
    let head = session.remaining_jobs[0].clone();
    assert!(is_grouped_job(&session, &head));
    assert_eq!(
        active_from_session(&session).current_item.as_deref(),
        Some("1/4 · 3 cached items")
    );

    settle_head_job(&mut session, false);

    assert_eq!((session.completed, session.failed), (3, 0));
    assert_eq!(
        active_from_session(&session).current_item.as_deref(),
        Some("4/4 · npm:new@1")
    );

    settle_head_job(&mut session, true);

    assert_eq!((session.completed, session.failed), (3, 1));
    assert!(session.remaining_jobs.is_empty());
    assert_eq!(session.completed + session.failed, session.total);
}

#[test]
fn a_multi_target_job_that_is_the_whole_session_counts_once() {
    // An install check: one job, several packages, `total` of 1.
    let mut session = PersistedScanSession::enqueue(
        vec![vec!["npm:a@1".to_string(), "npm:b@1".to_string()]],
        "shim".to_string(),
        None,
    );
    let head = session.remaining_jobs[0].clone();
    assert!(!is_grouped_job(&session, &head));
    assert_eq!(
        active_from_session(&session).target_summary,
        "npm:a@1, npm:b@1"
    );

    settle_head_job(&mut session, false);

    assert_eq!((session.completed, session.total), (1, 1));
}

#[test]
fn a_group_that_cannot_be_applied_is_resubmitted_one_target_at_a_time() {
    let mut session = PersistedScanSession::enqueue(
        singles(&["npm:a@1", "npm:gone@1", "npm:new@1"]),
        "home_scan".to_string(),
        None,
    );
    session.remaining_jobs = group_cached_jobs(
        std::mem::take(&mut session.remaining_jobs),
        &set(&["npm:a@1", "npm:gone@1"]),
    );
    session.in_flight_job_id = Some(uuid::Uuid::new_v4());
    let sent = session.remaining_jobs[0].clone();

    // The service gave up at `npm:gone@1`: no reports at all.
    let failed = job(sent.clone(), "home_scan", "failed");
    assert!(!answers_each_target(&failed, &sent));
    // A job that finished with a report missing cannot be applied by position either.
    let mut short = job(sent.clone(), "home_scan", "completed");
    short.reports = vec![report("a", "CLEAN", 0)];
    assert!(!answers_each_target(&short, &sent));
    let mut whole = job(sent.clone(), "home_scan", "completed");
    whole.reports = vec![report("a", "CLEAN", 0), report("gone", "CLEAN", 0)];
    assert!(answers_each_target(&whole, &sent));

    split_head_job(&mut session);

    assert_eq!(
        session.remaining_jobs,
        singles(&["npm:a@1", "npm:gone@1", "npm:new@1"])
    );
    assert_eq!(
        (session.completed, session.failed),
        (0, 0),
        "nothing counted yet"
    );
    assert_eq!(
        session.in_flight_job_id, None,
        "the failed job is not followed again"
    );
}
