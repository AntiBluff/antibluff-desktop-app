//! Built-in catalog price lookup.

use super::catalog_data::CATALOG;
use super::normalize::normalize;

/// A catalog match: what the model costs and where the number came from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogPrice {
    /// USD per 1M prompt/input tokens.
    pub price_in: f64,
    /// USD per 1M completion/output tokens.
    pub price_out: f64,
    /// Short human name, e.g. "Sarvam Prism".
    pub label: &'static str,
    /// Where the number came from, shown in the Settings hint.
    pub note: &'static str,
}

/// The catalog's USD list price for a model name, when it recognizes one.
/// Longest matching prefix wins, so `gpt-4o-mini` never prices as `gpt-4o`.
#[must_use]
pub fn known_model_price(model: &str) -> Option<CatalogPrice> {
    let name = normalize(model);
    if name.is_empty() {
        return None;
    }
    CATALOG
        .iter()
        .filter(|(needle, ..)| name.starts_with(needle))
        .max_by_key(|(needle, ..)| needle.len())
        .map(|&(_, price_in, price_out, label, note)| CatalogPrice {
            price_in,
            price_out,
            label,
            note,
        })
}
