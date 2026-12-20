//! Headless `--scheduled-audit` run, guarded by a PID lock file.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use antibluff_ipc::{APP_NAME, AppPersistedConfig, PersistedRuntime, antibluff_home_dir};

use super::time::{audit_slot_due, due_slot_date, should_run_scheduled_audit};
use crate::discovery::discover_environment;
use crate::inventory_db;
use crate::scan_runtime::{dedupe_scan_targets, execute_remote_scan_blocking};
use crate::state::RuntimeAppState;

/// Entry point for `--scheduled-audit`. Does not open the window.
pub fn run_scheduled_audit() -> i32 {
    let config = AppPersistedConfig::load();
    let now = chrono::Local::now();
    let due = audit_slot_due(
        now,
        config.scheduled_audit_minutes,
        config.last_scheduled_audit_day.as_deref(),
    );
    let lock = try_acquire_lock(&audit_lock_path());
    if !should_run_scheduled_audit(config.scheduled_audit_enabled, lock.is_some(), due) {
        return 0;
    }
    let _lock = lock;
    // The daily run doubles as the once-a-day update poll: whatever GitHub
    // marks latest while the app is closed is already recorded when the
    // window next opens. A failed poll never fails the audit itself.
    if let Err(err) = crate::update_check::refresh_for_scheduled_audit() {
        eprintln!("The {APP_NAME} update check failed: {err}");
    }
    // The tracked price feed follows the same once-a-day rule, so a Mac that
    // opens offline still prices at numbers no older than yesterday's audit.
    if let Err(err) = crate::price_feed::refresh_for_scheduled_audit() {
        eprintln!("The {APP_NAME} price refresh failed: {err}");
    }
    let persisted = PersistedRuntime::load();
    let scan_in_progress = persisted
        .scan_sessions
        .iter()
        .any(|session| session.in_flight_job_id.is_some() || !session.remaining_jobs.is_empty());
    if scan_in_progress {
        return 0;
    }
    let slot = due_slot_date(now, config.scheduled_audit_minutes);
    let mut items = inventory_db::load();
    if items.iter().all(|item| item.scan_spec.is_empty())
        && config.inventory_settings.enabled_count() > 0
    {
        items = discover_environment(&config.watched_folders, &config.inventory_settings);
        inventory_db::replace_all(&items);
    }
    // The audit scans what is installed and tracked on this Mac: each item's
    // on-disk copy when one exists, its registry spec otherwise.
    let targets = dedupe_scan_targets(
        items
            .iter()
            .filter(|item| config.inventory_settings.is_enabled(item.kind))
            .map(crate::scan_runtime::on_device_target)
            .filter(|spec| !spec.is_empty())
            .collect(),
    );
    if targets.is_empty() {
        return 0;
    }
    let state = RuntimeAppState::scheduled_audit_state(config, items);
    match execute_remote_scan_blocking(&state, targets, "scheduled_audit", |_| {}) {
        Ok(_) => {
            let mut latest = AppPersistedConfig::load();
            latest.last_scheduled_audit_day = Some(slot.format("%Y-%m-%d").to_string());
            if let Err(err) = latest.save() {
                eprintln!("The {APP_NAME} daily audit failed to record its run: {err}");
                return 1;
            }
            0
        }
        Err(err) => {
            eprintln!("{APP_NAME} daily audit failed: {err}");
            1
        }
    }
}

/// The PID lock file under the AntiBluff home directory.
fn audit_lock_path() -> PathBuf {
    antibluff_home_dir().join("audit.lock")
}

/// Ownership of the lock file, held for the duration of one audit run.
struct AuditLock {
    path: PathBuf,
}

impl Drop for AuditLock {
    /// Remove the lock file so the next audit process can start.
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Create the PID lock file, or `None` when a live process already holds it; a stale file from a dead PID is removed first.
fn try_acquire_lock(path: &Path) -> Option<AuditLock> {
    if let Ok(existing) = fs::read_to_string(path) {
        let pid = existing.trim().parse::<u32>().unwrap_or(0);
        if process_alive(pid) {
            return None;
        }
        let _ = fs::remove_file(path);
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .ok()?;
    let _ = writeln!(file, "{}", std::process::id());
    Some(AuditLock {
        path: path.to_path_buf(),
    })
}

/// True when a process with that PID is still running.
fn process_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(unix)]
    {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }
    #[cfg(windows)]
    {
        Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .map(|output| String::from_utf8_lossy(&output.stdout).contains(&pid.to_string()))
            .unwrap_or(false)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_start_is_blocked_while_the_lock_is_held() {
        use antibluff_ipc::APP_NAME_SLUG;
        let path = std::env::temp_dir().join(format!(
            "{APP_NAME_SLUG}-audit-lock-{}-{}",
            std::process::id(),
            "slot"
        ));
        let _ = fs::remove_file(&path);
        let first = try_acquire_lock(&path);
        assert!(first.is_some());
        assert!(try_acquire_lock(&path).is_none());
        drop(first);
        let second = try_acquire_lock(&path);
        assert!(second.is_some());
        drop(second);
        let _ = fs::remove_file(&path);
    }
}
