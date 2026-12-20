//! Top-level desktop runtime snapshot (`~/.antibluff/state.json`) and its atomic I/O.

use super::{InterceptionLogEntry, PersistedItemRecord, PersistedScanSession, PersistedUi};
use crate::paths::antibluff_state_path;
use crate::scan::ScanJobResponseDto;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;

/// Desktop runtime snapshot (`~/.antibluff/state.json`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistedRuntime {
    /// Scans that were queued or running when the app last wrote state; resumed on launch.
    pub scan_sessions: Vec<PersistedScanSession>,
    /// The interception log, newest last.
    pub interception_log: Vec<InterceptionLogEntry>,
    /// Last scan result per spec, keyed by the inventory item's `scan_spec`.
    pub item_records: HashMap<String, PersistedItemRecord>,
    /// The most recent finished jobs, newest first.
    pub recent_scans: Vec<ScanJobResponseDto>,
    /// Live footer text: scan progress, errors, audit-registration status.
    pub status_banner: String,
    /// Window chrome that reopens as the user left it.
    pub ui: PersistedUi,
}

impl PersistedRuntime {
    /// Reads `~/.antibluff/state.json`; a missing or corrupt file yields defaults.
    #[must_use]
    pub fn load() -> Self {
        let path = antibluff_state_path();
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// Writes state atomically — temp file, then rename — so a crash mid-write can
    /// never truncate `state.json`.
    pub fn save(&self) -> anyhow::Result<()> {
        let path = antibluff_state_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec(self)?)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }
}
