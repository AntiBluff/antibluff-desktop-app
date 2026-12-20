//! Per-OS install and uninstall of the scheduled audit job.

use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(target_os = "macos")]
use super::templates::launchd_plist;
#[cfg(target_os = "windows")]
use super::templates::windows_task_xml;
#[cfg(target_os = "linux")]
use super::templates::{systemd_service, systemd_timer};
#[cfg(target_os = "macos")]
use antibluff_ipc::launchd_audit_label;
#[cfg(target_os = "linux")]
use antibluff_ipc::systemd_audit_unit;
#[cfg(target_os = "windows")]
use antibluff_ipc::{APP_NAME_SLUG, windows_audit_task};

/// Write the launchd agent plist and re-bootstrap it in the user's GUI domain.
#[cfg(target_os = "macos")]
pub(super) fn install_os_job(exe: &Path, minutes: u16) -> Result<()> {
    let path = launchd_plist_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, launchd_plist(&exe.display().to_string(), minutes))?;
    let domain = format!("gui/{}", current_uid());
    let _ = Command::new("launchctl")
        .args(["bootout", &domain, &path.display().to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let status = Command::new("launchctl")
        .args(["bootstrap", &domain, &path.display().to_string()])
        .output()
        .context("launchctl bootstrap failed")?;
    if !status.status.success() {
        anyhow::bail!(
            "launchctl bootstrap failed: {}",
            String::from_utf8_lossy(&status.stderr).trim()
        );
    }
    Ok(())
}

/// Boot out and delete the launchd agent when its plist exists.
#[cfg(target_os = "macos")]
pub(super) fn uninstall_os_job() -> Result<()> {
    let path = launchd_plist_path();
    let domain = format!("gui/{}", current_uid());
    if path.exists() {
        let _ = Command::new("launchctl")
            .args(["bootout", &domain, &path.display().to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        fs::remove_file(&path)?;
    }
    Ok(())
}

/// The agent plist path under the user's `Library/LaunchAgents`.
#[cfg(target_os = "macos")]
fn launchd_plist_path() -> PathBuf {
    home_dir().join(format!(
        "Library/LaunchAgents/{label}.plist",
        label = launchd_audit_label()
    ))
}

/// The calling user's UID, read straight from libc.
#[cfg(target_os = "macos")]
fn current_uid() -> u32 {
    unsafe extern "C" {
        /// libc: the real user id of the calling process.
        fn getuid() -> u32;
    }
    // SAFETY: `getuid` is a pure libc getter with no preconditions or side effects —
    // it reads kernel state and cannot violate memory safety.
    unsafe { getuid() }
}

/// Write the user service and timer, enable the timer, and turn on linger so it fires without a login session.
#[cfg(target_os = "linux")]
pub(super) fn install_os_job(exe: &Path, minutes: u16) -> Result<()> {
    let dir = home_dir().join(".config/systemd/user");
    fs::create_dir_all(&dir)?;
    let exe_text = exe.display().to_string();
    let quoted = if exe_text.contains(' ') {
        format!("\"{}\"", exe_text.replace('"', "\\\""))
    } else {
        exe_text
    };
    let unit = systemd_audit_unit();
    fs::write(
        dir.join(format!("{unit}.service")),
        systemd_service(&quoted),
    )?;
    fs::write(dir.join(format!("{unit}.timer")), systemd_timer(minutes))?;
    run_systemd(&["--user", "daemon-reload"])?;
    run_systemd(&["--user", "enable", "--now", &format!("{unit}.timer")])?;
    if let Ok(user) = std::env::var("USER") {
        let _ = Command::new("loginctl")
            .args(["enable-linger", &user])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    Ok(())
}

/// Disable the timer and delete both unit files.
#[cfg(target_os = "linux")]
pub(super) fn uninstall_os_job() -> Result<()> {
    let unit = systemd_audit_unit();
    let _ = run_systemd(&["--user", "disable", "--now", &format!("{unit}.timer")]);
    let dir = home_dir().join(".config/systemd/user");
    let _ = fs::remove_file(dir.join(format!("{unit}.service")));
    let _ = fs::remove_file(dir.join(format!("{unit}.timer")));
    let _ = run_systemd(&["--user", "daemon-reload"]);
    Ok(())
}

/// Run a `systemctl` command and fail with its stderr text.
#[cfg(target_os = "linux")]
fn run_systemd(args: &[&str]) -> Result<()> {
    let output = Command::new("systemctl")
        .args(args)
        .output()
        .context("systemctl is not available. The daily audit needs systemd.")?;
    if output.status.success() {
        Ok(())
    } else {
        let detail = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("systemctl {} failed: {}", args.join(" "), detail.trim());
    }
}

/// Write the task XML into the app's home directory and register it with `schtasks`.
#[cfg(target_os = "windows")]
pub(super) fn install_os_job(exe: &Path, minutes: u16) -> Result<()> {
    let xml_path =
        antibluff_ipc::antibluff_home_dir().join(format!("{APP_NAME_SLUG}-audit-task.xml"));
    fs::write(
        &xml_path,
        windows_task_xml(&exe.display().to_string(), minutes),
    )?;
    let task = windows_audit_task();
    let output = Command::new("schtasks")
        .args([
            "/Create",
            "/TN",
            task.as_str(),
            "/XML",
            &xml_path.display().to_string(),
            "/F",
        ])
        .output()
        .context("schtasks failed")?;
    if output.status.success() {
        Ok(())
    } else {
        anyhow::bail!(
            "schtasks /Create failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
}

/// Delete the scheduled task and its XML definition.
#[cfg(target_os = "windows")]
pub(super) fn uninstall_os_job() -> Result<()> {
    let task = windows_audit_task();
    let _ = Command::new("schtasks")
        .args(["/Delete", "/TN", task.as_str(), "/F"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = fs::remove_file(
        antibluff_ipc::antibluff_home_dir().join(format!("{APP_NAME_SLUG}-audit-task.xml")),
    );
    Ok(())
}

/// Fail on any other platform: the daily audit cannot be registered.
#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
pub(super) fn install_os_job(_exe: &Path, _minutes: u16) -> Result<()> {
    anyhow::bail!("This operating system does not support the daily audit")
}

/// Nothing was installed, so there is nothing to remove.
#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
pub(super) fn uninstall_os_job() -> Result<()> {
    Ok(())
}

/// The user's home directory, or the temp directory when it cannot be determined.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn home_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(std::env::temp_dir)
}
