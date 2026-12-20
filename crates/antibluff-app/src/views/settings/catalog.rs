//! Provider model-list fetching, candidate URL resolution, and response parsing.

use crate::state::{ModelCatalog, RuntimeAppState, SharedAppState};
use antibluff_ipc::is_local_endpoint;
use serde_json::Value;

/// Which auditor's model dropdown a fetch or a pick belongs to. Each slot has
/// its own catalog in the shared state, its own element ids, and its own form
/// fields.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ModelSlot {
    /// The Jev questioner. Under the chat protocol its models are listed at
    /// the endpoint's own base; under SystemOne at the provider's listing
    /// route, derived from the configured base (see [`models_candidate_urls`]).
    Jev,
    /// The generative auditor, always OpenAI-compatible.
    Llm,
}

impl ModelSlot {
    pub(super) fn catalog(self, state: &mut RuntimeAppState) -> &mut ModelCatalog {
        match self {
            Self::Jev => &mut state.jev_models,
            Self::Llm => &mut state.llm_models,
        }
    }

    pub(super) fn popover_id(self) -> &'static str {
        match self {
            Self::Jev => "jev-models-menu",
            Self::Llm => "llm-models-menu",
        }
    }

    /// Prefix for one model row's element id; the row index completes it.
    pub(super) fn row_id(self) -> &'static str {
        match self {
            Self::Jev => "mdl-jev",
            Self::Llm => "mdl-llm",
        }
    }

    pub(super) fn reload_id(self) -> &'static str {
        match self {
            Self::Jev => "mdl-jev-reload",
            Self::Llm => "mdl-llm-reload",
        }
    }

    pub(super) fn scroll_id(self) -> &'static str {
        match self {
            Self::Jev => "mdl-jev-scroll",
            Self::Llm => "mdl-llm-scroll",
        }
    }
}

/// The catalog identity for one endpoint and key: the models the provider
/// lists belong to this pair, so a change in either triggers a refetch.
/// `None` means the endpoint cannot be asked for models — no key anywhere
/// except a loopback host.
pub(super) fn fetch_key(base_url: &str, api_key: &Option<String>) -> Option<String> {
    let key = api_key
        .as_deref()
        .map(str::trim)
        .filter(|key| !key.is_empty());
    if key.is_none() && !is_local_endpoint(base_url) {
        return None;
    }
    Some(format!(
        "{}|{}",
        base_url.trim().trim_end_matches('/'),
        key.unwrap_or("")
    ))
}

/// The listing routes to try for one auditor's endpoint, most likely first.
///
/// The chat protocol — and the generative auditor — list at their own base
/// (`GET {base}/models`, the OpenAI-compatible rule). The SystemOne protocol
/// posts to a `/systemone` route, and its providers list models at the
/// parent: TypeSafe documents `GET /v1/models` beside `POST /v1/systemone`,
/// Sarvam serves `GET /v2/models` beside `POST /v2/systemone`. A base ending
/// in `/systemone` therefore tries the parent first, then the route itself —
/// a gateway that mounts a listing beside its own SystemOne route still
/// answers. Any other base shape gets the one OpenAI-compatible candidate.
pub(super) fn models_candidate_urls(
    slot: ModelSlot,
    protocol: &str,
    base_url: &str,
) -> Vec<String> {
    let trimmed = base_url.trim().trim_end_matches('/');
    let base = trimmed.strip_suffix("/chat/completions").unwrap_or(trimmed);
    if slot == ModelSlot::Jev
        && protocol == "systemone"
        && let Some(parent) = base.strip_suffix("/systemone")
    {
        return vec![format!("{parent}/models"), format!("{base}/models")];
    }
    vec![format!("{base}/models")]
}

