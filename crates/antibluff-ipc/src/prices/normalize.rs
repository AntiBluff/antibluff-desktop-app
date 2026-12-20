//! Model-name normalization and loopback endpoint detection.

/// Prefixes proxies and aggregators put on model ids, stripped (repeatedly, so
/// `openrouter/openai/gpt-4o` still prices as `gpt-4o`) before any catalog or
/// feed matching.
const MODEL_ID_PREFIXES: &[&str] = &[
    "openai/",
    "openrouter/",
    "azure/",
    "azure-openai/",
    "anthropic/",
    "google/",
    "google-ai-studio/",
    "amazon-bedrock/",
    "sarvam/",
    "deepseek/",
    "moonshot/",
    "moonshotai/",
    "mistralai/",
    "mistral/",
    "meta/",
    "meta-llama/",
    "qwen/",
    "alibaba/",
    "nvidia/",
    "together/",
    "groq/",
    "xai/",
    "z-ai/",
    "zai/",
    "minimax/",
    "cohere/",
    "perplexity/",
    "sakana/",
    "allenai/",
    "fireworks/",
    "tngtech/",
    "sao10k/",
    "liquid/",
    "deepinfra/",
    "novita/",
    "featherless/",
];

/// Lower-cased, trimmed, and stripped of the provider prefixes proxies add.
pub(super) fn normalize(model: &str) -> String {
    let lowered = model.trim().to_ascii_lowercase();
    let mut rest = lowered.as_str();
    while let Some(stripped) = MODEL_ID_PREFIXES
        .iter()
        .find_map(|prefix| rest.strip_prefix(prefix))
    {
        rest = stripped;
    }
    rest.trim().to_string()
}

/// Same rule the engine uses for "needs no key": a loopback endpoint is your own
/// hardware. `host:port` spellings included.
#[must_use]
pub fn is_local_endpoint(base_url: &str) -> bool {
    let url = base_url.trim();
    contains_ignore_ascii_case(url, "localhost")
        || url.contains("127.0.0.1")
        || url.contains("::1")
        || url.contains("0.0.0.0")
}

/// Byte-wise ASCII case-insensitive substring test without allocating.
fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    let needle = needle.as_bytes();
    if needle.is_empty() {
        return true;
    }
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle))
}
