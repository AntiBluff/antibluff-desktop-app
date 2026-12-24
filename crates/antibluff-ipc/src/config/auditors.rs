//! Stage-4 auditor connection settings: the Jev questioner and the generative LLM.

use crate::prices::is_local_endpoint;
use serde::{Deserialize, Serialize};

/// Connection settings for the Jev questioner (`JevConfig::from_settings` in the engine).
/// The app fills every field; empty endpoint/model fall back to the defaults there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct JevSettings {
    /// Master toggle for the Jev questioner; an API key or a loopback endpoint is
    /// still required (see [`Self::is_configured`]).
    pub enabled: bool,
    /// The wire protocol the endpoint speaks: `systemone` (Sarvam TypeSafe System One,
    /// the calibrated default) or `openai` (any OpenAI-compatible chat-completions
    /// endpoint). Any other value reads as `systemone`.
    pub protocol: String,
    /// Base URL; blank falls back to the endpoint default in the engine (Sarvam
    /// SystemOne, or OpenAI's chat endpoint under the `openai` protocol).
    pub base_url: String,
    /// API key; absent or blank keeps Stage 4 disabled unless the endpoint is loopback.
    pub api_key: Option<String>,
    /// Model name passed to the endpoint.
    pub model: String,
    /// Sampling temperature for the `openai` (chat) protocol's requests; 0.0 is
    /// the deterministic default the cuts were tuned with. The `systemone`
    /// protocol ignores it — its request carries no sampling parameters.
    pub temperature: f64,
    /// Requests in flight at once. The Sarvam endpoint rejects higher per-key concurrency.
    pub concurrency: u32,
    /// Slices sent in the first round.
    pub max_slices: u32,
    /// Characters of unsliced files sent per package in the second round. 0 turns it off.
    pub sweep_budget_chars: u32,
    pub timeout_secs: u64,
    /// Longest one round of one package may take, waiting for a free slot included.
    pub round_timeout_secs: u64,
    /// How high the broad answer must be for a static finding about code or a binary to
    /// corroborate an undecided package. 1.0 or more turns the rule off. The default 0.45
    /// is the production-calibrated cut; retune it when the protocol is `openai`, whose
    /// probabilities are not calibrated like SystemOne's.
    pub corroborate_static_above: f64,
    /// The same for a static finding about the manifest. Default 0.45.
    pub corroborate_manifest_above: f64,
    /// The same for a LOW-confidence malicious verdict of the generative auditor.
    /// Default 0.4.
    pub corroborate_llm_above: f64,
    /// Your model's price in USD per million prompt/input tokens. 0 (unset) falls back to
    /// the built-in list price for the configured model (see `antibluff_ipc::prices`).
    pub price_per_mtok_in: f64,
    /// $ per million completion/output tokens.
    pub price_per_mtok_out: f64,
}

impl Default for JevSettings {
    /// Sarvam Prism defaults, disabled until an API key is entered.
    fn default() -> Self {
        Self {
            enabled: false,
            protocol: "systemone".to_string(),
            base_url: "https://api.sarvam.ai/v2/systemone".to_string(),
            api_key: None,
            model: "sarvam-prism".to_string(),
            temperature: 0.0,
            concurrency: 8,
            max_slices: 6,
            sweep_budget_chars: 600_000,
            timeout_secs: 90,
            round_timeout_secs: 300,
            corroborate_static_above: 0.45,
            corroborate_manifest_above: 0.45,
            corroborate_llm_above: 0.4,
            price_per_mtok_in: 0.0,
            price_per_mtok_out: 0.0,
        }
    }
}

impl JevSettings {
    /// The protocol as the engine names it: an unrecognized value is the
    /// calibrated `systemone`, never an error.
    #[must_use]
    pub fn protocol_name(&self) -> &str {
        match self.protocol.trim() {
            "openai" => "openai",
            _ => "systemone",
        }
    }

    /// Local workstation preset: native SystemOne (`tev1`) on loopback `:11434`,
    /// running keyless.
    #[must_use]
    pub fn local_workstation() -> Self {
        Self {
            enabled: true,
            protocol: "systemone".to_string(),
            base_url: "http://127.0.0.1:11434/v1/systemone".to_string(),
            api_key: None,
            model: "tev1".to_string(),
            temperature: 0.0,
            price_per_mtok_in: 0.0,
            price_per_mtok_out: 0.0,
            ..Self::default()
        }
    }

    /// Stage 4 actually runs: the toggle is on and either an API key is present
    /// or the endpoint is loopback (a local server needs no key under either
    /// `systemone` or `openai`, matching the engine's loopback rule).
    #[must_use]
    pub fn is_configured(&self) -> bool {
        let keyless_local = is_local_endpoint(&self.base_url);
        self.enabled && (has_non_empty_key(self.api_key.as_deref()) || keyless_local)
    }
}

/// Connection settings for the generative auditor (`LlmConfig::from_settings` in the engine):
/// any OpenAI-compatible chat-completions endpoint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LlmSettings {
    /// Master toggle for the generative auditor; a key or loopback endpoint is still
    /// required (see [`Self::is_configured`]).
    pub enabled: bool,
    /// Any OpenAI-compatible chat-completions base URL.
    pub base_url: String,
    /// API key; loopback endpoints run without one.
    pub api_key: Option<String>,
    /// Model name passed to the chat-completions endpoint.
    pub model: String,
    /// Sampling temperature; 0.0 is deterministic.
    pub temperature: f64,
    /// Per-request timeout in seconds.
    pub timeout_secs: u64,
    /// `None` lets the engine apply its per-endpoint default (8192 for Sarvam chat models).
    pub max_tokens: Option<u32>,
    /// `None` lets the engine apply its per-endpoint default ("none" for Sarvam chat models).
    pub reasoning_effort: Option<String>,
    /// Your model's price in USD per million prompt/input tokens. 0 (unset) falls back to
    /// the built-in list price for the configured model (see `antibluff_ipc::prices`).
    pub price_per_mtok_in: f64,
    /// $ per million completion/output tokens.
    pub price_per_mtok_out: f64,
}

impl Default for LlmSettings {
    /// Sarvam's DeepSeek V4.1 Flash on `api.sarvam.ai/v2`, disabled until configured.
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: "https://api.sarvam.ai/v2".to_string(),
            api_key: None,
            model: "deepseekv4.1-flash-1017".to_string(),
            temperature: 0.0,
            timeout_secs: 120,
            max_tokens: None,
            reasoning_effort: None,
            price_per_mtok_in: 0.0,
            price_per_mtok_out: 0.0,
        }
    }
}

impl LlmSettings {
    /// Local workstation preset: OpenAI-compatible local LLM server on loopback `:1337`.
    #[must_use]
    pub fn local_workstation() -> Self {
        Self {
            enabled: true,
            base_url: "http://127.0.0.1:1337/v1".to_string(),
            api_key: None,
            model: String::new(),
            temperature: 0.0,
            price_per_mtok_in: 0.0,
            price_per_mtok_out: 0.0,
            ..Self::default()
        }
    }

    /// The auditor runs when enabled and either a key is set or the endpoint is loopback,
    /// matching the engine's "local servers need no key" rule.
    #[must_use]
    pub fn is_configured(&self) -> bool {
        self.enabled
            && (has_non_empty_key(self.api_key.as_deref()) || is_local_endpoint(&self.base_url))
    }
}

/// Whether an optional API key contains non-whitespace characters.
fn has_non_empty_key(key: Option<&str>) -> bool {
    key.is_some_and(|value| !value.trim().is_empty())
}
