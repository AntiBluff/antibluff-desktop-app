//! The audit usage ledger: one row per scanned package, in `~/.antibluff/usage.db`.
//!
//! Every report a scan produces lands here with the live model spend (tokens in/out,
//! requests — replay-cache hits excluded by the engine), the CPU/wall time of the pipeline
//! run, and the verdict. Totals over the ledger are what the usage card shows: "exactly how
//! much tokens, money and CPU resources are spent on audits". Money is not stored — prices
//! are a policy that changes with the settings; cost is computed from the current prices at
//! read time. A price left unset falls back to the tracked pricepertoken.com snapshot,
//! then the built-in list-price catalog, for the configured model
//! ([`antibluff_ipc::effective_price_with_live`]), and a loopback endpoint estimates as
//! free — so an estimate exists in USD even before you have typed a price, marked
//! approximate (≈).

mod cost;
mod history;
mod queries;
mod store;
#[cfg(test)]
mod tests;

pub use cost::CostEstimate;
pub use history::{HISTORY_DAYS, UsageDay, UsageHistory, history};
#[cfg(test)]
pub use queries::recent;
pub use queries::{UsageRow, UsageTotals, last_spending_row, record, totals};
#[cfg(test)]
pub use store::set_test_path;
