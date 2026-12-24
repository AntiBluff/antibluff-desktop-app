//! Auto-discovery and live readiness probing for local model servers (`:11434` and `:1337`).
//!
//! Probes `127.0.0.1:11434` (Ollama / SystemOne `tev1`) and `127.0.0.1:1337` (local
//! OpenAI-compatible GGUF servers) on a background thread with a short loopback timeout,
//! records live readiness in [`crate::state::LocalServersSnapshot`], and automatically
//! populates the Settings model dropdown catalogs when models are discovered.

use std::time::{Duration, Instant};

use antibluff_ipc::is_local_endpoint;
use serde_json::Value;

use crate::state::{LocalServerProbe, LocalServerStatus, ModelCatalog, SharedAppState};

use super::catalog::{fetch_key, parse_models_response};

/// Well-known local Ollama origin (serves `/v1/models`, `/api/tags`, and `/v1/systemone`).
pub(super) const LOCAL_OLLAMA_ORIGIN: &str = "http://127.0.0.1:11434";
/// Well-known local OpenAI-compatible GGUF server origin (serves `/v1/models`).
pub(super) const LOCAL_LLM_ORIGIN: &str = "http://127.0.0.1:1337";

/// Short timeout for loopback probes so offline ports fail fast without stalling discovery.
const LOCAL_PROBE_TIMEOUT: Duration = Duration::from_secs(2);

