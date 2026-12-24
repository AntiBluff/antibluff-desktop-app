//! Unit tests for model catalog candidate URLs, response parsing, and fetch keys.

use std::io::{Read, Write};
use std::net::TcpListener;

use crate::state::{LocalServerStatus, ModelCatalog};

use super::catalog::{ModelSlot, fetch_key, models_candidate_urls, parse_models_response};
use super::local_discovery::{
    parse_ollama_tags, pick_jev_model, probe_ollama_server, probe_openai_local_server,
    select_ollama_endpoint, should_seed_catalog,
};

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
fn ollama_tags_extracts_models_and_decision_capabilities() {
    let body = r#"{
        "models": [
            {"name": "qwen3:14b", "capabilities": ["completion"]},
            {"name": "tev1:latest", "capabilities": ["decision"]},
            {"name": "gemma4:12b"}
        ]
    }"#;
    let (all, decision) = parse_ollama_tags(body).unwrap();
    assert_eq!(all, vec!["gemma4:12b", "qwen3:14b", "tev1:latest"]);
    assert_eq!(decision, vec!["tev1:latest"]);
    assert!(parse_ollama_tags(r#"{"models":[]}"#).is_err());
    assert!(parse_ollama_tags("not json").is_err());
}

#[test]
fn jev_model_picker_prefers_tev1_and_decision_models() {
    let models = vec![
        "gemma4:12b".to_string(),
        "qwen3:14b".to_string(),
        "tev1:latest".to_string(),
    ];
    let decision = vec!["tev1:latest".to_string()];
    assert_eq!(
        pick_jev_model(&models, &decision),
        (Some("tev1:latest".to_string()), true)
    );
    // Name heuristic catches tev1 even when /api/tags capability metadata is absent.
    assert_eq!(
        pick_jev_model(&models, &[]),
        (Some("tev1:latest".to_string()), true)
    );
    // Without a decision model, fall back to the first model under chat protocol.
    let chat_only = vec!["gemma4:12b".to_string(), "qwen3:14b".to_string()];
    assert_eq!(
        pick_jev_model(&chat_only, &[]),
        (Some("gemma4:12b".to_string()), false)
    );
}

#[test]
fn ollama_endpoint_uses_systemone_for_decision_models_and_openai_otherwise() {
    assert_eq!(
        select_ollama_endpoint("http://127.0.0.1:11434/", true),
        (
            "systemone",
            "http://127.0.0.1:11434/v1/systemone".to_string()
        )
    );
    assert_eq!(
        select_ollama_endpoint("http://127.0.0.1:11434", false),
        ("openai", "http://127.0.0.1:11434/v1".to_string())
    );
}

#[test]
fn local_discovery_seeds_empty_or_matching_local_catalogs_only() {
    let empty = ModelCatalog::default();
    assert!(should_seed_catalog(
        &empty,
        "https://api.sarvam.ai/v2/systemone",
        11434
    ));

    let populated = ModelCatalog {
        ids: vec!["sarvam-prism".to_string()],
        status: None,
        fetched_for: "https://api.sarvam.ai/v2/systemone|key".to_string(),
        fetching: false,
    };
    assert!(!should_seed_catalog(
        &populated,
        "https://api.sarvam.ai/v2/systemone",
        11434
    ));
    assert!(should_seed_catalog(
        &populated,
        "http://127.0.0.1:11434/v1/systemone",
        11434
    ));
    assert!(!should_seed_catalog(
        &populated,
        "http://127.0.0.1:1337/v1",
        11434
    ));

    let fetching = ModelCatalog {
        fetching: true,
        ..ModelCatalog::default()
    };
    assert!(!should_seed_catalog(
        &fetching,
        "http://127.0.0.1:11434/v1/systemone",
        11434
    ));
}

fn spawn_mock_http_server(
    max_requests: usize,
    handler: impl Fn(&str) -> (&'static str, String) + Send + 'static,
) -> (String, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback mock server");
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        for _ in 0..max_requests {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let (status, body) = handler(&req);
            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes());
        }
    });
    (format!("http://127.0.0.1:{port}"), handle)
}

#[test]
fn local_ollama_probe_discovers_tev1_decision_model_over_http() {
    let (origin, handle) = spawn_mock_http_server(2, |req| {
        if req.starts_with("GET /v1/models ") {
            (
                "200 OK",
                r#"{"object":"list","data":[{"id":"qwen3:14b"},{"id":"tev1:latest"}]}"#.to_string(),
            )
        } else if req.starts_with("GET /api/tags ") {
            (
                "200 OK",
                r#"{"models":[{"name":"tev1:latest","capabilities":["decision"]},{"name":"qwen3:14b"}]}"#.to_string(),
            )
        } else {
            ("404 Not Found", "{}".to_string())
        }
    });

    let probe = probe_ollama_server(&origin, None);
    handle.join().unwrap();

    assert_eq!(probe.status, LocalServerStatus::Ready);
    assert!(probe.has_decision_model);
    assert_eq!(probe.protocol, "systemone");
    assert_eq!(probe.base_url, format!("{origin}/v1/systemone"));
    assert_eq!(probe.recommended_model.as_deref(), Some("tev1:latest"));
    assert_eq!(probe.models, vec!["qwen3:14b", "tev1:latest"]);
    assert!(probe.latency_ms.is_some());
}

#[test]
fn local_openai_probe_reports_auth_required_then_ready_with_bearer_token() {
    let (origin, handle) = spawn_mock_http_server(2, |req| {
        let authed = req
            .lines()
            .any(|line| line.eq_ignore_ascii_case("authorization: bearer secret-local-key"));
        if authed {
            (
                "200 OK",
                r#"{"object":"list","data":[{"id":"local-gguf-35b"}]}"#.to_string(),
            )
        } else {
            (
                "401 Unauthorized",
                r#"{"error":"missing token"}"#.to_string(),
            )
        }
    });

    let unauth = probe_openai_local_server("Local LLM (:1337)", &origin, None);
    assert_eq!(unauth.status, LocalServerStatus::AuthRequired);
    assert!(unauth.models.is_empty());
    assert!(unauth.latency_ms.is_some());

    let authed = probe_openai_local_server("Local LLM (:1337)", &origin, Some("secret-local-key"));
    handle.join().unwrap();

    assert_eq!(authed.status, LocalServerStatus::Ready);
    assert_eq!(authed.base_url, format!("{origin}/v1"));
    assert_eq!(authed.recommended_model.as_deref(), Some("local-gguf-35b"));
    assert_eq!(authed.models, vec!["local-gguf-35b"]);
}

#[test]
fn local_openai_probe_reports_offline_when_port_is_closed() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let probe = probe_openai_local_server(
        "Local LLM (:1337)",
        &format!("http://127.0.0.1:{port}"),
        None,
    );
    assert_eq!(probe.status, LocalServerStatus::Offline);
    assert!(probe.models.is_empty());
    assert!(probe.latency_ms.is_none());
}
