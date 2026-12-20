//! Launch a code editor (or the system default app) at a resolved finding location.

use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, Stdio};

use super::resolve::resolve_finding_file;

/// Outcome of launching an editor: it started, the binary is missing, or the spawn failed.
#[derive(PartialEq, Eq)]
enum Spawn {
    Started,
    Missing,
    Failed,
}

/// Open the installed file in an editor that can jump to `line`.
pub fn open_finding(
    location: &Path,
    relative: &str,
    line: Option<usize>,
) -> Result<String, String> {
    let path = resolve_finding_file(location, relative)
        .ok_or_else(|| format!("Failed to find {relative} in the installed package"))?;
    let line = line.filter(|number| *number > 0);
    let goto = match line {
        Some(number) => format!("{}:{number}", path.display()),
        None => path.display().to_string(),
    };
    if launch_editor(&goto) {
        return Ok(goto);
    }
    open::that(&path).map_err(|err| format!("Failed to open {}: {err}", path.display()))?;
    Ok(match line {
        Some(number) => format!("{} (line {number})", path.display()),
        None => path.display().to_string(),
    })
}

/// Try editors in order — Cursor, VS Code, Zed, Sublime, then the macOS apps —
/// and report whether one took the `path:line` argument.
fn launch_editor(goto: &str) -> bool {
    if spawn_editor("cursor", &["--goto", goto]) == Spawn::Started {
        return true;
    }
    if spawn_editor("code", &["--goto", goto]) == Spawn::Started {
        return true;
    }
    if spawn_editor("zed", &[goto]) == Spawn::Started {
        return true;
    }
    if spawn_editor("subl", &[goto]) == Spawn::Started {
        return true;
    }
    #[cfg(target_os = "macos")]
    {
        for app in ["Cursor", "Visual Studio Code", "Zed"] {
            if open_mac_app(app, goto) {
                return true;
            }
        }
    }
    false
}

/// Launch `program` detached from the app's stdio and reap it on a side thread.
fn spawn_editor(program: &str, args: &[&str]) -> Spawn {
    match Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            Spawn::Started
        }
        Err(err) if err.kind() == ErrorKind::NotFound => Spawn::Missing,
        Err(_) => Spawn::Failed,
    }
}

/// Open the named macOS app via `open -a`, passing the `--goto` location.
#[cfg(target_os = "macos")]
fn open_mac_app(app: &str, goto: &str) -> bool {
    Command::new("open")
        .args(["-a", app, "--args", "--goto", goto])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}
