//! Unit tests for model catalog candidate URLs, response parsing, and fetch keys.

use super::catalog::{ModelSlot, fetch_key, models_candidate_urls, parse_models_response};

#[test]
fn a_chat_base_lists_at_its_own_models_route() {
    // The versioned roots providers document.
    assert_eq!(
        models_candidate_urls(ModelSlot::Llm, "", "https://api.openai.com/v1"),
        vec!["https://api.openai.com/v1/models"]
    );
    assert_eq!(
        models_candidate_urls(ModelSlot::Jev, "openai", "https://openrouter.ai/api/v1/"),
        vec!["https://openrouter.ai/api/v1/models"]
    );
    assert_eq!(
        models_candidate_urls(ModelSlot::Jev, "openai", "http://127.0.0.1:11434/v1"),
        vec!["http://127.0.0.1:11434/v1/models"]
    );
    // A base URL that already names the chat-completions path loses it.
    assert_eq!(
        models_candidate_urls(ModelSlot::Llm, "", "https://proxy.test/v1/chat/completions"),
        vec!["https://proxy.test/v1/models"]
    );
    // Any other shape is taken as the versioned root.
    assert_eq!(
        models_candidate_urls(ModelSlot::Llm, "", "https://proxy.test/llm/gateway"),
        vec!["https://proxy.test/llm/gateway/models"]
    );
}

#[test]
fn a_systemone_base_tries_the_providers_listing_route_first() {
    // TypeSafe documents `GET /v1/models` beside `POST /v1/systemone`;
    // Sarvam serves `GET /v2/models` beside `POST /v2/systemone`. The
    // provider's route goes first, the base's own route second for
    // gateways that mount a listing beside their SystemOne endpoint.
    assert_eq!(
        models_candidate_urls(
            ModelSlot::Jev,
            "systemone",
            "https://api.sarvam.ai/v2/systemone"
        ),
        vec![
            "https://api.sarvam.ai/v2/models",
            "https://api.sarvam.ai/v2/systemone/models",
        ]
    );
    assert_eq!(
        models_candidate_urls(
            ModelSlot::Jev,
            "systemone",
            "https://api.typesafe.ai/v1/systemone"
        ),
        vec![
            "https://api.typesafe.ai/v1/models",
            "https://api.typesafe.ai/v1/systemone/models",
        ]
    );
    // A SystemOne base without the `/systemone` segment is a gateway of
    // its own: one candidate, its own listing route.
    assert_eq!(
        models_candidate_urls(
            ModelSlot::Jev,
            "systemone",
            "https://jev.gw.test/api/decision/"
        ),
        vec!["https://jev.gw.test/api/decision/models"]
    );
    // The chat protocol never tries the parent, whatever the base.
    assert_eq!(
        models_candidate_urls(
            ModelSlot::Jev,
            "openai",
            "https://api.sarvam.ai/v2/systemone"
        ),
        vec!["https://api.sarvam.ai/v2/systemone/models"]
    );
}

#[test]
fn a_provider_models_response_reads_sorted_and_deduped() {
    let ids = parse_models_response(
        r#"{"object":"list","data":[
            {"id":"zeta"},
            {"id":"alpha"},
            {"id":"alpha"},
            {"id":"openai/gpt-5-mini","owned_by":"openai"}
        ]}"#,
    )
    .unwrap();
    assert_eq!(ids, vec!["alpha", "openai/gpt-5-mini", "zeta"]);
}

