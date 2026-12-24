//! The in-process engine runner and its process-wide singleton handle.

use std::sync::{Arc, Mutex, OnceLock, mpsc};

use antibluff_core::ResultCache;
use antibluff_engine::ScanPipeline;
use antibluff_ipc::{
    APP_NAME_SLUG, AppPersistedConfig, FindingDto, JevSettings, LlmSettings, PromptSettings,
    ScanJobResponseDto, ScanOptionsDto, ScanReportDto, ScanSseEventDto, SkillSettings,
    verdict_allows,
};
use anyhow::{Context, Result};
use chrono::Utc;
use uuid::Uuid;

use crate::cache::{
    cache_key, is_pinned_registry_spec, is_target_cached, is_warm_cache_eligible,
    load_cached_report, pinned_spec_matches_report, rescore_cached_report,
};
use crate::config::EngineSettings;
use crate::dto::{report_to_dto, verdict_rank};
use crate::job::{JobParams, PumpMessage, pump, run_job};
use crate::pipeline::build_pipeline;
use crate::probes::{AuditorProbe, test_jev, test_llm};

/// Result of a fast-path warm-cache lookup for pre-install targets.
#[derive(Debug, Clone)]
pub struct CachedVerdictLookup {
    /// Rescored reports for targets that hit the same-epoch cache.
    pub hits: Vec<ScanReportDto>,
    /// Targets that were either unpinned or not present in the cache.
    pub missing: Vec<String>,
    /// Worst verdict across `hits` (`None` when `hits` is empty).
    pub worst_verdict: Option<String>,
    /// Maximum risk score across `hits`.
    pub max_risk_score: u32,
    /// `true` when every cached hit is allowed under the caller's `block_on_suspicious` option.
    pub hits_allowed: bool,
    /// All findings across `hits`.
    pub findings: Vec<FindingDto>,
}

/// One engine instance in the app process: the pipeline, its report cache, and its runtime.
pub struct LocalRunner {
    runtime: tokio::runtime::Runtime,
    pipeline: Arc<ScanPipeline>,
    cache: ResultCache,
    settings: EngineSettings,
}

impl LocalRunner {
    /// Create the cache directory, start the engine runtime, build the pipeline from
    /// `settings`, and open the report cache.
    pub fn new(settings: EngineSettings) -> Result<Self> {
        std::fs::create_dir_all(&settings.cache_dir).with_context(|| {
            format!(
                "failed to create the engine cache directory {}",
                settings.cache_dir.display()
            )
        })?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name(format!("{APP_NAME_SLUG}-engine"))
            .enable_all()
            .build()?;
        let pipeline = Arc::new(build_pipeline(&settings, false)?);
        let cache = ResultCache::open(settings.cache_dir.join("report-cache.redb"), 4096);
        Ok(Self {
            runtime,
            pipeline,
            cache,
            settings,
        })
    }

