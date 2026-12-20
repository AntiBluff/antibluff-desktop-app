//! Model prices: what a scan's tokens are estimated to cost.
//!
//! Three sources, in order of authority:
//!
//! 1. **Yours** — the USD-per-1M-token prices typed in Settings always win.
//! 2. **Tracked** — [`LivePrices`], a snapshot of the public
//!    `pricepertoken.com` cache the app refreshes at most once a day and
//!    keeps on disk. The configured model name is matched against the feed's
//!    `vendor-model` keys with the same approximation rule the built-in table
//!    uses (longest dash-boundary prefix wins, so `gpt-4o-mini-2024-07-18`
//!    prices as GPT-4o mini). The feed lists many providers per model: the
//!    vendor's own row is taken when present — a list price, as this
//!    catalog holds — else the cheapest complete row stands in.
//! 3. **Catalog** — the built-in table, a snapshot of public list prices
//!    in USD (November 2026; Sarvam's INR list converted at ≈₹90/$, ex-GST)
//!    for models the feed does not carry.
//!
//! Provider prefixes such as `openai/` are ignored when matching either
//! source, a loopback endpoint is your own hardware and estimates as free, and
//! a model no source knows contributes nothing (a lower bound). Sources 2 and
//! 3 are both approximate by design — prices move often, and a stale or
//! missing entry only makes the estimate coarse, never silently exact: the UI
//! marks every not-yours figure as ≈ until you set your own price.

mod catalog;
mod catalog_data;
mod estimate;
mod feed;
mod normalize;
#[cfg(test)]
mod tests;
mod vendors;

pub use catalog::{CatalogPrice, known_model_price};
pub use estimate::{effective_price, effective_price_with_live};
pub use feed::{LivePrice, LivePrices, PRICE_FEED_URL};
pub use normalize::is_local_endpoint;

/// How one auditor channel's price was resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceSource {
    /// The price you typed in Settings — always authoritative.
    Yours,
    /// The live price the tracked feed holds for the configured model name.
    LiveFeed,
    /// The built-in list price for the configured model name.
    Catalog,
    /// A loopback endpoint — assumed free.
    LocalFree,
    /// No price known; this spend contributes nothing (a lower bound).
    Unknown,
}
