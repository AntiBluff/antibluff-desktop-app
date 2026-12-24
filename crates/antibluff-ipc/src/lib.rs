//! Shared contract for the AntiBluff desktop app and `antibluff-shim` CLI.
//!
//! This crate owns three things:
//!
//! * well-known filesystem locations and endpoints (`paths`),
//! * the wire DTOs exchanged over local IPC and with the scan engine
//!   (`scan`, `ipc`),
//! * the persisted config and runtime state model (`config`, `persisted`,
//!   `discovered`, `safe_marks`).
//!
//! Every public item is re-exported from the crate root so downstream crates
//! keep a single flat import surface, e.g. `antibluff_ipc::FindingDto`.

mod branding;
mod config;
mod discovered;
mod ipc;
mod paths;
mod persisted;
mod prices;
mod safe_marks;
mod scan;

pub use branding::{
    APP_NAME, APP_NAME_SLUG, app_wordmark, banner_shield_active, banner_signed_out, env_var,
    home_dir_name, launchd_audit_label, rc_marker, shim_binary_name, skills_dir_name,
    systemd_audit_unit, update_repo_default, windows_audit_task,
};
pub use config::{
    AppPersistedConfig, AvailableUpdate, InventorySettings, JevArrangementSettings,
    JevQuestionSettings, JevSettings, LlmPromptSettings, LlmSettings, ProjectTypeSettings,
    PromptContextSettings, PromptSettings, SkillSettings,
};
pub use discovered::{DiscoveredItem, DiscoveredKind, SCAN_FAILED_VERDICT};
pub use ipc::{CachedDecision, IpcRequest, IpcResponseFrame};
pub use paths::{
    DEFAULT_IPC_TCP_ADDR, antibluff_config_path, antibluff_home_dir, antibluff_quarantine_dir,
    antibluff_shims_dir, antibluff_skills_dir, antibluff_state_path, compute_device_fingerprint,
    compute_device_name, migrate_legacy_home_dir,
};
pub use persisted::{
    InterceptionLogEntry, PersistedItemRecord, PersistedQuarantine, PersistedRuntime,
    PersistedScanProgress, PersistedScanSession, PersistedUi,
};
pub use prices::{
    CatalogPrice, LivePrice, LivePrices, PRICE_FEED_URL, PriceSource, effective_price,
    effective_price_with_live, is_local_endpoint, known_model_price,
};
pub use safe_marks::{
    SafeMark, load_safe_marks, load_safe_marks_from, merge_safe_marks, primary_finding,
    reconcile_with_safe_marks, remove_safe_mark, safe_marks_contain, safe_marks_path,
    upsert_safe_mark, verdict_allows, verdict_from_findings,
};
pub use scan::{
    FindingDto, ItemLocation, ModelUsageDto, ScanJobResponseDto, ScanOptionsDto, ScanReportDto,
    ScanSseEventDto, ScanUsageDto,
};