#[test]
fn a_bare_array_of_models_is_accepted_too() {
    // A provider that skips the `data` wrapper still lists.
    let ids = parse_models_response(r#"[{"id":"jev-latest"},{"id":"jev-1.14.0"}]"#).unwrap();
    assert_eq!(ids, vec!["jev-1.14.0", "jev-latest"]);
}

#[test]
fn a_models_response_without_usable_ids_is_an_error() {
    // Not JSON at all.
    assert!(parse_models_response("<html>login</html>").is_err());
    // JSON, but not a list.
    assert!(parse_models_response(r#"{"error":"no key"}"#).is_err());
    // A list with no ids.
    assert!(parse_models_response(r#"{"data":[{"object":"model"}]}"#).is_err());
    // An empty list.
    assert!(parse_models_response(r#"{"data":[]}"#).is_err());
}

#[test]
fn a_fetch_needs_a_key_except_on_loopback() {
    let none: Option<String> = None;
    // No key, remote host: not askable.
    assert!(fetch_key("https://api.openai.com/v1", &none).is_none());
    // No key, loopback: askable, and the identity records the keyless pair.
    assert_eq!(
        fetch_key("http://127.0.0.1:11434/v1", &none),
        Some("http://127.0.0.1:11434/v1|".to_string())
    );
    // A key makes any host askable; a blank key is no key.
    assert_eq!(
        fetch_key("https://openrouter.ai/api/v1", &Some("sk-x".to_string())),
        Some("https://openrouter.ai/api/v1|sk-x".to_string())
    );
    assert!(fetch_key("https://api.openai.com/v1", &Some("  ".to_string())).is_none());
    // The identity ignores nothing else: the same pair twice matches.
    assert_eq!(
        fetch_key("https://api.openai.com/v1/", &Some("sk-x".to_string())),
        fetch_key("https://api.openai.com/v1", &Some("sk-x".to_string()))
    );
}

#[test]
fn format_probe_summary_shows_per_auditor_latency_and_errors() {
    use super::probe::{format_latency_ms, format_probe_summary};
    use antibluff_local::AuditorProbe;

    assert_eq!(format_latency_ms(42), "42 ms");
    assert_eq!(format_latency_ms(1_250), "1.2 s");

    let summary = format_probe_summary(&[
        AuditorProbe {
            auditor: "Jev",
            configured: true,
            ok: true,
            model: "tev1".to_string(),
            message: "Answered".to_string(),
            latency_ms: 85,
            requests: 1,
            input_tokens: 100,
            output_tokens: 11,
        },
        AuditorProbe {
            auditor: "Generative LLM",
            configured: true,
            ok: false,
            model: "local-qwen".to_string(),
            message: "HTTP 401 Unauthorized: invalid token".to_string(),
            latency_ms: 1_400,
            requests: 0,
            input_tokens: 0,
            output_tokens: 0,
        },
    ]);
    assert_eq!(
        summary,
        "Jev OK (85 ms)  ·  Generative LLM failed (1.4 s): HTTP 401 Unauthorized: invalid token"
    );
}

#[test]
fn rebuild_and_test_connections_probes_newly_saved_settings_not_stale_runner() {
    use super::probe::rebuild_and_test_connections_in;
    use crate::state::RuntimeAppState;
    use antibluff_ipc::{JevSettings, LlmSettings, PromptSettings};
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    fn spawn_server(status: &'static str, body: String) -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback server");
        let addr = listener.local_addr().expect("server addr");
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_bg = Arc::clone(&hits);
        std::thread::spawn(move || {
            for _ in 0..4 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                hits_bg.fetch_add(1, Ordering::SeqCst);
                let mut buf = [0u8; 4096];
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                let _ = stream.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        (format!("http://{addr}"), hits)
    }

    let stale_cache = tempfile::tempdir().unwrap();
    let fresh_cache = tempfile::tempdir().unwrap();

    // Install an initial runner pointing at a stale endpoint (Server A).
    let (stale_origin, stale_hits) = spawn_server(
        "401 Unauthorized",
        r#"{"error":{"message":"stale endpoint"}}"#.to_string(),
    );
    antibluff_local::install_runner(antibluff_local::EngineSettings {
        cache_dir: stale_cache.path().to_path_buf(),
        jev: JevSettings::default(),
        llm: LlmSettings {
            enabled: true,
            base_url: format!("{stale_origin}/v1"),
            api_key: Some("old-key".to_string()),
            model: "old-model".to_string(),
            timeout_secs: 5,
            ..LlmSettings::default()
        },
        prompts: PromptSettings::default(),
        skills: antibluff_skills::SkillCatalog::default(),
    })
    .expect("install stale runner");

    // Configure state with a newly saved endpoint (Server B) returning 200 OK.
    let fresh_body = serde_json::json!({
        "choices": [{
            "message": {
                "content": r#"{"verdicts":[{"slice_id":"probe","is_malicious_or_vulnerable":false,"classification":"benign","confidence":"high","title":"benign","description":"benign","remediation":"none"}]}"#
            }
        }],
        "usage": { "prompt_tokens": 20, "completion_tokens": 10 }
    })
    .to_string();
    let (fresh_origin, fresh_hits) = spawn_server("200 OK", fresh_body);

    let shared = RuntimeAppState::new();
    {
        let mut guard = shared.lock().unwrap();
        guard.config.jev_settings.enabled = false;
        guard.config.llm_settings = LlmSettings {
            enabled: true,
            base_url: format!("{fresh_origin}/v1"),
            api_key: None,
            model: "new-local-model".to_string(),
            timeout_secs: 5,
            ..LlmSettings::default()
        };
    }

    rebuild_and_test_connections_in(&shared, Some(fresh_cache.path().to_path_buf()));

    assert_eq!(
        stale_hits.load(Ordering::SeqCst),
        0,
        "stale runner endpoint must never be probed after saving new settings"
    );
    assert!(
        fresh_hits.load(Ordering::SeqCst) >= 1,
        "newly saved endpoint must be probed"
    );
    let result = shared
        .lock()
        .unwrap()
        .model_test_result
        .clone()
        .unwrap_or_default();
    assert!(
        result.contains("Jev off") && result.contains("Generative LLM OK ("),
        "unexpected model_test_result: {result}"
    );
}
