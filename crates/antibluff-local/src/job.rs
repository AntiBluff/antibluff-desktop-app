//! Async scan-job execution and synchronous progress-event pumping.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use antibluff_core::{
    ResultCache, ScanProgressCallback, ScanProgressUpdate, ScanReport, ScanStage, TargetSpec,
};
use antibluff_engine::ScanPipeline;
use antibluff_ipc::{
    ScanJobResponseDto, ScanOptionsDto, ScanReportDto, ScanSseEventDto, verdict_allows,
};
use chrono::{DateTime, Utc};
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::cache::{cache_key, load_cached_report, rescore_cached_report};
use crate::dto::{engine_scan_options, progress_event, report_to_dto, verdict_rank};

/// Maximum number of upcoming registry targets speculatively prefetched while the current
/// target runs Stages 2–4.
const PREFETCH_LOOKAHEAD: usize = 2;

/// What the spawned scan task sends the calling thread: progress events, then one outcome.
pub(crate) enum PumpMessage {
    /// A progress event to forward to the caller's callback.
    Event(ScanSseEventDto),
    /// The job's final result, or its failure message.
    Done(Result<ScanJobResponseDto, String>),
}

/// Inputs bundled for one background scan job.
pub(crate) struct JobParams {
    pub pipeline: Arc<ScanPipeline>,
    pub cache: ResultCache,
    pub job_id: Uuid,
    pub targets: Vec<String>,
    pub options: ScanOptionsDto,
    pub trigger_source: String,
    pub started_at: DateTime<Utc>,
    pub engine_version: &'static str,
    pub skills_digest: String,
}

/// Run the per-target loop on the runtime and feed events into `tx`.
///
/// When a job carries multiple targets, upcoming uncached registry specs are speculatively
/// prefetched into the fetcher's artifact cache while the current target executes Stages 2–4.
pub(crate) async fn run_job(
    params: JobParams,
    tx: Sender<PumpMessage>,
) -> Result<ScanJobResponseDto, String> {
    let mut reports: Vec<ScanReportDto> = Vec::new();
    let mut overall_verdict = String::new();
    let mut max_risk_score = 0u32;
    let mut failed_message: Option<String> = None;

    let mut prefetches: VecDeque<JoinHandle<()>> = VecDeque::new();
    let mut next_prefetch_idx: usize = 1;

    for (idx, target) in params.targets.iter().enumerate() {
        while next_prefetch_idx < params.targets.len()
            && next_prefetch_idx <= idx + PREFETCH_LOOKAHEAD
        {
            if let Some(handle) = maybe_spawn_prefetch(&params, &params.targets[next_prefetch_idx])
            {
                prefetches.push_back(handle);
            }
            next_prefetch_idx += 1;
        }

        match scan_target(&params, target, &tx).await {
            Ok(report) => {
                let verdict_label = report.verdict.to_string();
                if verdict_rank(&verdict_label) > verdict_rank(&overall_verdict) {
                    overall_verdict = verdict_label;
                }
                max_risk_score = max_risk_score.max(report.risk_score);
                reports.push(report_to_dto(report, params.engine_version));
            }
            Err(err) => {
                failed_message = Some(err);
                break;
            }
        }
    }

    for handle in prefetches {
        handle.abort();
    }

    let completed_at = Utc::now();
    let succeeded = failed_message.is_none();
    let status = if succeeded { "completed" } else { "failed" };
    let allow_installation =
        succeeded && verdict_allows(&overall_verdict, params.options.block_on_suspicious);
    let overall_verdict = (!overall_verdict.is_empty()).then_some(overall_verdict);

    Ok(ScanJobResponseDto {
        id: params.job_id,
        trigger_source: params.trigger_source,
        targets: params.targets,
        options: params.options,
        status: status.to_string(),
        current_stage: status.to_string(),
        progress_pct: 100,
        current_item: None,
        overall_verdict,
        max_risk_score,
        allow_installation,
        reports,
        error_message: failed_message,
        created_at: params.started_at,
        completed_at: Some(completed_at),
    })
}

/// Scan one target, serving and rescoring a same-epoch cache hit when allowed.
async fn scan_target(
    params: &JobParams,
    target: &str,
    tx: &Sender<PumpMessage>,
) -> Result<ScanReport, String> {
    let spec = TargetSpec::parse(target).map_err(|err| err.to_string())?;

    let cached = (!params.options.force_refresh)
        .then(|| {
            load_cached_report(
                &params.cache,
                target,
                &params.options,
                &params.skills_digest,
            )
        })
        .flatten();
    if let Some(mut cached) = cached {
        rescore_cached_report(&mut cached);
        return Ok(cached);
    }

    let engine_options = engine_scan_options(&params.options);
    let progress_tx = Mutex::new(tx.clone());
    let current_item = spec.name.clone();
    let job_id = params.job_id;
    let progress: ScanProgressCallback = Arc::new(move |update: ScanProgressUpdate| {
        // Best-effort: a dropped receiver or a poisoned lock just skips one
        // progress event; the scan result itself is delivered separately.
        if let Ok(guard) = progress_tx.lock() {
            let _ = guard.send(PumpMessage::Event(progress_event(
                job_id,
                &update,
                Some(current_item.clone()),
            )));
        }
    });

    let report = params
        .pipeline
        .execute_with_progress(&spec, &engine_options, Some(&progress))
        .await
        .map_err(|err| format!("{target}: {err:#}"))?;

    params.cache.insert_json(
        &cache_key(target, &params.options, &params.skills_digest),
        &report,
    );

    let _ = tx.send(PumpMessage::Event(progress_event(
        params.job_id,
        &ScanProgressUpdate {
            stage: ScanStage::Completed,
            progress_pct: 100,
            message: format!(
                "Completed scan of {}@{} -> verdict {} (score {}/100)",
                report.resolved_name, report.resolved_version, report.verdict, report.risk_score
            ),
            current_item: Some(report.resolved_name.clone()),
            partial_findings_count: report.findings.len(),
        },
        Some(report.resolved_name.clone()),
    )));

    Ok(report)
}

/// Best-effort speculative tarball prefetch for an upcoming registry target.
/// Skips local paths and targets that already have a same-epoch cached report.
fn maybe_spawn_prefetch(params: &JobParams, target: &str) -> Option<JoinHandle<()>> {
    let spec = TargetSpec::parse(target).ok()?;
    if spec.local_path.is_some() {
        return None;
    }
    if !params.options.force_refresh
        && load_cached_report(
            &params.cache,
            target,
            &params.options,
            &params.skills_digest,
        )
        .is_some()
    {
        return None;
    }
    let pipeline = Arc::clone(&params.pipeline);
    Some(tokio::spawn(async move {
        let _ = pipeline.fetcher.fetch(&spec).await;
    }))
}

/// Deliver the events while the job runs, then hand back its outcome.
pub(crate) fn pump(
    rx: Receiver<PumpMessage>,
    on_event: &mut dyn FnMut(&ScanSseEventDto),
) -> Result<ScanJobResponseDto, String> {
    loop {
        match rx.recv() {
            Ok(PumpMessage::Event(event)) => on_event(&event),
            Ok(PumpMessage::Done(outcome)) => return outcome,
            Err(_) => return Err("the scan task ended without a result".to_string()),
        }
    }
}
