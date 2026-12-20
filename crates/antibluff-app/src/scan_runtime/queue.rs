//! Queue algebra over [`PersistedScanSession`]: splitting bundles, grouping cached
//! targets, and counting the items a job stands for.

use std::collections::HashSet;

use antibluff_ipc::{PersistedScanSession, ScanJobResponseDto};

use crate::state::SharedAppState;

use super::plumbing::scan_options;
use super::targets::target_is_on_disk;

/// Most cached targets submitted as one job. A smaller group keeps the counter moving and
/// limits what has to be resubmitted when a group fails.
pub(super) const CACHED_GROUP_SIZE: usize = 50;

/// Registry targets whose artifacts are downloaded before they can be scanned.
/// Any queue that already lists those targets downloads this many at once.
const FETCH_PARALLEL: usize = 4;

/// A queue with more than one item counts items: `total`, `completed` and `failed` are numbers
/// of targets, and a grouped job stands for as many items as it has targets. A session that is
/// a single job (an install check, an adopted job) counts that job once, however many
/// targets it carries.
fn job_units(session: &PersistedScanSession, targets: &[String]) -> usize {
    if session.total > 1 {
        targets.len().max(1)
    } else {
        1
    }
}

/// How many leading jobs are single registry specs (not an on-disk target, not a grouped
/// cache hit). Those are the downloads that can overlap. The count stops at the first job
/// that is not one of them, and never exceeds [`FETCH_PARALLEL`].
pub(super) fn parallel_fetch_width(jobs: &[Vec<String>]) -> usize {
    jobs.iter()
        .take(FETCH_PARALLEL)
        .take_while(|job| job.len() == 1 && !target_is_on_disk(&job[0]))
        .count()
}

/// Turn one job that names several registry packages into one job per package.
/// An on-disk target stays bundled: nothing is downloaded for it.
pub(super) fn split_registry_bundle(session: &mut PersistedScanSession) {
    if session.in_flight_job_id.is_some() || session.remaining_jobs.len() != 1 {
        return;
    }
    let only = &session.remaining_jobs[0];
    if only.len() < 2 || only.iter().any(|target| target_is_on_disk(target)) {
        return;
    }
    let targets = session.remaining_jobs.remove(0);
    session.total = targets.len();
    session.remaining_jobs = targets.into_iter().map(|target| vec![target]).collect();
}

/// Scan one registry target to completion on this machine. Used when several inventory
/// targets run together; progress events stay on the serial path.
pub(super) fn run_registry_job(
    state: &SharedAppState,
    targets: Vec<String>,
    trigger_source: &str,
    force_refresh: bool,
) -> Result<ScanJobResponseDto, String> {
    let Some(options) = scan_options(state, force_refresh) else {
        return Err("Failed to read scan options".to_string());
    };
    let runner = antibluff_local::runner();
    runner.scan_job(&targets, &options, trigger_source, &mut |_| {})
}

/// A job that carries several items of a queue: cached targets grouped by
/// [`group_cached_jobs`].
pub(super) fn is_grouped_job(session: &PersistedScanSession, targets: &[String]) -> bool {
    session.total > 1 && targets.len() > 1
}

/// How the job at the head of the queue reads on the activity card.
pub(super) fn head_job_summary(session: &PersistedScanSession) -> Option<String> {
    let targets = session.remaining_jobs.first()?;
    Some(if is_grouped_job(session, targets) {
        format!("{} cached items", targets.len())
    } else {
        targets.join(", ")
    })
}

/// Put the targets in `cached` at the front of the queue, grouped into jobs of up to
/// [`CACHED_GROUP_SIZE`]. Every other job keeps its place behind them, one target per job, so
/// a real scan still reports progress and lands its verdict item by item.
pub(super) fn group_cached_jobs(
    jobs: Vec<Vec<String>>,
    cached: &HashSet<String>,
) -> Vec<Vec<String>> {
    let (hits, rest): (Vec<_>, Vec<_>) = jobs
        .into_iter()
        .partition(|job| job.len() == 1 && cached.contains(&job[0]));
    let hits: Vec<String> = hits.into_iter().flatten().collect();
    let mut grouped: Vec<Vec<String>> = hits
        .chunks(CACHED_GROUP_SIZE)
        .map(<[String]>::to_vec)
        .collect();
    grouped.extend(rest);
    grouped
}

/// Ask the local result cache which queued targets it already has a report for and group
/// those.
///
/// A cached target costs one redb read, so the cache probe covers the whole queue in one
/// pass. The job in flight, if any, stays at the head. A session the user started never
/// groups: it re-scans every target instead of answering from the cache.
pub(super) fn regroup_cached_jobs(state: &SharedAppState, session: &mut PersistedScanSession) {
    if session.total <= 1 {
        return;
    }
    let Some(options) = scan_options(state, session.force_refresh) else {
        return;
    };
    if options.force_refresh {
        return;
    }
    let runner = antibluff_local::runner();
    let in_flight = usize::from(session.in_flight_job_id.is_some());
    // A target that exists on disk is scanned in place, never looked up.
    let candidates: Vec<String> = session
        .remaining_jobs
        .iter()
        .skip(in_flight)
        .filter(|job| job.len() == 1 && !target_is_on_disk(&job[0]))
        .map(|job| job[0].clone())
        .collect();
    if candidates.len() < 2 {
        return;
    }
    let cached: HashSet<String> = runner
        .cached_targets(&candidates, &options)
        .into_iter()
        .collect();
    if cached.len() < 2 {
        return;
    }
    let queued = session.remaining_jobs.split_off(in_flight);
    session
        .remaining_jobs
        .extend(group_cached_jobs(queued, &cached));
}

/// Take the finished job off the head of the queue and count the items it stood for.
pub(super) fn settle_head_job(session: &mut PersistedScanSession, failed: bool) {
    if session.remaining_jobs.is_empty() {
        return;
    }
    let targets = session.remaining_jobs.remove(0);
    let units = job_units(session, &targets);
    if failed {
        session.failed += units;
    } else {
        session.completed += units;
    }
    session.in_flight_job_id = None;
    session.recorded_job_id = None;
    session.progress = None;
}

/// Whether a finished grouped job has a report for each of the targets it was sent, in order.
/// Only then can each report be given to the right item.
pub(super) fn answers_each_target(job: &ScanJobResponseDto, targets: &[String]) -> bool {
    job.status != "failed" && job.targets == targets && job.reports.len() == targets.len()
}

/// Replace a grouped job at the head of the queue with one job per target.
///
/// The engine fails a job at the first target it cannot scan and returns no reports for the
/// rest, so one bad target would mark the whole group failed. Submitted one by one, the others
/// come straight back from the cache and only the bad one fails.
pub(super) fn split_head_job(session: &mut PersistedScanSession) {
    if session.remaining_jobs.is_empty() {
        return;
    }
    let targets = session.remaining_jobs.remove(0);
    session
        .remaining_jobs
        .splice(0..0, targets.into_iter().map(|target| vec![target]));
    session.in_flight_job_id = None;
    session.recorded_job_id = None;
    session.progress = None;
}
