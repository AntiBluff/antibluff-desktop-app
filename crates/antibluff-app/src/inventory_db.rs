//! Last inventory, including verdicts, in `~/.antibluff/inventory.db`.
//!
//! Startup paints this snapshot immediately. A later disk walk replaces it only
//! after that walk finishes, so a quit mid-rescan leaves the previous snapshot.

use antibluff_ipc::{DiscoveredItem, antibluff_home_dir};
use rusqlite::{Connection, params};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Test override for the snapshot's location; `None` means the real file under `~/.antibluff`.
static DB_OVERRIDE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The snapshot path: the test override when set, else `None` under `cfg!(test)`
/// so plain unit tests never touch the user's snapshot.
fn db_path() -> Option<PathBuf> {
    if let Ok(guard) = DB_OVERRIDE.lock()
        && let Some(path) = guard.clone()
    {
        return Some(path);
    }
    // Other unit tests must not write the real snapshot.
    if cfg!(test) {
        return None;
    }
    Some(antibluff_home_dir().join("inventory.db"))
}

/// Open the snapshot database in WAL mode, creating its parent directory and
/// the `inventory_item` table when absent.
fn open(path: &Path) -> anyhow::Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        CREATE TABLE IF NOT EXISTS inventory_item (
            scan_spec TEXT PRIMARY KEY,
            body TEXT NOT NULL
        );
        ",
    )?;
    Ok(conn)
}

/// Packages and verdicts from the last finished snapshot. Empty when none exists.
pub fn load() -> Vec<DiscoveredItem> {
    let Some(path) = db_path() else {
        return Vec::new();
    };
    load_at(&path).unwrap_or_default()
}

/// Read every stored row as JSON, skipping bodies that fail to parse.
fn load_at(path: &Path) -> anyhow::Result<Vec<DiscoveredItem>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let conn = open(path)?;
    let mut stmt = conn.prepare("SELECT body FROM inventory_item ORDER BY scan_spec")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut items = Vec::new();
    for body in rows {
        let Ok(body) = body else {
            continue;
        };
        if let Ok(item) = serde_json::from_str::<DiscoveredItem>(&body) {
            items.push(item);
        }
    }
    Ok(items)
}

/// Insert or replace these rows. Rows not mentioned stay as they are. The snapshot is a
/// cache the next disk walk rewrites; a failed write is logged, never surfaced to the user.
pub fn upsert(items: &[DiscoveredItem]) {
    let Some(path) = db_path() else {
        return;
    };
    if let Err(err) = upsert_at(&path, items) {
        tracing::warn!("could not update the inventory snapshot: {err:#}");
    }
}

/// Insert or update the given rows in one transaction, keyed by `scan_spec`.
fn upsert_at(path: &Path, items: &[DiscoveredItem]) -> anyhow::Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    let mut conn = open(path)?;
    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO inventory_item (scan_spec, body) VALUES (?1, ?2)
             ON CONFLICT(scan_spec) DO UPDATE SET body = excluded.body",
        )?;
        for item in items {
            if item.scan_spec.is_empty() {
                continue;
            }
            let body = serde_json::to_string(item)?;
            stmt.execute(params![item.scan_spec, body])?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Replace the snapshot with `items`. This runs only after a disk walk finishes; a failed
/// rewrite is logged — the next walk supersedes the snapshot anyway.
pub fn replace_all(items: &[DiscoveredItem]) {
    let Some(path) = db_path() else {
        return;
    };
    if let Err(err) = replace_all_at(&path, items) {
        tracing::warn!("could not rewrite the inventory snapshot: {err:#}");
    }
}

/// Delete every row, then insert `items`, all in one transaction.
fn replace_all_at(path: &Path, items: &[DiscoveredItem]) -> anyhow::Result<()> {
    let mut conn = open(path)?;
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM inventory_item", [])?;
    {
        let mut stmt =
            tx.prepare("INSERT INTO inventory_item (scan_spec, body) VALUES (?1, ?2)")?;
        for item in items {
            if item.scan_spec.is_empty() {
                continue;
            }
            let body = serde_json::to_string(item)?;
            stmt.execute(params![item.scan_spec, body])?;
        }
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{DB_OVERRIDE, load_at, replace_all_at, upsert_at};
    use antibluff_ipc::{APP_NAME_SLUG, DiscoveredItem, DiscoveredKind};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::MutexGuard;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// Points the snapshot at a throwaway database for the guard's lifetime.
    struct TempDb {
        path: PathBuf,
        _guard: MutexGuard<'static, Option<PathBuf>>,
    }

    impl TempDb {
        /// Install a unique temp path as the active override.
        fn new() -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!("{APP_NAME_SLUG}-inventory-{nanos}.db"));
            let mut guard = DB_OVERRIDE.lock().unwrap();
            *guard = Some(path.clone());
            Self {
                path,
                _guard: guard,
            }
        }
    }

    impl Drop for TempDb {
        /// Clear the override and remove the database plus its WAL sidecars.
        fn drop(&mut self) {
            *self._guard = None;
            let _ = fs::remove_file(&self.path);
            let _ = fs::remove_file(self.path.with_extension("db-wal"));
            let _ = fs::remove_file(self.path.with_extension("db-shm"));
        }
    }

    /// A minimal `DiscoveredItem` with the given spec and verdict.
    fn item(spec: &str, verdict: Option<&str>) -> DiscoveredItem {
        DiscoveredItem {
            kind: DiscoveredKind::NpmPackage,
            name: "left-pad".into(),
            version: "1.3.0".into(),
            source_label: "Global npm".into(),
            location_path: "/tmp/left-pad".into(),
            scan_spec: spec.into(),
            last_verdict: verdict.map(str::to_string),
            last_risk_score: verdict.map(|_| 10),
            last_scanned_at: None,
            content_hash: None,
            findings: Vec::new(),
            locations: Vec::new(),
        }
    }

    #[test]
    fn snapshot_roundtrips_verdicts_and_a_finished_walk_drops_stale_rows() {
        let db = TempDb::new();
        upsert_at(&db.path, &[item("npm:left-pad@1.3.0", None)]).unwrap();
        upsert_at(
            &db.path,
            &[
                item("npm:left-pad@1.3.0", Some("CLEAN")),
                item("npm:ms@2.0.0", None),
            ],
        )
        .unwrap();
        let loaded = load_at(&db.path).unwrap();
        assert_eq!(loaded.len(), 2);
        let left = loaded
            .iter()
            .find(|item| item.scan_spec == "npm:left-pad@1.3.0")
            .unwrap();
        assert_eq!(left.last_verdict.as_deref(), Some("CLEAN"));

        replace_all_at(&db.path, &[item("npm:ms@2.0.0", Some("LOW_RISK"))]).unwrap();
        let loaded = load_at(&db.path).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].scan_spec, "npm:ms@2.0.0");
        assert_eq!(loaded[0].last_verdict.as_deref(), Some("LOW_RISK"));
    }
}
