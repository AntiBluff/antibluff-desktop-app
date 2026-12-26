//! Local record of packages this Mac should treat as safe.
//!
//! A mark is keyed by the scanned artifact's SHA-256. The desktop app writes
//! it before telling the service, so a later scan of the same bytes is allowed
//! on this machine even if the notification has not landed yet.

mod store;
#[cfg(test)]
mod tests;
mod verdict;

pub use store::{
    load_safe_marks, load_safe_marks_from, merge_safe_marks, remove_safe_mark, safe_marks_contain,
    safe_marks_path, upsert_safe_mark,
};
pub use verdict::{
    primary_finding, reconcile_with_safe_marks, verdict_allows, verdict_from_findings, verdict_rank,
};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// One package version this Mac should treat as safe, keyed by content hash.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SafeMark {
    /// SHA-256 of the scanned artifact the mark covers; stored lower-cased.
    pub content_hash: String,
    /// Ecosystem id, e.g. `npm`, `pypi`, `vscode` (see [`crate::DiscoveredKind::ecosystem_name`]).
    pub ecosystem: String,
    /// Package name the mark was created from.
    pub name: String,
    /// Version the mark was created from.
    pub version: String,
    /// When the user marked it.
    pub marked_at: DateTime<Utc>,
    /// Verdict the item carried before the mark overrode it. Written when the
    /// mark is created so an undo can put it back; `None` on marks saved before
    /// the undo feature existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_verdict: Option<String>,
    /// Risk score from the same scan as [`Self::prior_verdict`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_risk_score: Option<u32>,
}