/// Parse one provider's model list. The OpenAI-compatible shape
/// `{"data": [{"id": …}, …]}` — what Sarvam, OpenAI, OpenRouter and Ollama
/// return — and a bare top-level array of the same entries are both accepted,
/// so a provider that skips the wrapper still lists.
pub(super) fn parse_models_response(text: &str) -> Result<Vec<String>, String> {
    let doc: Value =
        serde_json::from_str(text).map_err(|e| format!("the response is not JSON: {e}"))?;
    let entries = doc
        .as_array()
        .or_else(|| doc.get("data").and_then(Value::as_array));
    let mut ids: Vec<String> = entries
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.get("id").and_then(Value::as_str).map(str::to_string))
        .collect();
    if ids.is_empty() {
        return Err("the endpoint listed no models".to_string());
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

/// Fetch one provider's model list, trying each candidate listing route in
/// order and keeping the first that answers with a list. A loopback host is
/// asked without a key; anywhere else refuses to run without one, the same
/// rule the auditors apply.
fn fetch_provider_models(
    slot: ModelSlot,
    protocol: &str,
    base_url: &str,
    api_key: Option<&str>,
) -> Result<Vec<String>, String> {
    let candidates = models_candidate_urls(slot, protocol, base_url);
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("could not build the request: {e}"))?;
    let mut last_error = String::new();
    for url in &candidates {
        let mut request = client.get(url);
        if let Some(key) = api_key.map(str::trim).filter(|key| !key.is_empty()) {
            request = request.bearer_auth(key);
        }
        let response = match request.send() {
            Ok(response) => response,
            Err(e) => {
                last_error = format!("connection failed: {e}");
                continue;
            }
        };
        let status = response.status().as_u16();
        let text = match response.text() {
            Ok(text) => text,
            Err(e) => {
                last_error = format!("connection failed: {e}");
                continue;
            }
        };
        if status != 200 {
            let snippet: String = text.chars().take(200).collect();
            last_error = format!("HTTP {status}: {snippet}");
            continue;
        }
        match parse_models_response(&text) {
            Ok(ids) => return Ok(ids),
            Err(err) => last_error = err,
        }
    }
    if candidates.len() > 1 {
        let also_tried = candidates[1..].join(", ");
        Err(format!("{last_error} · also tried {also_tried}"))
    } else {
        Err(last_error)
    }
}

/// Runs on a background thread: fetch the endpoint's model list and file it
/// in the slot's catalog, where the Settings dropdown finds it.
fn run_model_fetch(
    state: SharedAppState,
    slot: ModelSlot,
    protocol: String,
    base_url: String,
    api_key: Option<String>,
) {
    let result = fetch_provider_models(slot, &protocol, &base_url, api_key.as_deref());
    let want = fetch_key(&base_url, &api_key).unwrap_or_default();
    let Ok(mut guard) = state.lock() else {
        return;
    };
    let catalog = slot.catalog(&mut guard);
    catalog.fetching = false;
    catalog.fetched_for = want;
    match result {
        Ok(ids) => {
            catalog.ids = ids;
            catalog.status = None;
        }
        Err(err) => {
            catalog.ids.clear();
            catalog.status = Some(err);
        }
    }
}

/// Decide whether the catalog needs a fetch for this endpoint+key and start
/// one on a background thread. The caller holds the state lock; `force`
/// refetches even when the list on file was fetched for this same pair (the
/// Reload row), while an in-flight fetch is never stacked onto.
pub(super) fn start_model_fetch(
    catalog: &mut ModelCatalog,
    state: &SharedAppState,
    slot: ModelSlot,
    protocol: &str,
    base_url: &str,
    api_key: &Option<String>,
    force: bool,
) {
    let Some(want) = fetch_key(base_url, api_key) else {
        return;
    };
    if catalog.fetching || (!force && catalog.fetched_for == want) {
        return;
    }
    catalog.fetching = true;
    catalog.status = Some("Loading models…".to_string());
    let state = state.clone();
    let protocol = protocol.to_string();
    let base_url = base_url.to_string();
    let api_key = api_key.clone();
    std::thread::spawn(move || run_model_fetch(state, slot, protocol, base_url, api_key));
}
