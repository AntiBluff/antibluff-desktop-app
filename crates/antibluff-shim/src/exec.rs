//! Resolution and execution of the real underlying package manager binary on `PATH`.

use antibluff_ipc::antibluff_shims_dir;
use anyhow::{Context, Result};
use std::env;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Find the real underlying package manager binary on `PATH` (excluding `~/.antibluff/bin`)
/// and execute it with inherited stdio.
pub(crate) fn exec_real_tool(tool: &str, args: &[String]) -> Result<i32> {
    let bin_path = find_real_tool(tool)
        .with_context(|| format!("Failed to find the real `{tool}` executable on PATH"))?;

    let status = Command::new(&bin_path)
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .with_context(|| format!("Failed to execute {}", bin_path.display()))?;

    Ok(status.code().unwrap_or(1))
}

/// Locate `tool` on `PATH`, skipping the AntiBluff shims directory.
fn find_real_tool(tool: &str) -> Option<PathBuf> {
    let shims_dir = antibluff_shims_dir();
    let path_var = env::var_os("PATH").unwrap_or_default();

    env::split_paths(&path_var)
        .filter(|dir| *dir != shims_dir)
        .map(|dir| {
            if cfg!(windows) {
                dir.join(format!("{tool}.exe"))
            } else {
                dir.join(tool)
            }
        })
        .find(|candidate| candidate.is_file())
}
