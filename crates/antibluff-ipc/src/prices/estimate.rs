//! Effective price resolution combining user overrides, loopback detection,
//! live feed snapshots, and the built-in catalog.

use super::{LivePrices, PriceSource, is_local_endpoint, known_model_price};

/// Resolve one auditor channel's effective USD/1M price pair. Your own price,
/// when either half is set, always wins; otherwise a loopback endpoint
/// estimates as free; then the tracked feed's price for the model name, when
/// a live snapshot is at hand; then the built-in catalog's list price.
#[must_use]
pub fn effective_price_with_live(
    live: Option<&LivePrices>,
    user_in: f64,
    user_out: f64,
    model: &str,
    base_url: &str,
) -> (f64, f64, PriceSource) {
    let usable = |price: f64| price.is_finite() && price > 0.0;
    if usable(user_in) || usable(user_out) {
        return (
            if usable(user_in) { user_in } else { 0.0 },
            if usable(user_out) { user_out } else { 0.0 },
            PriceSource::Yours,
        );
    }
    if is_local_endpoint(base_url) {
        return (0.0, 0.0, PriceSource::LocalFree);
    }
    if let Some(price) = live.and_then(|prices| prices.price(model)) {
        return (price.price_in, price.price_out, PriceSource::LiveFeed);
    }
    match known_model_price(model) {
        Some(price) => (price.price_in, price.price_out, PriceSource::Catalog),
        None => (0.0, 0.0, PriceSource::Unknown),
    }
}

/// The same resolution with no live snapshot at hand: the built-in catalog
/// alone answers.
#[must_use]
pub fn effective_price(
    user_in: f64,
    user_out: f64,
    model: &str,
    base_url: &str,
) -> (f64, f64, PriceSource) {
    effective_price_with_live(None, user_in, user_out, model, base_url)
}
