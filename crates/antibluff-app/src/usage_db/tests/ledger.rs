//! Tests for ledger persistence, totals, recent rows, and daily history bucketing.

use chrono::{Duration, Local, TimeZone, Utc};

use super::{report, usage};
use crate::usage_db::{
    HISTORY_DAYS, history::history_at, last_spending_row, queries::record_at, recent, record,
    set_test_path, totals,
};

#[test]
fn ledger_records_and_totals_each_report() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("usage.db");
    set_test_path(Some(path));

    record(
        "npm:tiny@1.0.0",
        &report(Some(usage(1000, 400, 80))),
        Utc::now(),
    );
    record(
        "npm:tiny@1.0.0",
        &report(Some(usage(2000, 0, 50))),
        Utc::now(),
    );
    let mut cached = report(None);
    cached.cache_hit = true;
    record("npm:tiny@1.0.0", &cached, Utc::now());

    let totals = totals();
    assert_eq!(totals.scans, 3);
    assert_eq!(totals.cache_hits, 1);
    assert_eq!(totals.jev_input_tokens, 3000);
    assert_eq!(totals.jev_output_tokens, 300);
    assert_eq!(totals.llm_input_tokens, 400);
    assert_eq!(totals.cpu_ms, 130);

    let recent = recent(10);
    assert_eq!(recent.len(), 3);
    assert!(recent[0].cache_hit, "newest first");
    assert_eq!(recent[2].cpu_ms, 80, "the oldest row kept its cpu spend");

    let last = last_spending_row().expect("a spending row exists");
    assert_eq!(last.cpu_ms, 50, "the newest spending row is first");
    set_test_path(None);
}

#[test]
fn history_buckets_by_local_day_and_drops_days_outside_the_window() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("usage.db");
    let today = Local::now().date_naive();
    // Noon local time, so the day is the same on either side of UTC.
    let noon = |days_ago: i64| {
        Local
            .from_local_datetime(
                &(today - Duration::days(days_ago))
                    .and_hms_opt(12, 0, 0)
                    .unwrap(),
            )
            .unwrap()
            .with_timezone(&Utc)
    };

    record_at(
        &path,
        "npm:a@1.0.0",
        &report(Some(usage(1000, 400, 80))),
        noon(0),
    )
    .unwrap();
    let mut cached = report(None);
    cached.cache_hit = true;
    record_at(&path, "npm:a@1.0.0", &cached, noon(0)).unwrap();
    let mut blocked = report(Some(usage(0, 0, 20)));
    blocked.verdict = "MALICIOUS_OR_CRITICAL".into();
    record_at(&path, "npm:b@1.0.0", &blocked, noon(3)).unwrap();
    record_at(
        &path,
        "npm:old@1.0.0",
        &report(Some(usage(0, 0, 999))),
        noon(HISTORY_DAYS as i64),
    )
    .unwrap();

    let history = history_at(&path, today).unwrap();
    assert_eq!(
        history.days.len(),
        2,
        "the day before the window is dropped"
    );
    let (earlier, latest) = (&history.days[0], &history.days[1]);
    assert_eq!(earlier.date, today - Duration::days(3));
    assert_eq!((earlier.scans, earlier.cpu_ms), (1, 20));
    assert_eq!(latest.date, today);
    assert_eq!((latest.scans, latest.cache_hits, latest.cpu_ms), (2, 1, 80));
    assert_eq!((latest.input_tokens, latest.output_tokens), (1400, 140));
    // The verdict mix covers the whole ledger, the old row included.
    assert_eq!(
        history.verdicts,
        vec![
            ("CLEAN".to_string(), 3),
            ("MALICIOUS_OR_CRITICAL".to_string(), 1)
        ]
    );
}
