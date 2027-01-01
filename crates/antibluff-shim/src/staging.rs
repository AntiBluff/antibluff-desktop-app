//! Pre-install artifact staging so scans inspect the exact archive the package manager fetched.

use antibluff_ipc::{APP_NAME, APP_NAME_SLUG, env_var};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

/// Download each intercepted target before anything is installed, so the scan reads the
/// exact artifact the install would consume. Every target maps to a scan target: the
/// downloaded artifact's path when the download worked, or the registry spec otherwise
/// (the app then fetches that spec itself — still before any package code runs). Returns
/// the staging directory to remove once the decision is in.
pub(crate) fn stage_for_scan(
    tool: &str,
    specs: &[String],
    extra_args: &[String],
) -> (Vec<String>, Option<PathBuf>) {
    let staging = std::env::temp_dir().join(format!(
        "{APP_NAME_SLUG}-install-check-{}-{}",
        std::process::id(),
        millis_now()
    ));
    stage_for_scan_into(&staging, tool, specs, extra_args)
}

/// [`stage_for_scan`] with an explicit staging directory, so tests can force a location
/// that cannot be created and exercise the spec fallback.
fn stage_for_scan_into(
    staging: &Path,
    tool: &str,
    specs: &[String],
    extra_args: &[String],
) -> (Vec<String>, Option<PathBuf>) {
    if specs.iter().all(|spec| is_local_scan_target(spec)) {
        for spec in specs {
            eprintln!("\x1b[36;1m[{APP_NAME}]\x1b[0m Using local target for inspection: {spec}");
        }
        return (specs.to_vec(), None);
    }

    let tool_lower = tool.to_ascii_lowercase();
    if fs::create_dir_all(staging).is_err() {
        // Without a staging directory the package manager cannot download for us; every
        // target falls back to a spec scan.
        return (specs.to_vec(), None);
    }

    let mut staged = Vec::with_capacity(specs.len());
    for spec in specs {
        if is_local_scan_target(spec) {
            eprintln!("\x1b[36;1m[{APP_NAME}]\x1b[0m Using local target for inspection: {spec}");
            staged.push(spec.clone());
            continue;
        }

        let name = strip_eco_prefix(spec);
        let local = if name.is_empty() {
            None
        } else {
            stage_single_target(&tool_lower, name, staging, extra_args)
        };

        match local {
            Some(path) => {
                eprintln!(
                    "\x1b[36;1m[{APP_NAME}]\x1b[0m Staged {spec} for inspection ({} bytes): {}",
                    fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
                    path.display()
                );
                staged.push(path.display().to_string());
            }
            None => {
                eprintln!(
                    "\x1b[33;1m[{APP_NAME}]\x1b[0m Pre-fetch failed for {spec}. The scan reads the registry instead."
                );
                staged.push(spec.clone());
            }
        }
    }

    (staged, Some(staging.to_path_buf()))
}

/// Whether `spec` is already a resolved local filesystem path (directory or archive) rather
/// than an ecosystem-prefixed registry target (`npm:`, `pypi:`, `pip:`, `brew:`, `homebrew:`).
fn is_local_scan_target(spec: &str) -> bool {
    let has_eco_prefix = spec.starts_with("npm:")
        || spec.starts_with("pypi:")
        || spec.starts_with("pip:")
        || spec.starts_with("brew:")
        || spec.starts_with("homebrew:");
    if has_eco_prefix {
        return false;
    }
    Path::new(spec).is_absolute()
        || matches!(spec, "." | "..")
        || spec.starts_with("./")
        || spec.starts_with("../")
        || spec.starts_with("~/")
        || Path::new(spec).exists()
}

fn stage_single_target(
    tool_lower: &str,
    name: &str,
    staging: &Path,
    extra_args: &[String],
) -> Option<PathBuf> {
    match tool_lower {
        "npm" | "yarn" | "pnpm" => pack_with_npm(name, staging, extra_args),
        "pip" | "pip3" => download_with_pip(tool_lower, name, staging, extra_args),
        "uv" => download_with_pip("pip3", name, staging, extra_args)
            .or_else(|| download_with_pip("pip", name, staging, extra_args)),
        "brew" => fetch_with_brew(name),
        _ => None,
    }
}

/// Construct a child package-manager command with `ANTIBLUFF_BYPASS=1` so staging never
/// recursively re-enters the shim on `PATH`.
fn bypass_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    cmd.env(env_var("BYPASS"), "1");
    cmd
}

/// Build the `npm pack` command used to stage a JS tarball without running lifecycle scripts.
fn build_npm_pack_command(spec: &str, dir: &Path, extra_args: &[String]) -> Command {
    let mut cmd = bypass_command("npm");
    cmd.arg("pack").args(extra_args).arg(spec).current_dir(dir);
    cmd
}

