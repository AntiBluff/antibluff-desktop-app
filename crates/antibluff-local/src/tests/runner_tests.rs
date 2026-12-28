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

fn spawn_mock_http_server(
    status_line: &'static str,
    body: String,
    expected_requests: usize,
) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback mock server");
    let addr = listener.local_addr().expect("mock server addr");
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_bg = Arc::clone(&hits);
    std::thread::spawn(move || {
        for _ in 0..expected_requests {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            hits_bg.fetch_add(1, Ordering::SeqCst);
            let mut buf = [0u8; 4096];
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            let _ = stream.read(&mut buf);
            let resp = format!(
                "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        }
    });
    (format!("http://{addr}"), hits)
}

#[test]
fn format_probe_error_extracts_http_status_and_json_detail() {
    assert_eq!(
        crate::probes::format_probe_error(r#"HTTP 401: {"error":{"message":"invalid api key"}}"#),
        "HTTP 401 Unauthorized: invalid api key"
    );
    assert_eq!(
        crate::probes::format_probe_error("HTTP 503: "),
        "HTTP 503 Service Unavailable"
    );
    assert_eq!(
        crate::probes::format_probe_error(
            r#"HTTP 404 Not Found from http://127.0.0.1:1337/v1/chat/completions: {"error":{"message":"model missing"}}"#
        ),
        "HTTP 404 Not Found: model missing"
    );
    assert_eq!(
        crate::probes::format_http_status_error(404, r#"{"detail":"model not found"}"#),
        "HTTP 404 Not Found: model not found"
    );
}

#[test]
fn test_auditors_surfaces_http_status_errors_and_latency() {
    let dir = tempfile::tempdir().unwrap();
    let (jev_origin, jev_hits) = spawn_mock_http_server(
        "401 Unauthorized",
        r#"{"error":{"message":"invalid token"}}"#.to_string(),
        4,
    );
    let (llm_origin, llm_hits) = spawn_mock_http_server(
        "404 Not Found",
        r#"{"error":{"message":"model missing"}}"#.to_string(),
        4,
    );
    let settings = EngineSettings {
        cache_dir: dir.path().to_path_buf(),
        jev: JevSettings {
            enabled: true,
            protocol: "systemone".to_string(),
            base_url: format!("{jev_origin}/v1/systemone"),
            api_key: None,
            model: "tev1".to_string(),
            timeout_secs: 5,
            round_timeout_secs: 5,
            ..JevSettings::default()
        },
        llm: LlmSettings {
            enabled: true,
            base_url: format!("{llm_origin}/v1"),
            api_key: Some("bad-key".to_string()),
            model: "missing-model".to_string(),
            timeout_secs: 5,
            ..LlmSettings::default()
        },
        prompts: PromptSettings::default(),
        skills: antibluff_skills::SkillCatalog::default(),
    };
    let runner = LocalRunner::new(settings).unwrap();
    let probes = runner.test_auditors();
    assert_eq!(probes.len(), 2);

    let jev = &probes[0];
    assert_eq!(jev.auditor, "Jev");
    assert!(jev.configured);
    assert!(!jev.ok);
    assert!(
        jev.message.contains("HTTP 401 Unauthorized: invalid token"),
        "unexpected Jev error message: {}",
        jev.message
    );
    assert!(jev_hits.load(std::sync::atomic::Ordering::SeqCst) >= 1);

    let llm = &probes[1];
    assert_eq!(llm.auditor, "Generative LLM");
    assert!(llm.configured);
    assert!(!llm.ok);
    assert!(
        llm.message.contains("HTTP 404 Not Found: model missing"),
        "unexpected LLM error message: {}",
        llm.message
    );
    assert_eq!(
        llm_hits.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "LLM failure should surface from a single live round-trip without a second diagnostic call"
    );
}

#[test]
fn test_auditors_reports_ok_and_usage_for_loopback_servers() {
    let dir = tempfile::tempdir().unwrap();
    let answers: serde_json::Map<String, serde_json::Value> =
        antibluff_llm::jev::questions::QUESTIONS
            .iter()
            .map(|q| (q.id.to_string(), serde_json::json!({ "noul": 0.01 })))
            .collect();
    let jev_body = serde_json::json!({
        "answers": answers,
        "usage": { "input_tokens": 42, "output_tokens": 11 }
    })
    .to_string();
    let llm_body = serde_json::json!({
        "choices": [{
            "message": {
                "content": r#"{"verdicts":[{"slice_id":"probe","is_malicious_or_vulnerable":false,"classification":"benign","confidence":"high","title":"benign","description":"benign","remediation":"none"}]}"#
            }
        }],
        "usage": { "prompt_tokens": 35, "completion_tokens": 18 }
    })
    .to_string();

    let (jev_origin, _) = spawn_mock_http_server("200 OK", jev_body, 2);
    let (llm_origin, _) = spawn_mock_http_server("200 OK", llm_body, 2);
    let settings = EngineSettings {
        cache_dir: dir.path().to_path_buf(),
        jev: JevSettings {
            enabled: true,
            protocol: "systemone".to_string(),
            base_url: format!("{jev_origin}/v1/systemone"),
            api_key: None,
            model: "tev1".to_string(),
            timeout_secs: 5,
            round_timeout_secs: 5,
            ..JevSettings::default()
        },
        llm: LlmSettings {
            enabled: true,
            base_url: format!("{llm_origin}/v1"),
            api_key: None,
            model: "local-test-model".to_string(),
            timeout_secs: 5,
            ..LlmSettings::default()
        },
        prompts: PromptSettings::default(),
        skills: antibluff_skills::SkillCatalog::default(),
    };
    let runner = LocalRunner::new(settings).unwrap();
    let probes = runner.test_auditors();
    assert_eq!(probes.len(), 2);
    assert!(probes[0].ok, "Jev probe failed: {}", probes[0].message);
    assert_eq!(probes[0].input_tokens, 42);
    assert!(probes[1].ok, "LLM probe failed: {}", probes[1].message);
    assert_eq!(probes[1].input_tokens, 35);
}

fn spawn_sequence_http_server(
    responses: Vec<(&'static str, String)>,
) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback mock server");
    let addr = listener.local_addr().expect("mock server addr");
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_bg = Arc::clone(&hits);
    std::thread::spawn(move || {
        for (status_line, body) in responses {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            hits_bg.fetch_add(1, Ordering::SeqCst);
            let mut buf = [0u8; 4096];
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            let _ = stream.read(&mut buf);
            let resp = format!(
                "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        }
    });
    (format!("http://{addr}"), hits)
}

#[test]
fn test_auditors_bypasses_replay_cache_on_repeated_probes() {
    use std::sync::atomic::Ordering;

    let dir = tempfile::tempdir().unwrap();
    let answers: serde_json::Map<String, serde_json::Value> =
        antibluff_llm::jev::questions::QUESTIONS
            .iter()
            .map(|q| (q.id.to_string(), serde_json::json!({ "noul": 0.01 })))
            .collect();
    let jev_ok = serde_json::json!({
        "answers": answers,
        "usage": { "input_tokens": 42, "output_tokens": 11 }
    })
    .to_string();
    let llm_ok = serde_json::json!({
        "choices": [{
            "message": {
                "content": r#"{"verdicts":[{"slice_id":"probe","is_malicious_or_vulnerable":false,"classification":"benign","confidence":"high","title":"benign","description":"benign","remediation":"none"}]}"#
            }
        }],
        "usage": { "prompt_tokens": 35, "completion_tokens": 18 }
    })
    .to_string();

    let (jev_origin, jev_hits) = spawn_sequence_http_server(vec![
        ("200 OK", jev_ok),
        (
            "401 Unauthorized",
            r#"{"error":{"message":"key revoked"}}"#.to_string(),
        ),
    ]);
    let (llm_origin, llm_hits) = spawn_sequence_http_server(vec![
        ("200 OK", llm_ok),
        (
            "401 Unauthorized",
            r#"{"error":{"message":"key revoked"}}"#.to_string(),
        ),
    ]);
    let settings = EngineSettings {
        cache_dir: dir.path().to_path_buf(),
        jev: JevSettings {
            enabled: true,
            protocol: "systemone".to_string(),
            base_url: format!("{jev_origin}/v1/systemone"),
            api_key: None,
            model: "tev1".to_string(),
            timeout_secs: 5,
            round_timeout_secs: 5,
            ..JevSettings::default()
        },
        llm: LlmSettings {
            enabled: true,
            base_url: format!("{llm_origin}/v1"),
            api_key: None,
            model: "local-test-model".to_string(),
            timeout_secs: 5,
            ..LlmSettings::default()
        },
        prompts: PromptSettings::default(),
        skills: antibluff_skills::SkillCatalog::default(),
    };
    let runner = LocalRunner::new(settings).unwrap();

    // First probe succeeds against both live servers.
    let first = runner.test_auditors();
    assert!(first[0].ok, "first Jev probe failed: {}", first[0].message);
    assert!(first[1].ok, "first LLM probe failed: {}", first[1].message);
    assert_eq!(jev_hits.load(Ordering::SeqCst), 1);
    assert_eq!(llm_hits.load(Ordering::SeqCst), 1);

    // Second probe on the same runner must bypass replay caches and report 401.
    let second = runner.test_auditors();
    assert!(
        !second[0].ok,
        "second Jev probe should not return cached OK"
    );
    assert!(
        second[0]
            .message
            .contains("HTTP 401 Unauthorized: key revoked"),
        "unexpected Jev error: {}",
        second[0].message
    );
    assert!(
        !second[1].ok,
        "second LLM probe should not return cached OK"
    );
    assert!(
        second[1]
            .message
            .contains("HTTP 401 Unauthorized: key revoked"),
        "unexpected LLM error: {}",
        second[1].message
    );
    assert_eq!(jev_hits.load(Ordering::SeqCst), 2);
    assert_eq!(llm_hits.load(Ordering::SeqCst), 2);
}
