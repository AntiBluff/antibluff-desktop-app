//! Mapping from price-feed vendor prefixes to first-party provider slugs.

/// Whether a provider row is the model's own vendor: the feed key is
/// `vendor-model`, and the vendor's head at some dash boundary maps onto the
/// row's provider slug (`z-ai-glm-4.6` → vendor `z-ai` → provider `z.ai`;
/// `meta-llama-…` → provider `meta`).
pub(super) fn first_party(key: &str, provider_slug: &str) -> bool {
    key.match_indices('-')
        .any(|(at, _)| first_party_slugs(&key[..at]).contains(&provider_slug))
}

/// The provider slugs that are a feed-vendor head's own shop, for the vendors
/// the feed spells differently as a provider. A vendor absent from this table
/// lists none, and its models fall to the cheapest row — the estimate stays
/// ≈ either way.
fn first_party_slugs(vendor: &str) -> &'static [&'static str] {
    match vendor {
        "openai" => &["openai"],
        "azure" | "microsoft" => &["azure", "microsoft"],
        "anthropic" => &["anthropic"],
        "google" => &["google", "google-ai-studio"],
        "amazon" => &["amazon", "amazon-bedrock"],
        "deepseek" => &["deepseek"],
        "mistral-ai" | "mistral" => &["mistral"],
        "xai" => &["xai"],
        "z-ai" | "zai" => &["z.ai", "z-ai"],
        "qwen" => &["qwen", "alibaba"],
        "moonshot" | "moonshotai" => &["moonshot", "moonshotai"],
        "meta-llama" | "meta" => &["meta"],
        "cohere" => &["cohere"],
        "sakana" => &["sakana-ai", "sakana"],
        "liquid" => &["liquid"],
        "nvidia" => &["nvidia"],
        "allenai" => &["allenai", "ai2"],
        "tngtech" => &["tngtech"],
        "minimax" => &["minimax"],
        "perplexity" => &["perplexity"],
        "writer" => &["writer"],
        "fireworks" => &["fireworks"],
        "arcee" => &["arcee"],
        "nousresearch" => &["nousresearch"],
        "sao10k" => &["sao10k"],
        "sophosympatheia" => &["sophosympatheia"],
        "morph" => &["morph"],
        "inference-net" => &["inferencenet"],
        "decision-models" => &["decision-models"],
        "ricursiveai" => &["ricursiveai"],
        _ => &[],
    }
}