/// Build the `pip download` command used to stage a Python distribution without installing it.
fn build_pip_download_command(pip: &str, spec: &str, dir: &Path, extra_args: &[String]) -> Command {
    let mut cmd = bypass_command(pip);
    cmd.args(["download", spec, "--no-deps", "-d"])
        .arg(dir)
        .args(extra_args)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

/// Build the `brew fetch` command used to stage a Homebrew bottle or source tarball.
fn build_brew_fetch_command(formula: &str) -> Command {
    let mut cmd = bypass_command("brew");
    cmd.args(["fetch", formula])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

/// The registry name+version a spec's ecosystem prefix carries (`npm:lodash@4` -> `lodash@4`).
fn strip_eco_prefix(spec: &str) -> &str {
    spec.strip_prefix("npm:")
        .or_else(|| spec.strip_prefix("pypi:"))
        .or_else(|| spec.strip_prefix("pip:"))
        .or_else(|| spec.strip_prefix("brew:"))
        .or_else(|| spec.strip_prefix("homebrew:"))
        .unwrap_or(spec)
}

/// `npm pack <spec>` downloads the tarball without extracting it or running any lifecycle
/// script. Run inside `dir` so the tarball lands there; npm's own cacache is populated too,
/// so the real install afterwards answers from cache.
fn pack_with_npm(spec: &str, dir: &Path, extra_args: &[String]) -> Option<PathBuf> {
    eprintln!("\x1b[2m[{APP_NAME}] npm pack {spec}…\x1b[0m");
    let output = build_npm_pack_command(spec, dir, extra_args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    // The tarball filename is the last stdout line; warnings go to stderr.
    let tarball = stdout
        .lines()
        .rev()
        .find_map(|line| line.trim().strip_suffix(".tgz"))
        .map(|stem| format!("{stem}.tgz"))?;
    let path = dir.join(tarball);
    path.is_file().then_some(path)
}

/// `pip download <spec> --no-deps -d <dir>` fetches only the named distribution — no
/// dependencies, no install, no execution.
fn download_with_pip(pip: &str, spec: &str, dir: &Path, extra_args: &[String]) -> Option<PathBuf> {
    eprintln!("\x1b[2m[{APP_NAME}] {pip} download {spec}…\x1b[0m");
    let status = build_pip_download_command(pip, spec, dir, extra_args)
        .status()
        .ok()?;
    if !status.success() {
        return None;
    }
    // The newest file in the staging directory is this spec's artifact.
    latest_file_in(dir)
}

/// `brew fetch <formula>` downloads the bottle (or the source tarball) into Homebrew's
/// cache without pouring or linking anything. The cache path is queried with
/// `brew --cache`; those files belong to Homebrew and are never removed by us.
fn fetch_with_brew(formula: &str) -> Option<PathBuf> {
    eprintln!("\x1b[2m[{APP_NAME}] brew fetch {formula}…\x1b[0m");
    let _ = build_brew_fetch_command(formula).status();
    for probe in [&["--cache", "--bottle"][..], &["--cache"][..]] {
        let Ok(output) = bypass_command("brew").args(probe).arg(formula).output() else {
            continue;
        };
        let path = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

/// The most recently modified file directly inside `dir`, or `None` when it has no files.
fn latest_file_in(dir: &Path) -> Option<PathBuf> {
    let mut newest: Option<(SystemTime, PathBuf)> = None;
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        // A file whose mtime cannot be read just does not compete for "newest".
        let Ok(modified) = meta.modified() else {
            continue;
        };
        if newest.as_ref().is_none_or(|(best, _)| modified > *best) {
            newest = Some((modified, entry.path()));
        }
    }
    newest.map(|(_, path)| path)
}

/// A tiny millis timestamp so concurrent installs stage into distinct directories.
fn millis_now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_prefixes_are_stripped_for_the_package_manager() {
        assert_eq!(strip_eco_prefix("npm:lodash@4.17.19"), "lodash@4.17.19");
        assert_eq!(strip_eco_prefix("npm:@scope/pkg@1.0.0"), "@scope/pkg@1.0.0");
        assert_eq!(
            strip_eco_prefix("pypi:requests==2.28.0"),
            "requests==2.28.0"
        );
        assert_eq!(strip_eco_prefix("pip:flask==3.0.0"), "flask==3.0.0");
        assert_eq!(strip_eco_prefix("brew:jq"), "jq");
        assert_eq!(strip_eco_prefix("homebrew:tree"), "tree");
        // An unknown shape passes through untouched.
        assert_eq!(strip_eco_prefix("weird"), "weird");
    }

    #[test]
    fn staging_falls_back_to_specs_without_a_staging_directory() {
        // A staging directory that cannot exist: a file sits where the directory would be.
        let block = std::env::temp_dir().join(format!(
            "{APP_NAME_SLUG}-stage-block-{}-{}",
            std::process::id(),
            millis_now()
        ));
        fs::write(&block, b"").unwrap();
        let specs = vec!["npm:lodash@4.17.19".to_string()];
        let (staged, dir) = stage_for_scan_into(&block, "npm", &specs, &[]);
        assert_eq!(staged, specs, "every target falls back to its spec");
        assert!(dir.is_none());
        let _ = fs::remove_file(&block);
    }

    #[test]
    fn the_newest_file_in_a_directory_is_found() {
        let dir = std::env::temp_dir().join(format!(
            "{APP_NAME_SLUG}-latest-{}-{}",
            std::process::id(),
            millis_now()
        ));
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(
            latest_file_in(&dir),
            None,
            "an empty directory has no newest file"
        );
        fs::write(dir.join("older.txt"), b"a").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(dir.join("newer.whl"), b"ab").unwrap();
        let newest = latest_file_in(&dir).expect("a file exists");
        assert!(newest.ends_with("newer.whl"), "newest is {newest:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn npm_pack_command_forwards_registry_flags_and_sets_bypass_env() {
        let dir = Path::new("/tmp/antibluff-stage-npm");
        let extra = vec![
            "--registry".to_string(),
            "https://npm.internal.example".to_string(),
            "--userconfig".to_string(),
            "/workspace/.npmrc.internal".to_string(),
        ];
        let cmd = build_npm_pack_command("@corp/ui@1.0.0", dir, &extra);

        assert_eq!(cmd.get_program(), "npm");
        let args: Vec<&std::ffi::OsStr> = cmd.get_args().collect();
        assert_eq!(
            args,
            vec![
                "pack",
                "--registry",
                "https://npm.internal.example",
                "--userconfig",
                "/workspace/.npmrc.internal",
                "@corp/ui@1.0.0",
            ]
        );
        assert_eq!(cmd.get_current_dir(), Some(dir));

        let bypass_key = env_var("BYPASS");
        let has_bypass = cmd.get_envs().any(|(k, v)| {
            k == std::ffi::OsStr::new(&bypass_key) && v == Some(std::ffi::OsStr::new("1"))
        });
        assert!(has_bypass, "npm pack must set {bypass_key}=1");
    }

    #[test]
    fn pip_download_command_forwards_index_flags_and_sets_bypass_env() {
        let dir = Path::new("/tmp/antibluff-stage-pip");
        let extra = vec![
            "--index-url".to_string(),
            "https://pypi.internal/simple".to_string(),
            "--extra-index-url".to_string(),
            "https://extra.internal/simple".to_string(),
            "--trusted-host".to_string(),
            "pypi.internal".to_string(),
            "--no-index".to_string(),
        ];
        let cmd = build_pip_download_command("pip3", "private-pkg==1.0.0", dir, &extra);

        assert_eq!(cmd.get_program(), "pip3");
        let args: Vec<&std::ffi::OsStr> = cmd.get_args().collect();
        assert_eq!(
            args,
            vec![
                "download",
                "private-pkg==1.0.0",
                "--no-deps",
                "-d",
                "/tmp/antibluff-stage-pip",
                "--index-url",
                "https://pypi.internal/simple",
                "--extra-index-url",
                "https://extra.internal/simple",
                "--trusted-host",
                "pypi.internal",
                "--no-index",
            ]
        );

        let bypass_key = env_var("BYPASS");
        let has_bypass = cmd.get_envs().any(|(k, v)| {
            k == std::ffi::OsStr::new(&bypass_key) && v == Some(std::ffi::OsStr::new("1"))
        });
        assert!(has_bypass, "pip download must set {bypass_key}=1");
    }

    #[test]
    fn brew_fetch_command_sets_bypass_env() {
        let cmd = build_brew_fetch_command("jq");
        assert_eq!(cmd.get_program(), "brew");
        let args: Vec<&std::ffi::OsStr> = cmd.get_args().collect();
        assert_eq!(args, vec!["fetch", "jq"]);

        let bypass_key = env_var("BYPASS");
        let has_bypass = cmd.get_envs().any(|(k, v)| {
            k == std::ffi::OsStr::new(&bypass_key) && v == Some(std::ffi::OsStr::new("1"))
        });
        assert!(has_bypass, "brew fetch must set {bypass_key}=1");
    }

    #[test]
    fn local_targets_pass_through_without_creating_staging_dir() {
        let staging = std::env::temp_dir().join(format!(
            "{APP_NAME_SLUG}-local-passthrough-{}-{}",
            std::process::id(),
            millis_now()
        ));
        let specs = vec![
            "/workspace/app/local-pkg".to_string(),
            "/workspace/app/dist/pkg-1.0.0.whl".to_string(),
        ];

        let (staged, dir) = stage_for_scan_into(&staging, "npm", &specs, &[]);
        assert_eq!(staged, specs);
        assert!(
            dir.is_none(),
            "all-local targets should not create a temporary staging directory"
        );
        assert!(
            !staging.exists(),
            "staging directory should never be created for all-local targets"
        );
        assert!(is_local_scan_target("/workspace/app/local-pkg"));
        assert!(is_local_scan_target("./pkg"));
        assert!(!is_local_scan_target("npm:lodash@4.17.19"));
        assert!(!is_local_scan_target("pypi:requests==2.31.0"));
    }
}
