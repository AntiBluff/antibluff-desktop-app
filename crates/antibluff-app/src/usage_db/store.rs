//! SQLite connection and schema initialization for the audit usage ledger.

use antibluff_ipc::antibluff_home_dir;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Test override for the ledger's location; `None` means the real file under `~/.antibluff`.
static DB_OVERRIDE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Direct tests at a throwaway database instead of the user's ledger.
#[cfg(test)]
pub fn set_test_path(path: Option<PathBuf>) {
    if let Ok(mut guard) = DB_OVERRIDE.lock() {
        *guard = path;
    }
}

/// The ledger path: the test override when set, else `None` under `cfg!(test)`
/// so plain unit tests never write the user's ledger.
pub(super) fn db_path() -> Option<PathBuf> {
    if let Ok(guard) = DB_OVERRIDE.lock()
        && let Some(path) = guard.as_ref()
    {
        return Some(path.clone());
    }
    // Other unit tests must not write the real ledger.
    if cfg!(test) {
        return None;
    }
    Some(antibluff_home_dir().join("usage.db"))
}

/// Open the ledger in WAL mode, creating its parent directory and the
/// `scan_usage` schema when absent.
pub(super) fn open(path: &Path) -> anyhow::Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        CREATE TABLE IF NOT EXISTS scan_usage (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            recorded_at TEXT NOT NULL,
            target TEXT NOT NULL,
            resolved_name TEXT NOT NULL,
            resolved_version TEXT NOT NULL,
            engine_version TEXT,
            verdict TEXT NOT NULL,
            risk_score INTEGER NOT NULL,
            cache_hit INTEGER NOT NULL,
            jev_model TEXT,
            jev_requests INTEGER NOT NULL,
            jev_input_tokens INTEGER NOT NULL,
            jev_output_tokens INTEGER NOT NULL,
            llm_model TEXT,
            llm_requests INTEGER NOT NULL,
            llm_input_tokens INTEGER NOT NULL,
            llm_output_tokens INTEGER NOT NULL,
            cpu_ms INTEGER NOT NULL,
            wall_ms INTEGER NOT NULL
        );
        ",
    )?;
    Ok(conn)
}
