use super::*;

#[test]
fn the_app_defaults_are_in_the_catalog() {
    let prism = known_model_price("sarvam-prism").unwrap();
    assert_eq!(prism.label, "Sarvam Prism");
    assert!((prism.price_in - 0.044).abs() < 1e-12);
    assert_eq!(prism.price_out, 0.0);

    let flash = known_model_price("deepseekv4.1-flash-1017").unwrap();
    assert!((flash.price_in - 0.156).abs() < 1e-12);
    assert!((flash.price_out - 0.61).abs() < 1e-12);
}

#[test]
fn the_longest_prefix_wins() {
    // The mini model, not its parent 4o; a date suffix prices like its family.
    let mini = known_model_price("gpt-4o-mini-2024-07-18").unwrap();
    assert!((mini.price_in - 0.15).abs() < 1e-12);
    assert!((mini.price_out - 0.60).abs() < 1e-12);

    let sonnet = known_model_price("claude-sonnet-4-5-20250929").unwrap();
    assert_eq!(sonnet.label, "Claude Sonnet 4.5");
}

#[test]
fn provider_prefixes_are_ignored() {
    let via_openai = known_model_price("openai/gpt-4.1").unwrap();
    assert!((via_openai.price_in - 2.0).abs() < 1e-12);
    assert!(known_model_price("sarvam/deepseekv4.1-flash-1017").is_some());
    // Stacked aggregator prefixes strip too.
    assert!(known_model_price("openrouter/openai/gpt-4.1").is_some());
}

#[test]
fn unknown_and_empty_names_have_no_price() {
    assert!(known_model_price("").is_none());
    assert!(known_model_price("   ").is_none());
    assert!(known_model_price("my-own-finetune").is_none());
    assert!(known_model_price("claude-9000").is_none());
}

#[test]
fn your_own_price_beats_the_catalog() {
    let (price_in, price_out, source) =
        effective_price(1.0, 0.0, "gpt-4o", "https://api.openai.com/v1");
    assert_eq!(
        (price_in, price_out, source),
        (1.0, 0.0, PriceSource::Yours)
    );
}

#[test]
fn loopback_endpoints_estimate_as_free() {
    for url in [
        "http://localhost:11434/v1",
        "http://127.0.0.1:8000/v1",
        "http://[::1]:8080/v1",
    ] {
        assert!(is_local_endpoint(url));
        let (price_in, price_out, source) = effective_price(0.0, 0.0, "llama3.2", url);
        assert_eq!(
            (price_in, price_out, source),
            (0.0, 0.0, PriceSource::LocalFree)
        );
    }
    // Remote endpoints do not get the free guess.
    assert!(!is_local_endpoint("https://api.sarvam.ai/v2"));
}

// ── The tracked feed ────────────────────────────────────────────────────

/// A trimmed but true-to-shape pricepertoken.com excerpt: several
/// providers per model, a vendor that spells itself differently as a
/// provider (`z.ai`), a multi-dash vendor, a model with no complete price
/// row, and a key that is not an array at all. The OpenAI row deliberately
/// disagrees with the built-in catalog so precedence is observable.
const FEED: &str = r#"{
    "openai-gpt-4o-mini": [
        {"provider_name": "OpenAI", "provider_slug": "openai", "input_price_per_1m": 0.5, "output_price_per_1m": 2.0},
        {"provider_name": "OpenRouter", "provider_slug": "openrouter", "input_price_per_1m": 0.1, "output_price_per_1m": 0.4}
    ],
    "z-ai-glm-4.6": [
        {"provider_name": "Venice", "provider_slug": "venice", "input_price_per_1m": 0.43, "output_price_per_1m": 1.75},
        {"provider_name": "Z.AI", "provider_slug": "z.ai", "input_price_per_1m": 0.6, "output_price_per_1m": 2.2}
    ],
    "meta-llama-llama-3.2-1b-instruct": [
        {"provider_name": "Novita", "provider_slug": "novita", "input_price_per_1m": 0.02, "output_price_per_1m": 0.02},
        {"provider_name": "Together", "provider_slug": "together", "input_price_per_1m": 0.06, "output_price_per_1m": 0.06}
    ],
    "decision-models-baseten-groundhog": [
        {"provider_name": "BaseTen", "provider_slug": "baseten", "input_price_per_1m": 0.035, "output_price_per_1m": null}
    ],
    "not-an-array": 7
}"#;

/// The excerpt parsed once, fetched at a fixed moment.
fn feed() -> LivePrices {
    LivePrices::parse("2026-11-27T10:00:00+00:00", FEED).unwrap()
}

