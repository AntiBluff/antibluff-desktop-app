//! Tests for cost estimation across user, live-feed, catalog, and local prices.

use antibluff_ipc::{JevSettings, LivePrices, LlmSettings};

use crate::usage_db::UsageTotals;

/// A feed snapshot small enough to price one model, fetched at a fixed
/// moment, with the vendor's row deliberately disagreeing with the
/// catalog so precedence is observable.
fn feed(body: &str) -> LivePrices {
    LivePrices::parse("2026-11-27T10:00:00+00:00", body).unwrap()
}

#[test]
fn cost_uses_the_configured_prices_per_million_tokens() {
    let totals = UsageTotals {
        jev_input_tokens: 2_000_000,
        jev_output_tokens: 500_000,
        llm_input_tokens: 1_000_000,
        llm_output_tokens: 0,
        ..Default::default()
    };
    let jev = JevSettings {
        price_per_mtok_in: 1.0,
        price_per_mtok_out: 2.0,
        ..JevSettings::default()
    };
    let llm = LlmSettings {
        // Unknown to the catalog, so the unset llm prices contribute nothing.
        model: "my-own-finetune".to_string(),
        ..LlmSettings::default()
    };
    // 2M * $1 + 0.5M * $2 = $3.
    let detailed = totals.estimated_cost_detailed(&jev, &llm, None);
    assert!((detailed.dollars - 3.0).abs() < 1e-9);
    assert!(!detailed.at_catalog_prices);
    assert!(detailed.unpriced); // the llm spend, at a model the catalog does not know
}

#[test]
fn unset_prices_estimate_at_the_builtin_list_prices() {
    // Both configured defaults are in the catalog: sarvam-prism $0.044/$0,
    // deepseekv4.1-flash-1017 $0.156/$0.61 per 1M tokens.
    let totals = UsageTotals {
        jev_input_tokens: 1_000_000,
        llm_input_tokens: 1_000_000,
        llm_output_tokens: 1_000_000,
        ..Default::default()
    };
    let estimate =
        totals.estimated_cost_detailed(&JevSettings::default(), &LlmSettings::default(), None);
    let expect = 0.044 + 0.156 + 0.61;
    assert!((estimate.dollars - expect).abs() < 1e-9);
    assert!(estimate.at_catalog_prices);
    assert!(!estimate.unpriced && !estimate.local_free);
}

#[test]
fn your_price_beats_the_catalog_and_local_endpoints_estimate_free() {
    let local = LlmSettings {
        base_url: "http://localhost:11434/v1".to_string(),
        model: "llama3.2".to_string(),
        ..LlmSettings::default()
    };
    let totals = UsageTotals {
        llm_input_tokens: 500_000,
        ..Default::default()
    };
    let estimate = totals.estimated_cost_detailed(&JevSettings::default(), &local, None);
    assert_eq!(estimate.dollars, 0.0);
    assert!(estimate.local_free);
    assert!(!estimate.at_catalog_prices && !estimate.unpriced);

    // With your own price set, the local guess stands aside.
    let priced = LlmSettings {
        price_per_mtok_in: 3.0,
        price_per_mtok_out: 15.0,
        ..local
    };
    let estimate = totals.estimated_cost_detailed(&JevSettings::default(), &priced, None);
    assert!((estimate.dollars - 1.5).abs() < 1e-9);
    assert!(!estimate.local_free && !estimate.at_catalog_prices && !estimate.unpriced);
}

#[test]
fn the_tracked_feed_prices_models_the_catalog_may_not_know() {
    // glm-4.6 is absent from the built-in catalog; the tracked feed
    // prices it at the vendor's own row, $0.6 in / $2.2 out.
    let live = feed(
        r#"{"z-ai-glm-4.6": [
            {"provider_name": "Venice", "provider_slug": "venice",
             "input_price_per_1m": 0.43, "output_price_per_1m": 1.75},
            {"provider_name": "Z.AI", "provider_slug": "z.ai",
             "input_price_per_1m": 0.6, "output_price_per_1m": 2.2}
        ]}"#,
    );
    let llm = LlmSettings {
        model: "glm-4.6".to_string(),
        ..LlmSettings::default()
    };
    let totals = UsageTotals {
        llm_input_tokens: 1_000_000,
        llm_output_tokens: 1_000_000,
        ..Default::default()
    };
    let estimate = totals.estimated_cost_detailed(&JevSettings::default(), &llm, Some(&live));
    assert!((estimate.dollars - 2.8).abs() < 1e-9);
    assert!(estimate.at_live_prices);
    assert!(!estimate.at_catalog_prices && !estimate.unpriced);
    // Without a snapshot, the same spend has no price at all — the feed
    // was the only source that knew the model.
    let estimate = totals.estimated_cost_detailed(&JevSettings::default(), &llm, None);
    assert!(estimate.unpriced && !estimate.at_live_prices);
}

#[test]
fn a_tracked_price_supersedes_the_catalogs_snapshot_for_the_same_model() {
    // The catalog holds gpt-4o-mini at $0.15/$0.6; a feed that says
    // $0.3/$1.2 wins while both are marked ≈.
    let live = feed(
        r#"{"openai-gpt-4o-mini": [
            {"provider_name": "OpenAI", "provider_slug": "openai",
             "input_price_per_1m": 0.3, "output_price_per_1m": 1.2}
        ]}"#,
    );
    let llm = LlmSettings {
        model: "gpt-4o-mini".to_string(),
        ..LlmSettings::default()
    };
    let totals = UsageTotals {
        llm_input_tokens: 1_000_000,
        llm_output_tokens: 1_000_000,
        ..Default::default()
    };
    let estimate = totals.estimated_cost_detailed(&JevSettings::default(), &llm, Some(&live));
    assert!((estimate.dollars - 1.5).abs() < 1e-9);
    assert!(estimate.at_live_prices && !estimate.at_catalog_prices);
    // The same spend without a snapshot prices from the catalog.
    let estimate = totals.estimated_cost_detailed(&JevSettings::default(), &llm, None);
    assert!((estimate.dollars - 0.75).abs() < 1e-9);
    assert!(estimate.at_catalog_prices && !estimate.at_live_prices);
}
