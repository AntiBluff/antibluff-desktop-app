//! The runtime state shared by the window, the background threads, and the
//! IPC/shim entry points.
//!
//! * [`runtime`] — `RuntimeAppState` and its constructors.
//! * [`types`] — progress snapshots, model catalogs, and the skills snapshot.
//! * [`persist`] — writing `state.json` synchronously or coalesced in the background.
//! * [`discovery_flow`] / [`discovery_merge`] — the full disk walk and per-source inventory loads.
//! * [`remote`] — local safe marks and findings collection.
//!
//! The scan-session entry points are re-exported here from [`crate::scan_runtime`]
//! so callers import everything from `crate::state`.

mod branding;
mod discovery_flow;
mod discovery_merge;
mod persist;
mod remote;
mod runtime;
mod types;

pub use discovery_flow::{
    set_all_inventory_sources, set_inventory_source_enabled, spawn_discover_environment,
    spawn_load_source,
};
pub use persist::{persist_runtime, persist_runtime_async};
pub(crate) use remote::update_os_dock_from_bg;
pub use remote::{collect_all_findings, mark_item_safe, toggle_cli_shims, unmark_item_safe};
pub use runtime::{RuntimeAppState, SharedAppState};
pub use types::{
    ActiveScanProgress, DiscoveryProgress, LocalServerProbe, LocalServerStatus,
    LocalServersSnapshot, ModelCatalog, SkillsSnapshotEntry, refresh_skills_snapshot,
};

pub use crate::scan_runtime::{
    checkpoint_session, execute_remote_scan_blocking, run_persisted_session_with,
    spawn_remote_scan, spawn_scan_queue,
};
