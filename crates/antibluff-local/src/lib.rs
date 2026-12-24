//! The antibluff detection pipeline embedded in the desktop app.
//!
//! The app used to submit targets to `haltzero_service` and follow its SSE stream. This crate
//! runs the same pipeline locally: one job per call, one report per target, progress events
//! in the shape the app's views already consume, and an on-disk result cache keyed by target
//! and pipeline options; a cache hit is rescored with the current verdict formula, and it
//! only serves while the engine build that produced the cached report still ships.
//!
//! * [`LocalRunner::scan_job`] — scan targets to completion, emitting
//!   [`antibluff_ipc::ScanSseEventDto`].
//! * [`LocalRunner::cached_targets`] — which targets a scan would answer from the cache.
//! * [`runner`] — the process-wide runner, rebuilt when the app's settings change.
//!
//! Stage 4 (Jev + generative auditor) runs only when the app's settings configure it; with
//! no model configured the scan is fully offline-deterministic, exactly like the service
//! running without keys.

mod cache;
mod config;
mod dto;
mod job;
mod local_runner;
mod pipeline;
mod probes;
mod prompts;

#[cfg(test)]
mod tests;

pub use config::EngineSettings;
pub use local_runner::{CachedVerdictLookup, LocalRunner, install_runner, runner};
pub use probes::AuditorProbe;