/// Parse an Ollama `GET /api/tags` JSON body into `(all_model_names, decision_model_names)`.
///
/// Decision models are identified by `"capabilities": ["decision"]` when present.
pub(super) fn parse_ollama_tags(text: &str) -> Result<(Vec<String>, Vec<String>), String> {
    let doc: Value =
        serde_json::from_str(text).map_err(|e| format!("the response is not JSON: {e}"))?;
    let Some(entries) = doc.get("models").and_then(Value::as_array) else {
        return Err("the endpoint listed no models".to_string());
    };
    let mut all = Vec::new();
    let mut decision = Vec::new();
    for entry in entries {
        let Some(name) = entry
            .get("name")
            .or_else(|| entry.get("model"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
        else {
            continue;
        };
        all.push(name.to_string());
        let is_decision = entry
            .get("capabilities")
            .and_then(Value::as_array)
            .is_some_and(|caps| {
                caps.iter().any(|cap| {
                    cap.as_str()
                        .is_some_and(|c| c.eq_ignore_ascii_case("decision"))
                })
            });
        if is_decision {
            decision.push(name.to_string());
        }
    }
    if all.is_empty() {
        return Err("the endpoint listed no models".to_string());
    }
    all.sort();
    all.dedup();
    decision.sort();
    decision.dedup();
    Ok((all, decision))
}

/// Returns whether a model id looks like a local `tev1` SystemOne decision model.
fn is_tev1_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    lower == "tev1" || lower.starts_with("tev1:")
}

/// Choose the preferred Jev model from discovered models and any Ollama `decision` capabilities.
///
/// Returns `(recommended_model, has_decision_model)`.
pub(super) fn pick_jev_model(
    models: &[String],
    decision_models: &[String],
) -> (Option<String>, bool) {
    if let Some(tev) = decision_models.iter().find(|m| is_tev1_name(m)) {
        return (Some(tev.clone()), true);
    }
    if let Some(first_decision) = decision_models.first() {
        return (Some(first_decision.clone()), true);
    }
    if let Some(tev) = models.iter().find(|m| is_tev1_name(m)) {
        return (Some(tev.clone()), true);
    }
    (models.first().cloned(), false)
}

/// Derive the Jev `(protocol, base_url)` pair for a probed Ollama origin.
pub(super) fn select_ollama_endpoint(
    origin: &str,
    has_decision_model: bool,
) -> (&'static str, String) {
    let trimmed = origin.trim().trim_end_matches('/');
    if has_decision_model {
        ("systemone", format!("{trimmed}/v1/systemone"))
    } else {
        ("openai", format!("{trimmed}/v1"))
    }
}

/// Whether auto-discovery should seed a slot's `ModelCatalog` with discovered local models.
///
/// Always seeds an empty catalog so opening the dropdown shows live local models right away;
/// otherwise updates only when the configured base URL already points to that local port,
/// preserving remote provider catalogs.
pub(super) fn should_seed_catalog(catalog: &ModelCatalog, configured_url: &str, port: u16) -> bool {
    if catalog.fetching {
        return false;
    }
    if catalog.ids.is_empty() {
        return true;
    }
    if !is_local_endpoint(configured_url) {
        return false;
    }
    let port_suffix = format!(":{port}");
    configured_url
        .split(&port_suffix)
        .nth(1)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

fn build_local_client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .no_proxy()
        .connect_timeout(LOCAL_PROBE_TIMEOUT)
        .timeout(LOCAL_PROBE_TIMEOUT)
        .build()
        .map_err(|e| format!("could not build probe client: {e}"))
}

enum HttpProbeOutcome {
    Ok(String),
    AuthRequired,
    HttpError(u16),
    Offline,
}

fn get_local_json(
    client: &reqwest::blocking::Client,
    url: &str,
    api_key: Option<&str>,
) -> HttpProbeOutcome {
    let mut request = client.get(url);
    if let Some(key) = api_key.map(str::trim).filter(|key| !key.is_empty()) {
        request = request.bearer_auth(key);
    }
    let response = match request.send() {
        Ok(response) => response,
        Err(_) => return HttpProbeOutcome::Offline,
    };
    let status = response.status().as_u16();
    if status == 401 || status == 403 {
        return HttpProbeOutcome::AuthRequired;
    }
    if status != 200 {
        return HttpProbeOutcome::HttpError(status);
    }
    match response.text() {
        Ok(text) => HttpProbeOutcome::Ok(text),
        Err(_) => HttpProbeOutcome::Offline,
    }
}

/// Probe a local Ollama server (default `http://127.0.0.1:11434`) for `tev1` and installed models.
///
/// Queries `/v1/models` and `/api/tags` so both OpenAI-compatible listings and Ollama's
/// `capabilities: ["decision"]` metadata are captured.
pub(super) fn probe_ollama_server(origin: &str, api_key: Option<&str>) -> LocalServerProbe {
    let trimmed = origin.trim().trim_end_matches('/');
    let default_url = format!("{trimmed}/v1/systemone");
    let label = "Ollama (:11434)".to_string();
    let Ok(client) = build_local_client() else {
        return LocalServerProbe {
            label,
            base_url: default_url,
            protocol: "systemone".to_string(),
            status: LocalServerStatus::Offline,
            models: Vec::new(),
            recommended_model: None,
            has_decision_model: false,
            latency_ms: None,
        };
    };

    let started = Instant::now();
    let v1_url = format!("{trimmed}/v1/models");
    let v1_outcome = get_local_json(&client, &v1_url, api_key);
    let latency_ms = started.elapsed().as_millis() as u64;

    if matches!(v1_outcome, HttpProbeOutcome::Offline) {
        return LocalServerProbe {
            label,
            base_url: default_url,
            protocol: "systemone".to_string(),
            status: LocalServerStatus::Offline,
            models: Vec::new(),
            recommended_model: None,
            has_decision_model: false,
            latency_ms: None,
        };
    }

    if matches!(v1_outcome, HttpProbeOutcome::AuthRequired) {
        return LocalServerProbe {
            label,
            base_url: default_url,
            protocol: "systemone".to_string(),
            status: LocalServerStatus::AuthRequired,
            models: Vec::new(),
            recommended_model: None,
            has_decision_model: false,
            latency_ms: Some(latency_ms),
        };
    }

    let mut models = Vec::new();
    let mut decision_models = Vec::new();
    let mut last_err = None;

    match v1_outcome {
        HttpProbeOutcome::Ok(text) => match parse_models_response(&text) {
            Ok(ids) => models.extend(ids),
            Err(err) => last_err = Some(err),
        },
        HttpProbeOutcome::HttpError(code) => last_err = Some(format!("HTTP {code}")),
        HttpProbeOutcome::AuthRequired | HttpProbeOutcome::Offline => {}
    }

    // Query Ollama's `/api/tags` to discover `capabilities: ["decision"]` metadata
    // and as a fallback when `/v1/models` is unavailable.
    let tags_url = format!("{trimmed}/api/tags");
    if let HttpProbeOutcome::Ok(text) = get_local_json(&client, &tags_url, api_key)
        && let Ok((tag_models, tag_decisions)) = parse_ollama_tags(&text)
    {
        models.extend(tag_models);
        decision_models.extend(tag_decisions);
    }

    models.sort();
    models.dedup();
    decision_models.sort();
    decision_models.dedup();

    if models.is_empty() {
        return LocalServerProbe {
            label,
            base_url: default_url,
            protocol: "systemone".to_string(),
            status: LocalServerStatus::NoModels(
                last_err.unwrap_or_else(|| "no models installed".to_string()),
            ),
            models,
            recommended_model: None,
            has_decision_model: false,
            latency_ms: Some(latency_ms),
        };
    }

    let (recommended_model, has_decision_model) = pick_jev_model(&models, &decision_models);
    let (protocol, base_url) = select_ollama_endpoint(trimmed, has_decision_model);
    LocalServerProbe {
        label,
        base_url,
        protocol: protocol.to_string(),
        status: LocalServerStatus::Ready,
        models,
        recommended_model,
        has_decision_model,
        latency_ms: Some(latency_ms),
    }
}

/// Probe a local OpenAI-compatible GGUF server (default `http://127.0.0.1:1337/v1/models`).
pub(super) fn probe_openai_local_server(
    label: &str,
    origin: &str,
    api_key: Option<&str>,
) -> LocalServerProbe {
    let trimmed = origin.trim().trim_end_matches('/');
    let base_url = format!("{trimmed}/v1");
    let label = label.to_string();
    let Ok(client) = build_local_client() else {
        return LocalServerProbe {
            label,
            base_url,
            protocol: String::new(),
            status: LocalServerStatus::Offline,
            models: Vec::new(),
            recommended_model: None,
            has_decision_model: false,
            latency_ms: None,
        };
    };

    let started = Instant::now();
    let url = format!("{base_url}/models");
    let outcome = get_local_json(&client, &url, api_key);
    let latency_ms = started.elapsed().as_millis() as u64;

    match outcome {
        HttpProbeOutcome::Offline => LocalServerProbe {
            label,
            base_url,
            protocol: String::new(),
            status: LocalServerStatus::Offline,
            models: Vec::new(),
            recommended_model: None,
            has_decision_model: false,
            latency_ms: None,
        },
        HttpProbeOutcome::AuthRequired => LocalServerProbe {
            label,
            base_url,
            protocol: String::new(),
            status: LocalServerStatus::AuthRequired,
            models: Vec::new(),
            recommended_model: None,
            has_decision_model: false,
            latency_ms: Some(latency_ms),
        },
        HttpProbeOutcome::HttpError(code) => LocalServerProbe {
            label,
            base_url,
            protocol: String::new(),
            status: LocalServerStatus::NoModels(format!("HTTP {code}")),
            models: Vec::new(),
            recommended_model: None,
            has_decision_model: false,
            latency_ms: Some(latency_ms),
        },
        HttpProbeOutcome::Ok(text) => match parse_models_response(&text) {
            Ok(models) => {
                let recommended_model = models.first().cloned();
                LocalServerProbe {
                    label,
                    base_url,
                    protocol: String::new(),
                    status: LocalServerStatus::Ready,
                    models,
                    recommended_model,
                    has_decision_model: false,
                    latency_ms: Some(latency_ms),
                }
            }
            Err(err) => LocalServerProbe {
                label,
                base_url,
                protocol: String::new(),
                status: LocalServerStatus::NoModels(err),
                models: Vec::new(),
                recommended_model: None,
                has_decision_model: false,
                latency_ms: Some(latency_ms),
            },
        },
    }
}

/// Start background auto-discovery for `:11434` and `:1337`.
///
/// When `force` is false, runs at most once per session (and never stacks onto an
/// in-flight probe). Discovered models are automatically seeded into `jev_models` and
/// `llm_models` when those catalogs are empty or already pointing to the matching local port.
pub(super) fn start_local_discovery(
    state: &SharedAppState,
    jev_key: Option<String>,
    llm_key: Option<String>,
    force: bool,
) {
    {
        let Ok(mut guard) = state.lock() else {
            return;
        };
        if guard.local_servers.probing || (!force && guard.local_servers.probed_once) {
            return;
        }
        guard.local_servers.probing = true;
        guard.local_servers.probed_once = true;
    }

    let state = state.clone();
    std::thread::spawn(move || {
        let (jev_probe, llm_probe) = std::thread::scope(|scope| {
            let jev_handle =
                scope.spawn(|| probe_ollama_server(LOCAL_OLLAMA_ORIGIN, jev_key.as_deref()));
            let llm_handle = scope.spawn(|| {
                probe_openai_local_server("Local LLM (:1337)", LOCAL_LLM_ORIGIN, llm_key.as_deref())
            });
            (
                jev_handle.join().unwrap_or_else(|_| LocalServerProbe {
                    label: "Ollama (:11434)".to_string(),
                    base_url: format!("{LOCAL_OLLAMA_ORIGIN}/v1/systemone"),
                    protocol: "systemone".to_string(),
                    status: LocalServerStatus::Offline,
                    models: Vec::new(),
                    recommended_model: None,
                    has_decision_model: false,
                    latency_ms: None,
                }),
                llm_handle.join().unwrap_or_else(|_| LocalServerProbe {
                    label: "Local LLM (:1337)".to_string(),
                    base_url: format!("{LOCAL_LLM_ORIGIN}/v1"),
                    protocol: String::new(),
                    status: LocalServerStatus::Offline,
                    models: Vec::new(),
                    recommended_model: None,
                    has_decision_model: false,
                    latency_ms: None,
                }),
            )
        });

        let Ok(mut guard) = state.lock() else {
            return;
        };

        if jev_probe.status == LocalServerStatus::Ready && !jev_probe.models.is_empty() {
            let configured_url = guard.config.jev_settings.base_url.clone();
            if should_seed_catalog(&guard.jev_models, &configured_url, 11434) {
                guard.jev_models.ids = jev_probe.models.clone();
                guard.jev_models.fetched_for =
                    fetch_key(&jev_probe.base_url, &jev_key).unwrap_or_default();
                guard.jev_models.status = None;
                guard.jev_models.fetching = false;
            }
        }

        if llm_probe.status == LocalServerStatus::Ready && !llm_probe.models.is_empty() {
            let configured_url = guard.config.llm_settings.base_url.clone();
            if should_seed_catalog(&guard.llm_models, &configured_url, 1337) {
                guard.llm_models.ids = llm_probe.models.clone();
                guard.llm_models.fetched_for =
                    fetch_key(&llm_probe.base_url, &llm_key).unwrap_or_default();
                guard.llm_models.status = None;
                guard.llm_models.fetching = false;
            }
        }

        guard.local_servers.jev_server = Some(jev_probe);
        guard.local_servers.llm_server = Some(llm_probe);
        guard.local_servers.probing = false;
    });
}
