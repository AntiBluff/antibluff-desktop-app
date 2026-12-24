//! Pre-install artifact staging so scans inspect the exact archive the package manager fetched.

use antibluff_ipc::{APP_NAME, APP_NAME_SLUG};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Maximum concurrent package-manager prefetch workers when staging multi-target installs.
const MAX_STAGE_CONCURRENCY: usize = 4;

/// Download each intercepted target before anything is installed, so the scan reads the
/// exact artifact the install would consume. Every target maps to a scan target: the
/// downloaded artifact's path when the download worked, or the registry spec otherwise
/// (the app then fetches that spec itself — still before any package code runs). Returns
/// the staging directory to remove once the decision is in.
pub(crate) fn stage_for_scan(tool: &str, specs: &[String]) -> (Vec<String>, Option<PathBuf>) {
    let staging = std::env::temp_dir().join(format!(
        "{APP_NAME_SLUG}-install-check-{}-{}",
        std::process::id(),
        millis_now()
    ));
    stage_for_scan_into(&staging, tool, specs)
}

/// [`stage_for_scan`] with an explicit staging directory, so tests can force a location
/// that cannot be created and exercise the spec fallback.
fn stage_for_scan_into(
    staging: &Path,
    tool: &str,
    specs: &[String],
) -> (Vec<String>, Option<PathBuf>) {
    let tool_lower = tool.to_ascii_lowercase();
    if fs::create_dir_all(staging).is_err() {
        // Without a staging directory the package manager cannot download for us; every
        // target falls back to a spec scan.
        return (specs.to_vec(), None);
    }

    let results = stage_specs_parallel(staging, &tool_lower, specs, stage_single_target);
    let mut staged = Vec::with_capacity(specs.len());
    for (spec, local) in specs.iter().zip(results) {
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

/// Stage `specs` in parallel (bounded by [`MAX_STAGE_CONCURRENCY`]) into isolated per-target
/// subdirectories (`staging/0`, `staging/1`, …) so concurrent `npm pack` / `pip download`
/// invocations never race on files in a shared directory. Preserves original spec order.
fn stage_specs_parallel<F>(
    staging: &Path,
    tool_lower: &str,
    specs: &[String],
    stage_one: F,
) -> Vec<Option<PathBuf>>
where
    F: Fn(&str, &str, &Path) -> Option<PathBuf> + Sync,
{
    if specs.is_empty() {
        return Vec::new();
    }
    if specs.len() == 1 {
        let name = strip_eco_prefix(&specs[0]);
        let item_dir = staging.join("0");
        let res = (!name.is_empty() && fs::create_dir_all(&item_dir).is_ok())
            .then(|| stage_one(tool_lower, name, &item_dir))
            .flatten();
        return vec![res];
    }

    let worker_count = specs.len().min(MAX_STAGE_CONCURRENCY);
    let next_idx = AtomicUsize::new(0);
    let slots: Vec<std::sync::Mutex<Option<PathBuf>>> = (0..specs.len())
        .map(|_| std::sync::Mutex::new(None))
        .collect();

    std::thread::scope(|scope| {
        for _ in 0..worker_count {
            let next_idx = &next_idx;
            let slots = &slots;
            let stage_one = &stage_one;
            scope.spawn(move || {
                loop {
                    let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                    if idx >= specs.len() {
                        break;
                    }
                    let name = strip_eco_prefix(&specs[idx]);
                    if name.is_empty() {
                        continue;
                    }
                    let item_dir = staging.join(idx.to_string());
                    if fs::create_dir_all(&item_dir).is_err() {
                        continue;
                    }
                    let res = stage_one(tool_lower, name, &item_dir);
                    if let Ok(mut guard) = slots[idx].lock() {
                        *guard = res;
                    }
                }
            });
        }
    });

    slots
        .into_iter()
        .map(|slot| slot.into_inner().ok().flatten())
        .collect()
}

fn stage_single_target(tool_lower: &str, name: &str, staging: &Path) -> Option<PathBuf> {
    match tool_lower {
        "npm" | "yarn" | "pnpm" => pack_with_npm(name, staging),
        "pip" | "pip3" => download_with_pip(tool_lower, name, staging),
        "uv" => download_with_pip("pip3", name, staging)
            .or_else(|| download_with_pip("pip", name, staging)),
        "brew" => fetch_with_brew(name),
        _ => None,
    }
}

/// Whether an npm package argument carries an exact pinned version (e.g. `lodash@4.17.21` or
/// `@scope/pkg@1.0.0`), where `npm pack --prefer-offline` can safely reuse npm's local cacache
/// without a registry round-trip.
fn is_exact_npm_pin(spec: &str) -> bool {
    let Some(at) = spec.rfind('@') else {
        return false;
    };
    if at == 0 {
        return false;
    }
    let ver = &spec[at + 1..];
    !ver.is_empty()
        && ver.as_bytes()[0].is_ascii_digit()
        && ver.contains('.')
        && !ver.contains(['^', '~', '*', 'x', 'X', '>', '<', '=', '|', ' ', '\t'])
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
/// so the real install afterwards answers from cache. Exact pinned specs pass
/// `--prefer-offline` so npm skips a redundant registry round-trip when cacache is warm.
fn pack_with_npm(spec: &str, dir: &Path) -> Option<PathBuf> {
    eprintln!("\x1b[2m[{APP_NAME}] npm pack {spec}…\x1b[0m");
    let mut cmd = Command::new("npm");
    cmd.arg("pack");
    if is_exact_npm_pin(spec) {
        cmd.arg("--prefer-offline");
    }
    let output = cmd.arg(spec).current_dir(dir).output().ok()?;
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
fn download_with_pip(pip: &str, spec: &str, dir: &Path) -> Option<PathBuf> {
    eprintln!("\x1b[2m[{APP_NAME}] {pip} download {spec}…\x1b[0m");
    let status = Command::new(pip)
        .args(["download", spec, "--no-deps", "-d"])
        .arg(dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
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
    let _ = Command::new("brew")
        .args(["fetch", formula])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    for probe in [&["--cache", "--bottle"][..], &["--cache"][..]] {
        let Ok(output) = Command::new("brew").args(probe).arg(formula).output() else {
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
        let (staged, dir) = stage_for_scan_into(&block, "npm", &specs);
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
    fn exact_npm_pins_are_distinguished_from_ranges_and_tags() {
        assert!(is_exact_npm_pin("lodash@4.17.21"));
        assert!(is_exact_npm_pin("@scope/pkg@1.0.0"));
        assert!(is_exact_npm_pin("react@19.0.0-rc.1"));

        assert!(!is_exact_npm_pin("lodash"));
        assert!(!is_exact_npm_pin("@scope/pkg"));
        assert!(!is_exact_npm_pin("lodash@latest"));
        assert!(!is_exact_npm_pin("lodash@^4.17.0"));
        assert!(!is_exact_npm_pin("lodash@~4.17.0"));
        assert!(!is_exact_npm_pin("lodash@4"));
        assert!(!is_exact_npm_pin("lodash@4.x"));
    }

    #[test]
    fn parallel_staging_isolates_subdirs_and_preserves_order() {
        let dir = std::env::temp_dir().join(format!(
            "{APP_NAME_SLUG}-parallel-stage-{}-{}",
            std::process::id(),
            millis_now()
        ));
        fs::create_dir_all(&dir).unwrap();

        let specs = vec![
            "npm:alpha@1.0.0".to_string(),
            "npm:beta@2.0.0".to_string(),
            "npm:gamma@3.0.0".to_string(),
            "npm:delta@4.0.0".to_string(),
        ];

        let results = stage_specs_parallel(&dir, "npm", &specs, |_tool, name, item_dir| {
            let file = item_dir.join(format!("{name}.tgz"));
            fs::write(&file, name.as_bytes()).ok()?;
            Some(file)
        });

        assert_eq!(results.len(), 4);
        assert!(results[0].as_ref().unwrap().ends_with("0/alpha@1.0.0.tgz"));
        assert!(results[1].as_ref().unwrap().ends_with("1/beta@2.0.0.tgz"));
        assert!(results[2].as_ref().unwrap().ends_with("2/gamma@3.0.0.tgz"));
        assert!(results[3].as_ref().unwrap().ends_with("3/delta@4.0.0.tgz"));

        let _ = fs::remove_dir_all(&dir);
    }
}