    /// The detection-engine build inside this app, stamped on every scanned report.
    pub fn engine_version(&self) -> &'static str {
        antibluff_engine::ENGINE_VERSION
    }

    /// Scan `targets` to completion on the calling thread, streaming progress events as the
    /// pipeline reports them. Mirrors the service's job semantics: targets are scanned in
    /// order, a target that cannot even be parsed fails the whole job, and the job carries
    /// one report per successfully scanned target.
    ///
    /// An on-disk path target is scanned in place — nothing is packed, uploaded, or
    /// downloaded. A registry spec (`npm:pkg@ver`, `pypi:pkg==ver`, …) is fetched from the
    /// public registry the way the CLI fetches it, and the local result cache answers a
    /// repeat scan of the same target under the same options instantly.
    pub fn scan_job(
        &self,
        targets: &[String],
        options: &ScanOptionsDto,
        trigger_source: &str,
        on_event: &mut dyn FnMut(&ScanSseEventDto),
    ) -> std::result::Result<ScanJobResponseDto, String> {
        let (tx, rx) = mpsc::channel::<PumpMessage>();
        let params = JobParams {
            pipeline: Arc::clone(&self.pipeline),
            cache: self.cache_share(),
            job_id: Uuid::new_v4(),
            targets: targets.to_vec(),
            options: options.clone(),
            trigger_source: trigger_source.to_string(),
            started_at: Utc::now(),
            engine_version: antibluff_engine::ENGINE_VERSION,
            skills_digest: self.settings.skills.digest.clone(),
        };

        self.runtime.spawn(async move {
            let outcome = run_job(params, tx.clone()).await;
            let _ = tx.send(PumpMessage::Done(outcome));
        });

        pump(rx, on_event)
    }

    /// Which of `targets` a scan with `options` would answer from the local result cache.
    /// Unknown/unparseable targets are simply not cached; the probe never fails.
    pub fn cached_targets(&self, targets: &[String], options: &ScanOptionsDto) -> Vec<String> {
        if options.force_refresh {
            return Vec::new();
        }
        let digest = &self.settings.skills.digest;
        targets
            .iter()
            .filter(|target| is_target_cached(&self.cache, target, options, digest))
            .cloned()
            .collect()
    }

    /// Fast-path warm-cache verdict lookup for pre-install interception.
    ///
    /// Only exact pinned registry specs (`npm:pkg@1.2.3`, `pypi:pkg==1.2.3`) and existing
    /// local archive files (keyed by content SHA-256) are eligible; floating specs always
    /// appear in `missing` so the install checks what the registry currently serves.
    /// Every hit is rescored against the current engine verdict formula and checked against
    /// `options.block_on_suspicious`.
    pub fn lookup_cached_verdicts(
        &self,
        targets: &[String],
        options: &ScanOptionsDto,
    ) -> CachedVerdictLookup {
        if options.force_refresh {
            return CachedVerdictLookup {
                hits: Vec::new(),
                missing: targets.to_vec(),
                worst_verdict: None,
                max_risk_score: 0,
                hits_allowed: true,
                findings: Vec::new(),
            };
        }

        let digest = &self.settings.skills.digest;
        let mut hits = Vec::new();
        let mut missing = Vec::new();
        let mut worst_verdict = String::new();
        let mut max_risk_score = 0u32;
        let mut hits_allowed = true;
        let mut findings = Vec::new();

        for target in targets {
            if !is_warm_cache_eligible(target) {
                missing.push(target.clone());
                continue;
            }
            let Some(mut report) = load_cached_report(&self.cache, target, options, digest) else {
                missing.push(target.clone());
                continue;
            };
            rescore_cached_report(&mut report);
            let verdict_label = report.verdict.to_string();
            if verdict_rank(&verdict_label) > verdict_rank(&worst_verdict) {
                worst_verdict = verdict_label.clone();
            }
            max_risk_score = max_risk_score.max(report.risk_score);
            hits_allowed &= verdict_allows(&verdict_label, options.block_on_suspicious);
            let dto = report_to_dto(report, antibluff_engine::ENGINE_VERSION);
            findings.extend(dto.findings.iter().cloned());
            hits.push(dto);
        }

        CachedVerdictLookup {
            hits,
            missing,
            worst_verdict: (!worst_verdict.is_empty()).then_some(worst_verdict),
            max_risk_score,
            hits_allowed,
            findings,
        }
    }

    /// Alias completed reports for shim-staged archives under their original pinned registry
    /// specs whenever the resolved package name and version match, so subsequent installs of
    /// the same pinned spec hit the warm cache without staging or re-scanning.
    pub fn alias_pinned_specs(
        &self,
        scanned_targets: &[String],
        source_specs: &[String],
        options: &ScanOptionsDto,
    ) {
        if options.force_refresh || scanned_targets.len() != source_specs.len() {
            return;
        }
        let digest = &self.settings.skills.digest;
        for (target, spec) in scanned_targets.iter().zip(source_specs.iter()) {
            if target == spec || !is_pinned_registry_spec(spec) {
                continue;
            }
            let Some(report) = load_cached_report(&self.cache, target, options, digest) else {
                continue;
            };
            if pinned_spec_matches_report(spec, &report) {
                self.cache
                    .insert_json(&cache_key(spec, options, digest), &report);
            }
        }
    }

    /// Probe the configured Stage-4 auditors with one tiny real request each, through the
    /// exact code path scans use — the same request builder, client, replay cache and usage
    /// accounting. Returns one entry per auditor: whether it is configured, whether the
    /// probe answered, a human-readable line, and the tokens the probe spent (it is a real
    /// request; the settings UI shows them so the spend stays honest).
    pub fn test_auditors(&self) -> Vec<AuditorProbe> {
        let jev = self.runtime.block_on(test_jev(&self.pipeline));
        let llm = self.runtime.block_on(test_llm(&self.pipeline));
        vec![jev, llm]
    }

    /// A second `ResultCache` handle over the same database file. `ResultCache` shares one
    /// redb handle per path across the process, so this is the same database.
    fn cache_share(&self) -> ResultCache {
        ResultCache::open(self.settings.cache_dir.join("report-cache.redb"), 4096)
    }

    /// Last-resort runner for a machine where the configured cache directory cannot be
    /// created: every cache falls back to memory (`ResultCache::open` degrades gracefully),
    /// so scans still run and a per-job error surfaces anything broken instead of a panic
    /// at startup.
    pub(crate) fn placeholder() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name(format!("{APP_NAME_SLUG}-engine-fallback"))
            .enable_all()
            .build()
            .expect("tokio runtime");
        let cache_dir = std::env::temp_dir().join(format!("{APP_NAME_SLUG}-engine-fallback"));
        let _ = std::fs::create_dir_all(&cache_dir);
        let settings = EngineSettings::under_home(
            JevSettings::default(),
            LlmSettings::default(),
            PromptSettings::default(),
            SkillSettings::default(),
        );
        let cache = ResultCache::open(cache_dir.join("report-cache.redb"), 64);
        Self {
            runtime,
            pipeline: Arc::new(build_pipeline(&settings, false).expect("pipeline without caches")),
            cache,
            settings,
        }
    }
}

