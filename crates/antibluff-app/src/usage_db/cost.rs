//! Cost estimation over aggregate token spend using configured, live, or catalog prices.

use antibluff_ipc::{JevSettings, LivePrices, LlmSettings, PriceSource, effective_price_with_live};

use super::queries::UsageTotals;

/// What the estimated cost is made of, so the card can label its own honesty.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CostEstimate {
    /// Estimated dollars at the effective prices.
    pub dollars: f64,
    /// Some spend was priced from the tracked pricepertoken.com snapshot
    /// (shown as ≈ under "Tracked prices").
    pub at_live_prices: bool,
    /// Some spend was priced from the built-in list-price catalog (shown as ≈
    /// under "List prices").
    pub at_catalog_prices: bool,
    /// Some spend ran on a loopback endpoint, assumed free.
    pub local_free: bool,
    /// Some spend has no price at all — the dollars are a lower bound.
    pub unpriced: bool,
}

impl UsageTotals {
    /// The estimated cost of the recorded spend, in USD, at the effective per-model
    /// prices ($ per million tokens): your own when set, else the tracked feed's
    /// price for the configured model, else the built-in list price, else free
    /// for a loopback endpoint — plus how it was priced: feed-backed (≈) spend,
    /// catalog-backed (≈) spend, spend on a local endpoint assumed free, and
    /// spend with no known price at all.
    #[must_use]
    pub fn estimated_cost_detailed(
        &self,
        jev: &JevSettings,
        llm: &LlmSettings,
        live: Option<&LivePrices>,
    ) -> CostEstimate {
        let channels = [
            (
                self.jev_input_tokens,
                self.jev_output_tokens,
                jev.price_per_mtok_in,
                jev.price_per_mtok_out,
                jev.model.as_str(),
                jev.base_url.as_str(),
            ),
            (
                self.llm_input_tokens,
                self.llm_output_tokens,
                llm.price_per_mtok_in,
                llm.price_per_mtok_out,
                llm.model.as_str(),
                llm.base_url.as_str(),
            ),
        ];
        let mut estimate = CostEstimate::default();
        for (tokens_in, tokens_out, user_in, user_out, model, base_url) in channels {
            if tokens_in == 0 && tokens_out == 0 {
                continue; // Nothing spent through this channel; its price cannot matter.
            }
            let (price_in, price_out, source) =
                effective_price_with_live(live, user_in, user_out, model, base_url);
            estimate.dollars += tokens_in as f64 * price_in / 1_000_000.0
                + tokens_out as f64 * price_out / 1_000_000.0;
            match source {
                PriceSource::Yours => {}
                PriceSource::LiveFeed => estimate.at_live_prices = true,
                PriceSource::Catalog => estimate.at_catalog_prices = true,
                PriceSource::LocalFree => estimate.local_free = true,
                PriceSource::Unknown => estimate.unpriced = true,
            }
        }
        estimate
    }
}
