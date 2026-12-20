//! Well-known locations under `~/.antibluff` (config, state, shims, quarantine) and the
//! loopback TCP address the app's IPC server binds.

mod migrate;
#[cfg(test)]
mod tests;

pub use migrate::migrate_legacy_home_dir;

use crate::branding::{APP_NAME_SLUG, home_dir_name};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;

/// Loopback address the desktop app's IPC server binds and `antibluff-shim` connects to.
pub const DEFAULT_IPC_TCP_ADDR: &str = "127.0.0.1:47921";

/// Base directory `~/.antibluff` used for config, shims, quarantine, and IPC.
///
/// The directory is created best-effort: a failure here is surfaced later by whichever
/// write actually needs the directory, so callers always get a usable path either way.
pub fn antibluff_home_dir() -> PathBuf {
    let base = dirs::home_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(home_dir_name());
    // Intentionally ignored: see the doc comment above.
    let _ = fs::create_dir_all(&base);
    base
}

/// Where the app installs the CLI shims that intercept package-manager commands
/// (`~/.antibluff/bin`). Created best-effort, like [`antibluff_home_dir`].
pub fn antibluff_shims_dir() -> PathBuf {
    let dir = antibluff_home_dir().join("bin");
    // Intentionally ignored: the shim installer reports the failure if it persists.
    let _ = fs::create_dir_all(&dir);
    dir
}

/// Where the extension guard parks a browser-extension folder while its scan runs
/// (`~/.antibluff/quarantine`). Created best-effort, like [`antibluff_home_dir`].
pub fn antibluff_quarantine_dir() -> PathBuf {
    let dir = antibluff_home_dir().join("quarantine");
    // Intentionally ignored: the extension guard reports the failure if it persists.
    let _ = fs::create_dir_all(&dir);
    dir
}

/// The folder of user-authored detection skills (`~/.antibluff/skills`), one
/// subfolder per skill, loaded by the engine (`antibluff-skills`) at pipeline
/// build. Created best-effort so a first "Open skills folder" never finds
/// nothing; an absent or empty folder simply means no skills.
pub fn antibluff_skills_dir() -> PathBuf {
    let dir = antibluff_home_dir().join(crate::branding::skills_dir_name());
    let _ = fs::create_dir_all(&dir);
    dir
}

/// The app's on-disk config (`~/.antibluff/config.json`).
#[must_use]
pub fn antibluff_config_path() -> PathBuf {
    antibluff_home_dir().join("config.json")
}

/// Runtime state that must survive a restart (`~/.antibluff/state.json`).
/// Kept separate from `config.json` so a crash mid-write cannot wipe either file.
#[must_use]
pub fn antibluff_state_path() -> PathBuf {
    antibluff_home_dir().join("state.json")
}

/// Stable machine id: SHA-256 of hostname + user + OS + arch, reading no hardware serials.
#[must_use]
pub fn compute_device_fingerprint() -> String {
    let host = std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .unwrap_or_else(|_| format!("{APP_NAME_SLUG}-workstation"));
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "user".to_string());
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;

    // Feed the pieces straight into the hasher; no intermediate `String` needed.
    let mut hasher = Sha256::new();
    hasher.update(APP_NAME_SLUG.as_bytes());
    hasher.update(b"-device:");
    hasher.update(host.as_bytes());
    hasher.update(user.as_bytes());
    hasher.update(os.as_bytes());
    hasher.update(arch.as_bytes());
    hex::encode(hasher.finalize())
}

/// Human-readable machine label, e.g. `Workstation (macos/aarch64)`.
#[must_use]
pub fn compute_device_name() -> String {
    let host = std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .unwrap_or_else(|_| "Workstation".to_string());
    format!(
        "{host} ({}/{})",
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}
