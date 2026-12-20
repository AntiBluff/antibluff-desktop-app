//! Daily audit registered with the OS service manager.
//!
//! macOS uses a launchd agent, Linux a systemd user timer, and Windows a Task
//! Scheduler task. Each one starts `antibluff-app --scheduled-audit`. The process
//! exits immediately when that day's slot is already done or has not arrived yet,
//! so a start at login or after wake is safe.
//!
//! * [`time`] — audit-time parsing, formatting, and slot due-dates.
//! * [`templates`] — launchd / systemd / Task Scheduler job templates.
//! * [`install`] — per-OS install and uninstall of the scheduled job.
//! * [`runner`] — the headless `--scheduled-audit` run and its lock.

mod install;
mod runner;
mod templates;
mod time;

pub use runner::run_scheduled_audit;
pub use time::{
    audit_slot_due, format_audit_time, parse_audit_time, step_audit_time, time_part_at,
    time_part_range,
};

use antibluff_ipc::{APP_NAME, AppPersistedConfig};
use anyhow::{Context, Result};
use std::process::{Command, Stdio};

use crate::state::SharedAppState;

/// Register or remove the OS job to match the preference; the message becomes the status banner.
pub fn sync_os_schedule(config: &AppPersistedConfig) -> Result<String> {
    if config.scheduled_audit_enabled {
        let exe = std::env::current_exe()
            .context(format!("{APP_NAME} failed to find its own executable"))?;
        install::install_os_job(&exe, config.scheduled_audit_minutes)?;
        Ok(format!(
            "Daily audit registered for {}.",
            format_audit_time(config.scheduled_audit_minutes)
        ))
    } else {
        install::uninstall_os_job()?;
        Ok("Daily audit removed.".to_string())
    }
}

/// Rewrite the OS job when the preference is on, so a deleted agent comes back.
pub fn reconcile_installed_schedule(state: SharedAppState) {
    std::thread::spawn(move || {
        let config = match state.lock() {
            Ok(guard) => guard.config.clone(),
            Err(_) => return,
        };
        if !config.scheduled_audit_enabled {
            return;
        }
        if let Err(err) = sync_os_schedule(&config)
            && let Ok(mut guard) = state.lock()
        {
            guard.audit_schedule_error = err.to_string();
            guard.status_banner = format!("Failed to register the daily audit: {err}");
        }
    });
}

/// Start a detached `--scheduled-audit` process, used when the audit turns on after today's slot is already due.
pub fn spawn_scheduled_audit() -> Result<()> {
    let exe =
        std::env::current_exe().context(format!("{APP_NAME} failed to find its own executable"))?;
    Command::new(exe)
        .arg("--scheduled-audit")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("Failed to start the daily audit")?;
    Ok(())
}
