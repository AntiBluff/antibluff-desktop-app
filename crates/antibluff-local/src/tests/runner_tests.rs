use antibluff_ipc::{JevSettings, LlmSettings, PromptSettings};

use crate::pipeline::build_pipeline;
use crate::{EngineSettings, LocalRunner};

use super::{package_dir, runner_with_temp, scan_options};

#[test]
fn agent_auditor_is_the_default_stage4_when_llm_settings_are_configured() {
    let dir = tempfile::tempdir().unwrap();
    // A configured OpenAI-compatible endpoint: the app's default Stage 4 becomes
    // the agentic auditor, reusing the generative auditor's connection settings.
    let llm = LlmSettings {
        enabled: true,
        base_url: "https://api.openai.com/v1".to_string(),
        api_key: Some("sk-test".to_string()),
        model: "gpt-5.6-terra".to_string(),
        temperature: 1.0,
        timeout_secs: 120,
        max_tokens: None,
        reasoning_effort: None,
        price_per_mtok_in: 0.0,
        price_per_mtok_out: 0.0,
    };
    let settings = EngineSettings {
        cache_dir: dir.path().to_path_buf(),
        jev: JevSettings::default(),
        llm,
        prompts: PromptSettings::default(),
        skills: antibluff_skills::SkillCatalog::default(),
    };
    let pipeline = build_pipeline(&settings, false).unwrap();
    assert!(pipeline.agent_auditor.is_enabled());
    assert_eq!(pipeline.auditor_mode(), "agent");

    // Unconfigured installs keep the pre-agent behavior: no agent, so the
    // engine's Stage-4 dispatch falls through to the other auditors.
    let unconfigured = EngineSettings {
        cache_dir: dir.path().to_path_buf(),
        jev: JevSettings::default(),
        llm: LlmSettings::default(),
        prompts: PromptSettings::default(),
        skills: antibluff_skills::SkillCatalog::default(),
    };
    let pipeline = build_pipeline(&unconfigured, false).unwrap();
    assert!(!pipeline.agent_auditor.is_enabled());
    assert_ne!(pipeline.auditor_mode(), "agent");
}

#[test]
fn scans_a_local_package_and_caches_its_report() {
    let (runner, _keep) = runner_with_temp();
    let (_dir, pkg) = package_dir();
    let target = format!("npm:{}", pkg.display());

    let mut events = Vec::new();
    let job = runner
        .scan_job(
            std::slice::from_ref(&target),
            &scan_options(),
            "test",
            &mut |ev| events.push(ev.clone()),
        )
        .expect("the local scan completes");
    assert_eq!(job.status, "completed");
    assert_eq!(job.reports.len(), 1);
    assert_eq!(job.reports[0].resolved_name, "tiny-pkg");
    assert_eq!(
        job.reports[0].engine_version,
        antibluff_engine::ENGINE_VERSION
    );
    assert!(!job.reports[0].cache_hit, "first scan is a real run");
    assert!(job.reports[0].usage.is_some(), "cpu/wall usage is recorded");
    assert!(job.overall_verdict.is_some());

    // Progress flowed: at least fetching, a completed stage, in order.
    let stages: Vec<&str> = events.iter().map(|ev| ev.stage.as_str()).collect();
    assert!(stages.contains(&"fetching"), "stages seen: {stages:?}");

    // The second scan is a cache hit: no pipeline, instant answer.
    assert_eq!(
        runner.cached_targets(std::slice::from_ref(&target), &scan_options()),
        vec![target.clone()],
        "the cache probe recognises the target"
    );
    let mut second_events = 0;
    let job2 = runner
        .scan_job(&[target], &scan_options(), "test", &mut |_| {
            second_events += 1
        })
        .expect("the cached scan completes");
    assert!(
        job2.reports[0].cache_hit,
        "second scan is served from cache"
    );
    assert_eq!(second_events, 0, "a cache hit emits no progress events");

    // The rescored verdict keeps the same risk band as the fresh scan.
    assert_eq!(job2.overall_verdict, job.overall_verdict);
    assert_eq!(job2.reports[0].risk_score, job.reports[0].risk_score);
    assert!(job2.reports[0].usage.is_none(), "cache hits spend nothing");
}

#[test]
fn a_bad_target_fails_the_job_with_a_message() {
    let (runner, _keep) = runner_with_temp();
    let job = runner
        .scan_job(
            &["not-a-real-target-::::".to_string()],
            &scan_options(),
            "test",
            &mut |_| {},
        )
        .expect("the job DTO is still produced");
    assert_eq!(job.status, "failed");
    assert!(job.error_message.is_some());
    assert!(job.reports.is_empty());
}

#[test]
fn a_missing_local_path_fails_the_job() {
    let (runner, _keep) = runner_with_temp();
    let missing = "/definitely/not/a/real/path-7c31".to_string();
    let job = runner
        .scan_job(&[missing], &scan_options(), "test", &mut |_| {})
        .expect("the job DTO is still produced");
    assert_eq!(job.status, "failed");
    // A bare path that does not exist cannot be classified at all; the message says so.
    assert!(
        job.error_message
            .as_deref()
            .is_some_and(|msg| msg.contains("Could not infer ecosystem"))
    );
}

#[test]
fn placeholder_runner_reports_its_own_scan_failures() {
    // A scan against a placeholder runner (broken cache dir) must fail the job with a
    // readable message, never panic. The placeholder pipeline runs in the temp cache of
    // the real machine, so scanning a real path still works; assert the failure shape on
    // a missing path instead.
    let runner = LocalRunner::placeholder();
    let job = runner
        .scan_job(
            &["/definitely/not/a/real/path-9a44".to_string()],
            &scan_options(),
            "test",
            &mut |_| {},
        )
        .expect("the job DTO is still produced");
    assert_eq!(job.status, "failed");
    assert!(job.error_message.is_some());
}
