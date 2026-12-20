//! CLI interception setup: symlinks in `~/.antibluff/bin` that route npm, yarn,
//! pnpm, pip, uv, and brew through `antibluff-shim`, plus the shell RC `PATH`
//! export that puts those shims ahead of the real binaries.

use antibluff_ipc::{
    APP_NAME, APP_NAME_SLUG, antibluff_shims_dir, home_dir_name, rc_marker, shim_binary_name,
};
use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;

/// The package-manager commands that get an intercepting shim.
pub const SHIMMED_TOOLS: &[&str] = &["npm", "yarn", "pnpm", "pip", "pip3", "uv", "brew"];
/// Markers written by earlier releases; still removed so stale `PATH` entries get cleaned up.
const LEGACY_RC_MARKERS: &[&str] = &[
    "# protect-antivirus-cli-shims",
    "# haltzero-antivirus-cli-shims",
    "# haltzero-cli-shims",
    "# slayzero-cli-shims",
];

/// Install `~/.antibluff/bin/{npm,yarn,pnpm,pip,pip3,uv,brew}` shims and configure shell RC `PATH`.
pub fn install_cli_shims() -> Result<String> {
    let shims_dir = antibluff_shims_dir();
    let shim_bin = locate_antibluff_shim_binary()?;

    for tool in SHIMMED_TOOLS {
        #[cfg(unix)]
        {
            let link_path = shims_dir.join(tool);
            if link_path.exists() || link_path.is_symlink() {
                let _ = fs::remove_file(&link_path);
            }
            std::os::unix::fs::symlink(&shim_bin, &link_path).with_context(|| {
                format!(
                    "Failed to create symlink {} -> {}",
                    link_path.display(),
                    shim_bin.display()
                )
            })?;
        }

        #[cfg(windows)]
        {
            let dest_path = shims_dir.join(format!("{}.exe", tool));
            // A failed copy would silently disable interception for this tool, so it is
            // surfaced like every other install failure.
            fs::copy(&shim_bin, &dest_path)
                .with_context(|| format!("Failed to copy the shim to {}", dest_path.display()))?;
        }
    }

    update_shell_rc_files(true)?;

    Ok(format!(
        "Installed pre-install shims for {:?} in {}",
        SHIMMED_TOOLS,
        shims_dir.display()
    ))
}

/// Remove `~/.antibluff/bin` shims and clean up shell RC `PATH` entries.
pub fn uninstall_cli_shims() -> Result<String> {
    let shims_dir = antibluff_shims_dir();
    for tool in SHIMMED_TOOLS {
        let p = shims_dir.join(tool);
        if p.exists() || p.is_symlink() {
            let _ = fs::remove_file(&p);
        }
        let p_exe = shims_dir.join(format!("{}.exe", tool));
        if p_exe.exists() {
            let _ = fs::remove_file(&p_exe);
        }
    }
    update_shell_rc_files(false)?;
    Ok(format!(
        "Removed CLI interception shims from ~/{}/bin",
        home_dir_name()
    ))
}

/// Find the `antibluff-shim` binary next to the app executable, falling back to
/// `~/.antibluff/bin`; the GUI binary is never used as a shim.
fn locate_antibluff_shim_binary() -> Result<PathBuf> {
    if let Ok(current_exe) = std::env::current_exe()
        && let Some(dir) = current_exe.parent()
    {
        let sibling = if cfg!(windows) {
            dir.join(format!("{}.exe", shim_binary_name()))
        } else {
            dir.join(shim_binary_name())
        };
        if sibling.exists() {
            return Ok(sibling);
        }
    }
    // Fallback to ~/.<home>/bin/<slug>-shim if present
    let fallback = antibluff_shims_dir().join(shim_binary_name());
    if fallback.exists() {
        return Ok(fallback);
    }
    // Never fall back to the GUI binary: shims pointing at it would launch the
    // desktop app whenever `npm`/`pip`/... is run instead of intercepting them.
    anyhow::bail!(
        "{APP_NAME} shim binary not found next to the app or in {} (build it with `cargo build -p {APP_NAME_SLUG}-shim`)",
        antibluff_shims_dir().display()
    )
}

/// Add or remove the shims-dir PATH export in `~/.zshrc` and `~/.bashrc`,
/// first dropping every line tagged with a current or legacy marker.
fn update_shell_rc_files(enable: bool) -> Result<()> {
    let Some(home) = dirs::home_dir() else {
        return Ok(());
    };
    let shims_dir = antibluff_shims_dir();
    let marker = rc_marker();
    let export_line = format!("export PATH=\"{}:$PATH\" {}", shims_dir.display(), marker);

    for rc_name in [".zshrc", ".bashrc"] {
        let rc_path = home.join(rc_name);
        if !rc_path.exists() && !enable {
            continue;
        }
        let existing = fs::read_to_string(&rc_path).unwrap_or_default();
        let filtered: Vec<&str> = existing
            .lines()
            .filter(|l| !l.contains(&marker) && !LEGACY_RC_MARKERS.iter().any(|m| l.contains(m)))
            .collect();
        let mut updated = filtered.join("\n");
        if !updated.ends_with('\n') && !updated.is_empty() {
            updated.push('\n');
        }
        if enable {
            updated.push_str(&export_line);
            updated.push('\n');
        }
        let _ = fs::write(&rc_path, updated);
    }

    Ok(())
}
