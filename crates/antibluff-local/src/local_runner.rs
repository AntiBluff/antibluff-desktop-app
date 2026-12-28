//! The in-process engine runner and its process-wide singleton handle.

use std::sync::{Arc, Mutex, OnceLock, mpsc};

use antibluff_core::ResultCache;
use antibluff_engine::ScanPipeline;
use antibluff_ipc::{
    APP_NAME_SLUG, AppPersistedConfig, JevSettings, LlmSettings, PromptSettings,
    ScanJobResponseDto, ScanOptionsDto, ScanSseEventDto, SkillSettings,
};
use anyhow::{Context, Result};
use chrono::Utc;
use uuid::Uuid;

use crate::cache::is_target_cached;
use crate::config::EngineSettings;
use crate::job::{JobParams, PumpMessage, pump, run_job};
use crate::pipeline::build_pipeline;
use crate::probes::{AuditorProbe, test_jev, test_llm};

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

    /// Probe the configured Stage-4 auditors with one tiny live request each, through the
    /// same request builder, client, and usage accounting scans use while bypassing the
    /// replay cache. Returns one entry per auditor: whether it is configured, whether the
    /// probe answered, per-auditor latency, a human-readable line, and the tokens spent.
    pub fn test_auditors(&self) -> Vec<AuditorProbe> {
        let (jev, llm) = self
            .runtime
            .block_on(async { tokio::join!(test_jev(&self.pipeline), test_llm(&self.pipeline)) });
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

/// Serializes concurrent `install_runner` calls so rapid settings saves or tests cannot
/// install an older rebuild over a newer one.
static INSTALL_LOCK: Mutex<()> = Mutex::new(());

/// (Re)build the process-wide runner from `settings`. Returns the newly installed runner;
/// any previous runner keeps serving in-flight scans until dropped.
pub fn install_runner(settings: EngineSettings) -> Result<Arc<LocalRunner>> {
    let _install_guard = INSTALL_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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
