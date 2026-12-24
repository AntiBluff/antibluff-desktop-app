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

#[test]
fn staged_archives_reuse_warm_cache_by_content_sha256_and_alias_pinned_specs() {
    let (runner, _keep) = runner_with_temp();
    let src = tempfile::tempdir().unwrap();
    let stage1 = tempfile::tempdir().unwrap();
    let stage2 = tempfile::tempdir().unwrap();

    // Build a minimal valid npm .tgz archive in two distinct ephemeral staging directories
    // (simulating two consecutive `antibluff-shim` invocations with different temp paths).
    let pkg_root = src.path().join("package");
    std::fs::create_dir_all(&pkg_root).unwrap();
    std::fs::write(
        pkg_root.join("package.json"),
        r#"{"name":"fast-pkg","version":"1.2.3","main":"index.js"}"#,
    )
    .unwrap();
    std::fs::write(
        pkg_root.join("index.js"),
        "module.exports = (x) => x + 1;\n",
    )
    .unwrap();

    let tgz1 = stage1.path().join("fast-pkg-1.2.3.tgz");
    let status = std::process::Command::new("tar")
        .args(["-czf"])
        .arg(&tgz1)
        .arg("-C")
        .arg(src.path())
        .arg("package")
        .status()
        .expect("tar is available to build test archive");
    assert!(status.success(), "tar failed to create test .tgz");

    let tgz2 = stage2.path().join("fast-pkg-1.2.3.tgz");
    std::fs::copy(&tgz1, &tgz2).unwrap();

    let opts = scan_options();
    let target1 = tgz1.display().to_string();
    let target2 = tgz2.display().to_string();

    // Cold scan of the first staged tarball.
    let job1 = runner
        .scan_job(
            std::slice::from_ref(&target1),
            &opts,
            "cli_intercept:npm",
            &mut |_| {},
        )
        .expect("tarball scan succeeds");
    assert_eq!(job1.status, "completed");
    assert!(!job1.reports[0].cache_hit);

    // Second staged copy in a brand-new temp dir hits warm cache by content SHA-256!
    let lookup_archive = runner.lookup_cached_verdicts(std::slice::from_ref(&target2), &opts);
    assert!(lookup_archive.missing.is_empty());
    assert_eq!(lookup_archive.hits.len(), 1);
    assert!(lookup_archive.hits[0].cache_hit);
    assert_eq!(lookup_archive.hits_allowed, job1.allow_installation);
    assert_eq!(lookup_archive.worst_verdict, job1.overall_verdict);

    // Aliasing the matching pinned registry spec warms `npm:fast-pkg@1.2.3` too, while
    // mismatched or floating specs are ignored.
    runner.alias_pinned_specs(
        std::slice::from_ref(&target1),
        &["npm:fast-pkg@1.2.3".to_string()],
        &opts,
    );
    runner.alias_pinned_specs(
        std::slice::from_ref(&target1),
        &["npm:other-pkg@9.9.9".to_string()],
        &opts,
    );

    let lookup_pinned = runner.lookup_cached_verdicts(
        &[
            "npm:fast-pkg@1.2.3".to_string(),
            "npm:fast-pkg".to_string(),
            "npm:other-pkg@9.9.9".to_string(),
        ],
        &opts,
    );
    assert_eq!(lookup_pinned.hits.len(), 1);
    assert_eq!(
        lookup_pinned.missing,
        vec![
            "npm:fast-pkg".to_string(),
            "npm:other-pkg@9.9.9".to_string()
        ]
    );
}