/// The process-wide runner. Built on first use from the app's persisted settings, rebuilt
/// when the settings change (the old pipeline keeps its caches on disk; only the in-memory
/// auditors are recreated).
static RUNNER: OnceLock<Mutex<Arc<LocalRunner>>> = OnceLock::new();

/// (Re)build the process-wide runner from `settings`. Returns the previous runner so a
/// rebuild while a scan is mid-flight keeps working until it finishes.
pub fn install_runner(settings: EngineSettings) -> Result<Arc<LocalRunner>> {
    let runner = Arc::new(LocalRunner::new(settings)?);
    let slot = RUNNER.get_or_init(|| Mutex::new(Arc::clone(&runner)));
    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Arc::clone(&runner);
    Ok(runner)
}

/// The process-wide runner, building it from the persisted config on first use. The
/// placeholder runner keeps this from ever failing: a machine whose engine directory
/// cannot be created still gets a working (memory-cached) runner whose per-job errors
/// surface at scan time.
pub fn runner() -> Arc<LocalRunner> {
    let slot = RUNNER.get_or_init(|| {
        let config = AppPersistedConfig::load();
        let runner = LocalRunner::new(EngineSettings::under_home(
            config.jev_settings,
            config.llm_settings,
            config.prompt_settings,
            config.skill_settings,
        ))
        .unwrap_or_else(|err| {
            tracing::error!("could not start the local scan engine: {err:#}");
            // A broken engine still has to return *something*; scan_job will surface the
            // error per job.
            LocalRunner::placeholder()
        });
        Mutex::new(Arc::new(runner))
    });
    Arc::clone(&slot.lock().unwrap_or_else(|e| e.into_inner()))
}
