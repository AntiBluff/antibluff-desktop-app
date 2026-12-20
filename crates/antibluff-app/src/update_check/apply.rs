//! Applying an extracted update: swap the staged binaries in beside the
//! running ones, clean up aside copies on next start, and restart.
//!
//! The swap renames the running binary aside to `<name>.old` and moves the
//! staged file into its place — on a Unix system a rename works while the old
//! binary is still executing, so the OS audit job, the CLI shims, and any
//! other path-based reference keep resolving to the new file. The aside copy
//! is removed at the next start ([`cleanup_replaced_binary`]).

use antibluff_ipc::APP_NAME;
#[cfg(not(unix))]
use anyhow::bail;
use anyhow::{Context, Result};
#[cfg(unix)]
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::state::SharedAppState;

use super::download::{self, APP_BINARY};
use super::extract::{self, ExtractedUpdate};
use super::{github, version};

/// The download-to-restart pipeline behind the "Update & restart" action.
pub(super) fn self_update(repo: &str, state: &SharedAppState) -> Result<()> {
    let release = github::fetch_latest_release(repo)?
        .context("GitHub has no published release this machine can install")?;
    anyhow::ensure!(
        version::is_newer_version(&release.version, version::running_version()),
        "the latest release ({}) is already running",
        release.version
    );
    let checksum = download::fetch_expected_checksum(&release)?;
    let zip_path = download::download_asset(&release.asset, &mut |pct| {
        if let Ok(mut guard) = state.lock() {
            guard.status_banner = format!("Downloading {APP_NAME} {}… {pct}%", release.version);
        }
    })?;
    if let Some(expected) = checksum {
        if let Ok(mut guard) = state.lock() {
            guard.status_banner = format!("Verifying {APP_NAME} {}…", release.version);
        }
        download::verify_sha256(&zip_path, &expected)?;
    }
    let extracted = extract::extract_binaries(&zip_path)?;
    install_update(&extracted)?;
    if let Ok(mut guard) = state.lock() {
        guard.status_banner = format!("{APP_NAME} {} installed — restarting…", release.version);
    }
    restart_app()
}

/// Swap the staged binaries into place beside the running ones.
///
/// The app binary is always replaced; the shim binary only when the zip
/// carried one and the install has a sibling to replace, so its `~/.antibluff/bin`
/// symlinks keep pointing at a live file.
pub(super) fn install_update(extracted: &ExtractedUpdate) -> Result<()> {
    #[cfg(unix)]
    {
        let exe = std::env::current_exe()
            .with_context(|| format!("{APP_NAME} failed to find its own executable"))?;
        replace_file(&extracted.app, &exe)?;
        if let Some(shim_src) = &extracted.shim
            && let Some(dir) = exe.parent()
        {
            let shim_dest = dir.join(antibluff_ipc::shim_binary_name());
            if shim_dest.exists() {
                replace_file(shim_src, &shim_dest)?;
            }
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        // GPUI targets macOS and Linux; when the app ever ships elsewhere, the
        // release page stays the honest path until a platform-safe swap exists.
        let _ = extracted;
        bail!("Self-update is only supported on macOS and Linux; open the release page instead");
    }
}

/// The aside copy a swap leaves beside a file: `<name>.old`.
fn aside_path(dest: &Path) -> PathBuf {
    let name = dest
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    dest.with_file_name(format!("{name}.old"))
}

/// Rename `dest` aside, then move `src` into its place. A failure on the
/// second rename puts the original back, so a half-applied update never leaves
/// the install without a working file.
#[cfg(unix)]
fn replace_file(src: &Path, dest: &Path) -> Result<()> {
    let aside = aside_path(dest);
    if dest.exists() {
        fs::rename(dest, &aside)
            .with_context(|| format!("Failed to move {} aside", dest.display()))?;
    }
    match fs::rename(src, dest) {
        Ok(()) => Ok(()),
        Err(err) => {
            // Put the running file back before surfacing the failure.
            if aside.exists() {
                let _ = fs::rename(&aside, dest);
            }
            anyhow::bail!("Failed to move the update into place: {err}");
        }
    }
}

/// Start the updated binary detached and leave. The new process takes the
/// window, the tray, and the shims over from this one; the OS audit job and
/// every symlink keep resolving to the same path, now the new file.
pub fn restart_app() -> ! {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from(APP_BINARY));
    let _ = Command::new(exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    std::process::exit(0);
}

/// Remove the aside copies the last self-update left beside the binaries, now
/// that the replacements are the running ones. Best-effort by design.
pub fn cleanup_replaced_binary() {
    #[cfg(unix)]
    {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let Some(dir) = exe.parent() else {
            return;
        };
        for name in [APP_BINARY, antibluff_ipc::shim_binary_name().as_str()] {
            let aside = dir.join(format!("{name}.old"));
            if aside.exists() && aside.as_path() != exe {
                let _ = fs::remove_file(&aside);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn the_swap_replaces_the_file_and_keeps_the_old_one_aside() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join(APP_BINARY);
        let staged = dir.path().join("staged-app");
        fs::write(&dest, b"old").unwrap();
        fs::write(&staged, b"new").unwrap();

        replace_file(&staged, &dest).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"new");
        assert_eq!(
            fs::read(aside_path(&dest)).unwrap(),
            b"old",
            "the replaced file survives beside the new one"
        );
        assert!(!staged.exists());
    }

    #[test]
    #[cfg(unix)]
    fn a_failed_swap_puts_the_running_file_back() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join(APP_BINARY);
        fs::write(&dest, b"old").unwrap();
        // A missing source makes the second rename fail.
        assert!(replace_file(&dir.path().join("missing"), &dest).is_err());
        assert_eq!(fs::read(&dest).unwrap(), b"old");
        assert!(
            !aside_path(&dest).exists(),
            "the rollback removed the aside copy"
        );
    }

    #[test]
    fn the_aside_copy_is_the_old_file_name() {
        let aside = aside_path(Path::new("/opt/antibluff-app"));
        assert_eq!(aside, Path::new("/opt/antibluff-app.old"));
    }
}