#[test]
fn the_feed_prices_a_model_its_family_and_its_aggregator_ids() {
    let prices = feed();
    // The exact name, a dated variant, and a provider-prefixed id all
    // resolve to the same tracked price.
    for name in ["gpt-4o-mini", "GPT-4O-MINI", "gpt-4o-mini-2024-07-18"] {
        let price = prices.price(name).unwrap();
        assert!((price.price_in - 0.5).abs() < 1e-12);
        assert!((price.price_out - 2.0).abs() < 1e-12);
    }
    // A name the feed does not carry at all prices nothing here.
    assert!(prices.price("gpt-4o").is_none());
    assert!(prices.price("").is_none());
    assert!(prices.price("   ").is_none());
}

#[test]
fn a_multi_dash_vendor_splits_before_the_model_half() {
    let prices = feed();
    // The vendor half is `meta-llama`, the model half `llama-3.2-…` — the
    // configured name is only the latter. No Meta row exists, so the
    // cheapest complete row stands in.
    let price = prices.price("llama-3.2-1b-instruct").unwrap();
    assert!((price.price_in - 0.02).abs() < 1e-12);
    assert_eq!(price.label, "cheapest of 2 providers");
}

#[test]
fn the_vendors_own_row_beats_the_cheaper_aggregators() {
    let prices = feed();
    // Venice lists glm-4.6 cheaper than Z.AI itself; the list price wins.
    let price = prices.price("glm-4.6").unwrap();
    assert!((price.price_in - 0.6).abs() < 1e-12);
    assert!((price.price_out - 2.2).abs() < 1e-12);
    assert_eq!(price.label, "Z.AI");
    assert_eq!(price.note, "pricepertoken.com 2026-11-27 · Z.AI");
}

#[test]
fn unpriceable_and_malformed_rows_are_skipped_not_fatal() {
    let prices = feed();
    // The groundhog row lists no output price, and one key is not an
    // array; both are skipped while everything else still prices.
    assert!(prices.price("baseten-groundhog").is_none());
    assert_eq!(prices.len(), 3);
    assert!(!prices.is_empty());
    // A body that is not a JSON object at all does not parse.
    assert!(LivePrices::parse("2026-11-27T10:00:00+00:00", "[1, 2]").is_err());
}

#[test]
fn a_model_missing_from_the_feed_falls_back_to_the_catalog() {
    // Nothing in the excerpt knows GPT-4o; the built-in list price answers.
    let (price_in, price_out, source) = effective_price_with_live(
        Some(&feed()),
        0.0,
        0.0,
        "gpt-4o",
        "https://api.openai.com/v1",
    );
    assert_eq!(
        (price_in, price_out, source),
        (2.5, 10.0, PriceSource::Catalog)
    );
    // The app's Sarvam defaults are not in the feed either.
    let (price_in, _, source) =
        effective_price_with_live(Some(&feed()), 0.0, 0.0, "sarvam-prism", "https://x/v2");
    assert!((price_in - 0.044).abs() < 1e-12);
    assert_eq!(source, PriceSource::Catalog);
}

#[test]
fn a_tracked_price_supersedes_the_catalogs_snapshot() {
    // The excerpt's OpenAI row ($0.5/$2.0) beats the built-in catalog's
    // $0.15/$0.6 for the same model.
    let (price_in, price_out, source) = effective_price_with_live(
        Some(&feed()),
        0.0,
        0.0,
        "gpt-4o-mini",
        "https://api.openai.com/v1",
    );
    assert_eq!(
        (price_in, price_out, source),
        (0.5, 2.0, PriceSource::LiveFeed)
    );
    // Without a snapshot, the same name prices from the catalog.
    let (_, _, source) = effective_price(0.0, 0.0, "gpt-4o-mini", "https://api.openai.com/v1");
    assert_eq!(source, PriceSource::Catalog);
}

#[test]
fn yours_and_local_endpoints_still_beat_the_tracked_price() {
    let feed = feed();
    let (_, _, source) =
        effective_price_with_live(Some(&feed), 1.0, 0.0, "gpt-4o-mini", "https://api.x/v1");
    assert_eq!(source, PriceSource::Yours);
    let (_, _, source) = effective_price_with_live(
        Some(&feed),
        0.0,
        0.0,
        "gpt-4o-mini",
        "http://localhost:11434/v1",
    );
    assert_eq!(source, PriceSource::LocalFree);
}
