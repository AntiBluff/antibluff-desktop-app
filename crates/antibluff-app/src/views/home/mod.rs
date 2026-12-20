//! The home page: greeting, coverage ring beside the activity chart, stat
//! cards (attention split, estimated spend, unscanned), and the attention
//! list.
//!
//! * [`cache`] — the page snapshot and its view-models.
//! * [`snapshot`] — pure snapshot builders for buckets, status, and attention rows.
//! * [`hero`] — the coverage hero card beside the activity card.
//! * [`view`] — the page render and the navigation callbacks.
//! * [`cards`] — the stat cards under the hero.
//! * [`chart`] — the scan-activity bar chart.
//! * [`attention`] — the "Needs attention" card.
//! * [`scan`] — starting a full-inventory scan.

mod attention;
mod cache;
mod cards;
mod chart;
mod hero;
mod scan;
mod snapshot;
mod view;

pub(crate) use cache::HomeViewCache;
