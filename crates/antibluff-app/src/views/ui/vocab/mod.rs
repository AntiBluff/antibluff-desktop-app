//! Shared vocabulary: scan-stage labels, batch counters, inventory counting,
//! and the verdict semantics every page derives its words and numbers from.

mod progress;
mod summary;
#[cfg(test)]
mod tests;
mod verdict;

pub use progress::{
    batch_count_label, cost_readout, parse_batch_item, scanning_line, split_batch_item, stage_label,
};
#[cfg(test)]
pub use summary::open_findings;
pub use summary::{InventorySummary, batch_progress_pct, item_category, item_findings, share_pct};
pub use verdict::{VerdictCategory, severity_color, verdict_meta};
