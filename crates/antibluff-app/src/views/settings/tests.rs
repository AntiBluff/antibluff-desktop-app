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
