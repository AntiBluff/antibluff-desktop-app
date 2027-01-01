//! CLI argument parsing and manifest readers for extracting install target specs.

use serde_json::Value;
use std::fs;
use std::path::{Component, Path, PathBuf};

const MAX_PACKAGE_JSON_ENTRIES: usize = 25;
const MAX_REQUIREMENTS_LINES: usize = 35;

/// Parsed install targets and registry/index flags to forward into pre-install staging.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct InstallPlan {
    pub(crate) targets: Vec<String>,
    pub(crate) staging_args: Vec<String>,
}

/// Parse package manager CLI arguments to detect installation subcommands, normalize target
/// specs, and collect staging-relevant registry/index flags.
pub(crate) fn extract_install_plan(tool: &str, args: &[String], cwd: &Path) -> InstallPlan {
    let tool_lower = tool.to_ascii_lowercase();
    let positional = extract_positional_args(&tool_lower, args);
    let project_dir = extract_project_dir(&tool_lower, args, cwd);

    let (targets, mut staging_args) = match tool_lower.as_str() {
        "npm" | "pnpm" => (
            extract_npm_targets(&positional, &project_dir, cwd),
            Vec::new(),
        ),
        "yarn" => (
            extract_yarn_targets(&positional, &project_dir, cwd),
            Vec::new(),
        ),
        "pip" | "pip3" => extract_pip_plan(args, &positional, cwd),
        "uv" => extract_uv_plan(args, &positional, cwd),
        "brew" => (extract_brew_targets(&positional), Vec::new()),
        _ => (Vec::new(), Vec::new()),
    };

    if targets.is_empty() {
        return InstallPlan::default();
    }

    staging_args.extend(extract_staging_args(&tool_lower, args, cwd));
    if matches!(tool_lower.as_str(), "npm" | "pnpm" | "yarn") {
        inherit_project_npmrc(&mut staging_args, &project_dir);
    }

    InstallPlan {
        targets,
        staging_args,
    }
}

/// Parse package manager CLI arguments to detect installation subcommands and normalize target specs.
#[cfg(test)]
pub(crate) fn extract_install_targets(tool: &str, args: &[String], cwd: &Path) -> Vec<String> {
    extract_install_plan(tool, args, cwd).targets
}

/// Collect positional arguments while skipping flags and the values consumed by
/// option flags that take a separate argument (e.g. `--registry <url>`, `-i <url>`).
fn extract_positional_args<'a>(tool_lower: &str, args: &'a [String]) -> Vec<&'a str> {
    let mut positional = Vec::new();
    let mut i = 0;
    let mut after_double_dash = false;

    while i < args.len() {
        let arg = args[i].as_str();
        if after_double_dash {
            positional.push(arg);
            i += 1;
            continue;
        }
        if arg == "--" {
            after_double_dash = true;
            i += 1;
            continue;
        }
        if arg.starts_with('-') && arg.len() > 1 {
            // `--flag=value` carries its own value and never consumes the next token.
            if !arg.contains('=') && flag_takes_value(tool_lower, arg) {
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        positional.push(arg);
        i += 1;
    }

    positional
}

/// Whether `flag` expects the following CLI token as its argument for `tool_lower`.
fn flag_takes_value(tool_lower: &str, flag: &str) -> bool {
    match tool_lower {
        "npm" | "pnpm" => {
            is_scoped_npm_registry_flag(flag)
                || matches!(
                    flag,
                    "--registry"
                        | "--prefix"
                        | "-C"
                        | "--dir"
                        | "--filter"
                        | "-F"
                        | "--workspace"
                        | "-w"
                        | "--tag"
                        | "--cache"
                        | "--store-dir"
                        | "--virtual-store-dir"
                        | "--userconfig"
                        | "--globalconfig"
                        | "--omit"
                        | "--include"
                        | "--os"
                        | "--cpu"
                        | "--libc"
                        | "--loglevel"
                        | "--script-shell"
                        | "--cafile"
                        | "--proxy"
                        | "--https-proxy"
                        | "--noproxy"
                        | "--location"
                        | "--install-strategy"
                        | "--otp"
                        | "--scope"
                        | "--config"
                        | "--reporter"
                        | "--network-concurrency"
                )
        }
        "yarn" => matches!(
            flag,
            "--cwd"
                | "--registry"
                | "--cache-folder"
                | "--modules-folder"
                | "--global-folder"
                | "--preferred-cache-folder"
                | "--mutex"
                | "--network-timeout"
                | "--network-concurrency"
                | "--proxy"
                | "--https-proxy"
                | "--cafile"
                | "--use-yarnrc"
                | "--mode"
                | "--otp"
        ),
        "pip" | "pip3" => matches!(
            flag,
            "-e" | "--editable"
                | "-i"
                | "--index-url"
                | "--extra-index-url"
                | "-f"
                | "--find-links"
                | "-t"
                | "--target"
                | "--prefix"
                | "--root"
                | "-r"
                | "--requirement"
                | "-c"
                | "--constraint"
                | "--platform"
                | "--python-version"
                | "--implementation"
                | "--abi"
                | "--cache-dir"
                | "--proxy"
                | "--retries"
                | "--timeout"
                | "--trusted-host"
                | "--cert"
                | "--client-cert"
                | "--log"
                | "--config-settings"
                | "-C"
                | "--no-binary"
                | "--only-binary"
                | "--python"
                | "--src"
                | "--report"
                | "--exists-action"
                | "--progress-bar"
                | "--root-user-action"
                | "--keyring-provider"
                | "--group"
                | "--uploaded-prior-to"
        ),
        "uv" => matches!(
            flag,
            "-e" | "--editable"
                | "-i"
                | "--index-url"
                | "--default-index"
                | "--extra-index-url"
                | "--index"
                | "-f"
                | "--find-links"
                | "-t"
                | "--target"
                | "--prefix"
                | "-p"
                | "--python"
                | "--python-version"
                | "--python-platform"
                | "-r"
                | "--requirement"
                | "-c"
                | "--constraint"
                | "--directory"
                | "--project"
                | "--cache-dir"
                | "--config-file"
                | "--group"
                | "--optional"
                | "--extra"
                | "--bounds"
                | "--rev"
                | "--tag"
                | "--branch"
                | "--link-mode"
                | "--resolution"
                | "--prerelease"
                | "--index-strategy"
                | "--keyring-provider"
                | "--allow-insecure-host"
                | "--exclude-newer"
                | "-C"
                | "--config-setting"
                | "--no-binary"
                | "--only-binary"
                | "--no-build-isolation-package"
        ),
        "brew" => matches!(
            flag,
            "--cc" | "--appdir" | "--caskroom" | "--fontdir" | "--language"
        ),
        _ => false,
    }
}

fn extract_npm_targets(positional: &[&str], project_dir: &Path, cwd: &Path) -> Vec<String> {
    let Some(&sub) = positional.first() else {
        return Vec::new();
    };
    if !matches!(sub, "install" | "i" | "add" | "ci") {
        return Vec::new();
    }
    let pkg_args = normalize_targets("npm", &positional[1..], project_dir, cwd);
    if !pkg_args.is_empty() {
        return pkg_args;
    }
    read_package_json_targets(&project_dir.join("package.json"))
}

fn extract_yarn_targets(positional: &[&str], project_dir: &Path, cwd: &Path) -> Vec<String> {
    let Some(&sub) = positional.first() else {
        return read_package_json_targets(&project_dir.join("package.json"));
    };
    match sub {
        "add" => normalize_targets("npm", &positional[1..], project_dir, cwd),
        "install" => read_package_json_targets(&project_dir.join("package.json")),
        _ => Vec::new(),
    }
}

fn extract_pip_plan(
    args: &[String],
    positional: &[&str],
    cwd: &Path,
) -> (Vec<String>, Vec<String>) {
    let Some(&sub) = positional.first() else {
        return (Vec::new(), Vec::new());
    };
    if sub != "install" {
        return (Vec::new(), Vec::new());
    }
    let (mut targets, req_flags) = collect_requirement_file_plan(args, cwd);
    targets.extend(collect_editable_targets("pip", args, cwd));
    targets.extend(normalize_targets("pypi", &positional[1..], cwd, cwd));
    (targets, req_flags)
}

fn extract_uv_plan(args: &[String], positional: &[&str], cwd: &Path) -> (Vec<String>, Vec<String>) {
    match positional {
        ["pip", "install", rest @ ..] => {
            let (mut targets, req_flags) = collect_requirement_file_plan(args, cwd);
            targets.extend(collect_editable_targets("uv", args, cwd));
            targets.extend(normalize_targets("pypi", rest, cwd, cwd));
            (targets, req_flags)
        }
        ["add", rest @ ..] => {
            let mut targets = collect_editable_targets("uv", args, cwd);
            targets.extend(normalize_targets("pypi", rest, cwd, cwd));
            (targets, Vec::new())
        }
        _ => (Vec::new(), Vec::new()),
    }
}

/// Extract targets and pip index options from every `-r <file>`, `--requirement <file>`, or
/// `--requirement=<file>` argument on the command line.
fn collect_requirement_file_plan(args: &[String], cwd: &Path) -> (Vec<String>, Vec<String>) {
    let mut targets = Vec::new();
    let mut flags = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            break;
        }
        if matches!(arg, "-r" | "--requirement") {
            if let Some(path) = args.get(i + 1) {
                let (file_targets, file_flags) = read_requirements_txt_plan(&cwd.join(path));
                targets.extend(file_targets);
                flags.extend(file_flags);
            }
            i += 2;
            continue;
        }
        if let Some(path) = arg.strip_prefix("--requirement=") {
            let (file_targets, file_flags) = read_requirements_txt_plan(&cwd.join(path));
            targets.extend(file_targets);
            flags.extend(file_flags);
        }
        i += 1;
    }
    (targets, flags)
}

fn extract_brew_targets(positional: &[&str]) -> Vec<String> {
    let Some(&sub) = positional.first() else {
        return Vec::new();
    };
    if !matches!(sub, "install" | "reinstall") {
        return Vec::new();
    }
    prefixed_targets("brew", &positional[1..])
}

fn prefixed_targets(prefix: &str, items: &[&str]) -> Vec<String> {
    items
        .iter()
        .map(|item| format!("{prefix}:{item}"))
        .collect()
}

/// Normalize explicit install targets, resolving local filesystem paths and archives directly
/// instead of adding an ecosystem registry prefix.
fn normalize_targets(prefix: &str, items: &[&str], project_dir: &Path, cwd: &Path) -> Vec<String> {
    items
        .iter()
        .map(|item| normalize_single_target(prefix, item, project_dir, cwd))
        .collect()
}

fn normalize_single_target(prefix: &str, item: &str, project_dir: &Path, cwd: &Path) -> String {
    if let Some(local) = resolve_local_target(prefix, item, project_dir, cwd) {
        local
    } else {
        format!("{prefix}:{item}")
    }
}

/// Extract `-e <path>`, `--editable <path>`, `--editable=<path>`, and `-e<path>` targets for
/// `pip`/`pip3`/`uv`.
fn collect_editable_targets(tool_lower: &str, args: &[String], cwd: &Path) -> Vec<String> {
    let mut targets = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            break;
        }
        if matches!(arg, "-e" | "--editable") {
            if let Some(val) = args.get(i + 1)
                && !val.is_empty()
            {
                targets.push(resolve_editable_target(val, cwd));
            }
            i += 2;
            continue;
        }
        if let Some(val) = arg.strip_prefix("--editable=") {
            if !val.is_empty() {
                targets.push(resolve_editable_target(val, cwd));
            }
            i += 1;
            continue;
        }
        if let Some(val) = arg.strip_prefix("-e")
            && !val.is_empty()
            && !val.starts_with('-')
        {
            targets.push(resolve_editable_target(val, cwd));
            i += 1;
            continue;
        }
        if arg.starts_with('-')
            && arg.len() > 1
            && !arg.contains('=')
            && flag_takes_value(tool_lower, arg)
        {
            i += 2;
            continue;
        }
        i += 1;
    }
    targets
}

fn resolve_editable_target(raw: &str, base_dir: &Path) -> String {
    let trimmed = strip_python_extras(raw.trim());
    if is_remote_url_or_vcs(trimmed) {
        format!("pypi:{}", raw.trim())
    } else if let Some(file_path) = strip_file_url_prefix(trimmed) {
        resolve_normalized_path(base_dir, file_path)
    } else {
        resolve_normalized_path(base_dir, trimmed)
    }
}

/// Detect whether `item` refers to a local filesystem directory or archive rather than a
/// registry package spec, returning its resolved path when it does.
fn resolve_local_target(
    prefix: &str,
    item: &str,
    project_dir: &Path,
    cwd: &Path,
) -> Option<String> {
    let trimmed = item.trim();
    if trimmed.is_empty() {
        return None;
    }

    let candidate = if prefix == "pypi" {
        strip_python_extras(trimmed)
    } else {
        trimmed
    };

    if let Some(file_path) = strip_file_url_prefix(candidate) {
        return Some(resolve_local_against_dirs(file_path, project_dir, cwd));
    }

    if is_remote_url_or_vcs(candidate) {
        return None;
    }

    let explicit_local = matches!(candidate, "." | "..")
        || candidate.starts_with("./")
        || candidate.starts_with("../")
        || candidate.starts_with(".\\")
        || candidate.starts_with("..\\")
        || candidate.starts_with('/')
        || candidate.starts_with("~/")
        || is_local_archive_name(prefix, candidate);

    if explicit_local {
        return Some(resolve_local_against_dirs(candidate, project_dir, cwd));
    }

    // Bare relative directory/file names (e.g. `local_pkg` or `dist/pkg`) only count as local
    // targets when they actually exist on disk and are not npm `@scope/name` specs.
    if !candidate.starts_with('@') {
        let from_cwd = cwd.join(candidate);
        if from_cwd.exists() {
            return Some(normalize_path(&from_cwd).display().to_string());
        }
        if project_dir != cwd {
            let from_project = project_dir.join(candidate);
            if from_project.exists() {
                return Some(normalize_path(&from_project).display().to_string());
            }
        }
    }

    None
}

fn resolve_local_against_dirs(raw_path: &str, project_dir: &Path, cwd: &Path) -> String {
    if Path::new(raw_path).is_absolute() || raw_path.starts_with("~/") {
        return resolve_normalized_path(cwd, raw_path);
    }
    let from_cwd = cwd.join(raw_path);
    if project_dir != cwd && !from_cwd.exists() {
        let from_project = project_dir.join(raw_path);
        if from_project.exists() {
            return normalize_path(&from_project).display().to_string();
        }
    }
    normalize_path(&from_cwd).display().to_string()
}

fn is_local_archive_name(prefix: &str, candidate: &str) -> bool {
    let lower = candidate.to_ascii_lowercase();
    match prefix {
        "npm" => lower.ends_with(".tgz") || lower.ends_with(".tar.gz") || lower.ends_with(".tar"),
        "pypi" => {
            lower.ends_with(".whl")
                || lower.ends_with(".tar.gz")
                || lower.ends_with(".tgz")
                || lower.ends_with(".zip")
        }
        _ => false,
    }
}

fn is_remote_url_or_vcs(value: &str) -> bool {
    value.contains("://")
        || value.starts_with("git+")
        || value.starts_with("hg+")
        || value.starts_with("svn+")
        || value.starts_with("bzr+")
}

fn strip_file_url_prefix(value: &str) -> Option<&str> {
    if let Some(rest) = value.strip_prefix("file://") {
        Some(rest)
    } else {
        value.strip_prefix("file:")
    }
}

/// Strip PEP 508 extras suffix (`./pkg[dev,test]` -> `./pkg`) from a Python target string.
fn strip_python_extras(value: &str) -> &str {
    if let Some(open) = value.find('[')
        && value.ends_with(']')
    {
        &value[..open]
    } else {
        value
    }
}

/// Resolve a project directory override (`--prefix`, `-C`, `--dir` for npm/pnpm; `--cwd` for yarn).
fn extract_project_dir(tool_lower: &str, args: &[String], cwd: &Path) -> PathBuf {
    let mut project_dir = cwd.to_path_buf();
    let mut i = 0;

    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            break;
        }
        if !arg.starts_with('-') || arg.len() <= 1 {
            i += 1;
            continue;
        }

        let (flag, inline_val) = match arg.split_once('=') {
            Some((f, v)) => (f, Some(v)),
            None => (arg, None),
        };

        let is_dir_flag = match tool_lower {
            "npm" | "pnpm" => matches!(flag, "--prefix" | "-C" | "--dir"),
            "yarn" => flag == "--cwd",
            _ => false,
        };

        if is_dir_flag {
            let val = inline_val
                .or_else(|| args.get(i + 1).map(String::as_str))
                .filter(|v| !v.is_empty());
            if let Some(dir) = val {
                let path = Path::new(dir);
                project_dir = if path.is_absolute() {
                    normalize_path(path)
                } else {
                    normalize_path(&cwd.join(path))
                };
            }
            i += if inline_val.is_some() { 1 } else { 2 };
            continue;
        }

        if inline_val.is_none() && flag_takes_value(tool_lower, flag) {
            i += 2;
        } else {
            i += 1;
        }
    }

    project_dir
}

/// Inherit `<project_dir>/.npmrc` via `--userconfig` when the caller did not pass an explicit
/// `--userconfig` flag, so `npm pack` running in `/tmp` still sees project registries and tokens.
fn inherit_project_npmrc(staging_args: &mut Vec<String>, project_dir: &Path) {
    if staging_args.iter().any(|arg| arg == "--userconfig") {
        return;
    }
    let npmrc = project_dir.join(".npmrc");
    if npmrc.is_file() {
        staging_args.push("--userconfig".to_string());
        staging_args.push(npmrc.display().to_string());
    }
}

fn resolve_normalized_path(base_dir: &Path, value: &str) -> String {
    if value.starts_with("~/") {
        return value.to_string();
    }
    let path = Path::new(value);
    if path.is_absolute() {
        normalize_path(path).display().to_string()
    } else {
        normalize_path(&base_dir.join(path)).display().to_string()
    }
}

/// Lexically normalize `.` and `..` path components without requiring the path to exist on disk.
fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                } else if !out.is_absolute() {
                    out.push(comp);
                }
            }
            other => out.push(other),
        }
    }
    if out.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        out
    }
}

/// `npm:<name>@<version>` specs from a `package.json`'s `dependencies` and
/// `devDependencies` (up to 25 entries per section, `^`/`~` prefixes stripped).
fn read_package_json_targets(pkg_json_path: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(txt) = fs::read_to_string(pkg_json_path) else {
        return out;
    };
    let Ok(doc) = serde_json::from_str::<Value>(&txt) else {
        return out;
    };
    let pkg_dir = pkg_json_path.parent().unwrap_or_else(|| Path::new("."));
    for section in ["dependencies", "devDependencies"] {
        let Some(obj) = doc.get(section).and_then(Value::as_object) else {
            continue;
        };
        for (name, val) in obj.iter().take(MAX_PACKAGE_JSON_ENTRIES) {
            if let Some(ver) = val.as_str() {
                let clean = ver.trim_start_matches('^').trim_start_matches('~').trim();
                if let Some(file_path) = strip_file_url_prefix(clean) {
                    out.push(resolve_normalized_path(pkg_dir, file_path));
                } else {
                    out.push(format!("npm:{name}@{clean}"));
                }
            }
        }
    }
    out
}

/// `pypi:<req>` specs and staging-relevant index flags from a requirements file (up to 35
/// lines, comment text stripped).
fn read_requirements_txt_plan(req_path: &Path) -> (Vec<String>, Vec<String>) {
    let Ok(txt) = fs::read_to_string(req_path) else {
        return (Vec::new(), Vec::new());
    };
    let base_dir = req_path.parent().unwrap_or_else(|| Path::new("."));
    let mut targets = Vec::new();
    let mut flags = Vec::new();

    for line in txt.lines().take(MAX_REQUIREMENTS_LINES) {
        let trimmed = line.split('#').next().unwrap_or("").trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('-') {
            let tokens: Vec<String> = trimmed
                .split_whitespace()
                .map(ToString::to_string)
                .collect();
            targets.extend(collect_editable_targets("pip", &tokens, base_dir));
            flags.extend(extract_staging_args("pip", &tokens, base_dir));
        } else {
            targets.push(normalize_single_target("pypi", trimmed, base_dir, base_dir));
        }
    }

    (targets, flags)
}

/// Whether `flag` is a scoped npm registry override (`--@scope:registry`).
fn is_scoped_npm_registry_flag(flag: &str) -> bool {
    flag.starts_with("--@") && flag.ends_with(":registry") && flag.len() > "--@:registry".len()
}

/// Extract registry, index, config, and TLS flags that should be forwarded into pre-install
/// staging commands (`npm pack` / `pip download`).
fn extract_staging_args(tool_lower: &str, args: &[String], cwd: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            break;
        }
        if !arg.starts_with('-') || arg.len() <= 1 {
            i += 1;
            continue;
        }

        let (flag, inline_val) = match arg.split_once('=') {
            Some((f, v)) => (f, Some(v)),
            None => (arg, None),
        };

        let next_val = || -> Option<&str> {
            inline_val
                .or_else(|| args.get(i + 1).map(String::as_str))
                .filter(|v| !v.is_empty())
        };

        let consumed = match tool_lower {
            "npm" | "pnpm" => push_npm_staging_flag(&mut out, flag, next_val(), cwd, true),
            "yarn" => push_npm_staging_flag(&mut out, flag, next_val(), cwd, false),
            "pip" | "pip3" => push_pip_staging_flag(&mut out, flag, next_val(), cwd, false),
            "uv" => push_pip_staging_flag(&mut out, flag, next_val(), cwd, true),
            _ => FlagConsumed::Ignored,
        };

        match consumed {
            FlagConsumed::WithValue => {
                i += if inline_val.is_some() { 1 } else { 2 };
            }
            FlagConsumed::Boolean => {
                i += 1;
            }
            FlagConsumed::Ignored => {
                if inline_val.is_none() && flag_takes_value(tool_lower, flag) {
                    i += 2;
                } else {
                    i += 1;
                }
            }
        }
    }

    out
}

#[derive(Copy, Clone)]
enum FlagConsumed {
    WithValue,
    Boolean,
    Ignored,
}

fn push_npm_staging_flag(
    out: &mut Vec<String>,
    flag: &str,
    val: Option<&str>,
    cwd: &Path,
    allow_npmrc_flags: bool,
) -> FlagConsumed {
    match flag {
        "--registry" | "--proxy" | "--https-proxy" => {
            if let Some(v) = val {
                out.push(flag.to_string());
                out.push(v.to_string());
            }
            FlagConsumed::WithValue
        }
        "--cafile" => {
            if let Some(v) = val {
                out.push(flag.to_string());
                out.push(resolve_path_arg(cwd, v));
            }
            FlagConsumed::WithValue
        }
        "--userconfig" | "--globalconfig" if allow_npmrc_flags => {
            if let Some(v) = val {
                out.push(flag.to_string());
                out.push(resolve_path_arg(cwd, v));
            }
            FlagConsumed::WithValue
        }
        _ if allow_npmrc_flags && is_scoped_npm_registry_flag(flag) => {
            if let Some(v) = val {
                out.push(flag.to_string());
                out.push(v.to_string());
            }
            FlagConsumed::WithValue
        }
        _ => FlagConsumed::Ignored,
    }
}

fn push_pip_staging_flag(
    out: &mut Vec<String>,
    flag: &str,
    val: Option<&str>,
    cwd: &Path,
    is_uv: bool,
) -> FlagConsumed {
    match flag {
        "-i" | "--index-url" => {
            if let Some(v) = val {
                out.push("--index-url".to_string());
                out.push(v.to_string());
            }
            FlagConsumed::WithValue
        }
        "--default-index" if is_uv => {
            if let Some(v) = val {
                out.push("--index-url".to_string());
                out.push(v.to_string());
            }
            FlagConsumed::WithValue
        }
        "--extra-index-url" => {
            if let Some(v) = val {
                out.push("--extra-index-url".to_string());
                out.push(v.to_string());
            }
            FlagConsumed::WithValue
        }
        "--index" if is_uv => {
            if let Some(v) = val {
                out.push("--extra-index-url".to_string());
                out.push(strip_uv_named_index(v).to_string());
            }
            FlagConsumed::WithValue
        }
        "-f" | "--find-links" => {
            if let Some(v) = val {
                out.push("--find-links".to_string());
                out.push(resolve_find_links_arg(cwd, v));
            }
            FlagConsumed::WithValue
        }
        "--trusted-host" => {
            if let Some(v) = val {
                out.push("--trusted-host".to_string());
                out.push(v.to_string());
            }
            FlagConsumed::WithValue
        }
        "--allow-insecure-host" if is_uv => {
            if let Some(v) = val {
                out.push("--trusted-host".to_string());
                out.push(v.to_string());
            }
            FlagConsumed::WithValue
        }
        "--cert" | "--client-cert" if !is_uv => {
            if let Some(v) = val {
                out.push(flag.to_string());
                out.push(resolve_path_arg(cwd, v));
            }
            FlagConsumed::WithValue
        }
        "--proxy" if !is_uv => {
            if let Some(v) = val {
                out.push("--proxy".to_string());
                out.push(v.to_string());
            }
            FlagConsumed::WithValue
        }
        "--no-index" => {
            out.push("--no-index".to_string());
            FlagConsumed::Boolean
        }
        "--pre" if !is_uv => {
            out.push("--pre".to_string());
            FlagConsumed::Boolean
        }
        _ => FlagConsumed::Ignored,
    }
}

/// Resolve a relative filesystem path against `cwd` so child staging commands that run in a
/// temporary directory still locate user-supplied config/certificate/wheel paths.
fn resolve_path_arg(cwd: &Path, value: &str) -> String {
    let path = Path::new(value);
    if path.is_absolute() || value.starts_with('~') {
        value.to_string()
    } else {
        cwd.join(path).display().to_string()
    }
}

/// Resolve `--find-links` values only when they refer to a local path rather than a URL.
fn resolve_find_links_arg(cwd: &Path, value: &str) -> String {
    if value.contains("://") {
        value.to_string()
    } else {
        resolve_path_arg(cwd, value)
    }
}

/// Strip an optional `name=` prefix from `uv --index <name>=<url>`.
fn strip_uv_named_index(value: &str) -> &str {
    if let Some((name, url)) = value.split_once('=')
        && !name.contains(':')
        && !name.contains('/')
        && url.contains("://")
    {
        url
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| (*a).to_string()).collect()
    }

    #[test]
    fn test_extract_install_targets_across_package_managers() {
        let cwd = Path::new(".");

        let npm_targets =
            extract_install_targets("npm", &s(&["install", "--save", "lodash@4.17.19"]), cwd);
        assert_eq!(npm_targets, vec!["npm:lodash@4.17.19"]);

        let yarn_targets = extract_install_targets("yarn", &s(&["add", "express@4.18.2"]), cwd);
        assert_eq!(yarn_targets, vec!["npm:express@4.18.2"]);

        let pip_targets = extract_install_targets("pip", &s(&["install", "requests==2.28.0"]), cwd);
        assert_eq!(pip_targets, vec!["pypi:requests==2.28.0"]);

        let brew_targets = extract_install_targets("brew", &s(&["install", "jq"]), cwd);
        assert_eq!(brew_targets, vec!["brew:jq"]);

        // Non-install commands should return empty
        let non_install = extract_install_targets("npm", &s(&["test"]), cwd);
        assert!(non_install.is_empty());
    }

    #[test]
    fn skips_npm_pnpm_and_yarn_flag_values() {
        let cwd = Path::new(".");

        assert_eq!(
            extract_install_targets(
                "npm",
                &s(&[
                    "install",
                    "--registry",
                    "https://registry.npmjs.org",
                    "--save-dev",
                    "lodash@4.17.19",
                ]),
                cwd,
            ),
            vec!["npm:lodash@4.17.19"]
        );

        assert_eq!(
            extract_install_targets(
                "npm",
                &s(&[
                    "--prefix",
                    "/tmp/app",
                    "install",
                    "--registry=https://registry.npmjs.org",
                    "--workspace",
                    "packages/web",
                    "express@4.18.2",
                ]),
                cwd,
            ),
            vec!["npm:express@4.18.2"]
        );

        assert_eq!(
            extract_install_targets(
                "pnpm",
                &s(&[
                    "-C",
                    "/tmp/app",
                    "--filter",
                    "web",
                    "add",
                    "-D",
                    "zod@3.23.8"
                ]),
                cwd,
            ),
            vec!["npm:zod@3.23.8"]
        );

        assert_eq!(
            extract_install_targets(
                "yarn",
                &s(&[
                    "--cwd",
                    "/tmp/app",
                    "add",
                    "--registry",
                    "https://registry.yarnpkg.com",
                    "react@18.3.1",
                ]),
                cwd,
            ),
            vec!["npm:react@18.3.1"]
        );
    }

    #[test]
    fn skips_pip_uv_and_brew_flag_values() {
        let cwd = Path::new(".");

        assert_eq!(
            extract_install_targets(
                "pip",
                &s(&[
                    "install",
                    "-i",
                    "https://pypi.org/simple",
                    "--extra-index-url",
                    "https://internal.example/simple",
                    "-t",
                    "/tmp/site-packages",
                    "--prefix",
                    "/usr/local",
                    "-U",
                    "requests==2.31.0",
                ]),
                cwd,
            ),
            vec!["pypi:requests==2.31.0"]
        );

        assert_eq!(
            extract_install_targets(
                "pip3",
                &s(&[
                    "--cache-dir",
                    "/tmp/pip-cache",
                    "install",
                    "--index-url",
                    "https://pypi.org/simple",
                    "--target",
                    "/tmp/out",
                    "-c",
                    "constraints.txt",
                    "--no-deps",
                    "flask==3.0.0",
                ]),
                cwd,
            ),
            vec!["pypi:flask==3.0.0"]
        );

        assert_eq!(
            extract_install_targets(
                "uv",
                &s(&[
                    "--directory",
                    "/tmp/proj",
                    "pip",
                    "install",
                    "-i",
                    "https://pypi.org/simple",
                    "--target",
                    "/tmp/site",
                    "httpx==0.27.0",
                ]),
                cwd,
            ),
            vec!["pypi:httpx==0.27.0"]
        );

        assert_eq!(
            extract_install_targets(
                "uv",
                &s(&[
                    "add",
                    "--group",
                    "dev",
                    "--index-url",
                    "https://pypi.org/simple",
                    "pytest",
                ]),
                cwd,
            ),
            vec!["pypi:pytest"]
        );

        assert_eq!(
            extract_install_targets("brew", &s(&["install", "--cc", "clang", "jq"]), cwd),
            vec!["brew:jq"]
        );
    }

    #[test]
    fn handles_pip_requirements_with_explicit_packages_and_double_dash() {
        let dir =
            std::env::temp_dir().join(format!("antibluff-targets-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let req_path = dir.join("requirements.txt");
        fs::write(
            &req_path,
            "urllib3==2.2.0 # pinned\n--index-url https://x\n",
        )
        .unwrap();

        assert_eq!(
            extract_install_targets(
                "pip",
                &s(&[
                    "install",
                    "-r",
                    "requirements.txt",
                    "--index-url",
                    "https://pypi.org/simple",
                    "extra-pkg==1.0.0",
                ]),
                &dir,
            ),
            vec!["pypi:urllib3==2.2.0", "pypi:extra-pkg==1.0.0"]
        );

        assert_eq!(
            extract_install_targets(
                "pip",
                &s(&["install", "--requirement=requirements.txt"]),
                &dir,
            ),
            vec!["pypi:urllib3==2.2.0"]
        );

        assert_eq!(
            extract_install_targets(
                "npm",
                &s(&["install", "--registry", "https://reg", "--", "chalk@5.3.0"]),
                &dir,
            ),
            vec!["npm:chalk@5.3.0"]
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extracts_npm_pnpm_and_yarn_registry_and_config_flags() {
        let cwd = Path::new("/workspace/app");

        let npm_plan = extract_install_plan(
            "npm",
            &s(&[
                "install",
                "--registry",
                "https://npm.internal.example",
                "--userconfig",
                ".npmrc.internal",
                "--cafile=certs/corp.pem",
                "--@corp:registry=https://scoped.internal",
                "--prefix",
                "/tmp/ignored",
                "@corp/ui@1.0.0",
            ]),
            cwd,
        );
        assert_eq!(npm_plan.targets, vec!["npm:@corp/ui@1.0.0"]);
        assert_eq!(
            npm_plan.staging_args,
            vec![
                "--registry",
                "https://npm.internal.example",
                "--userconfig",
                "/workspace/app/.npmrc.internal",
                "--cafile",
                "/workspace/app/certs/corp.pem",
                "--@corp:registry",
                "https://scoped.internal",
            ]
        );

        let yarn_plan = extract_install_plan(
            "yarn",
            &s(&[
                "add",
                "--registry=https://yarn.internal",
                "--use-yarnrc",
                ".yarnrc.yml",
                "--cafile",
                "/etc/ssl/corp.pem",
                "react@18.3.1",
            ]),
            cwd,
        );
        assert_eq!(yarn_plan.targets, vec!["npm:react@18.3.1"]);
        assert_eq!(
            yarn_plan.staging_args,
            vec![
                "--registry",
                "https://yarn.internal",
                "--cafile",
                "/etc/ssl/corp.pem",
            ]
        );

        // Non-install commands should produce an empty plan (no staging args).
        let non_install =
            extract_install_plan("npm", &s(&["test", "--registry", "https://reg"]), cwd);
        assert_eq!(non_install, InstallPlan::default());

        // Flags after `--` or dangling flags without values are ignored safely.
        let edge_plan = extract_install_plan(
            "pnpm",
            &s(&[
                "add",
                "--registry",
                "https://pnpm.internal",
                "zod@3.23.8",
                "--",
                "--userconfig",
            ]),
            cwd,
        );
        assert_eq!(
            edge_plan.targets,
            vec!["npm:zod@3.23.8", "npm:--userconfig"]
        );
        assert_eq!(
            edge_plan.staging_args,
            vec!["--registry", "https://pnpm.internal"]
        );

        let dangling = extract_install_plan("npm", &s(&["install", "ms@2.1.3", "--registry"]), cwd);
        assert_eq!(dangling.targets, vec!["npm:ms@2.1.3"]);
        assert!(dangling.staging_args.is_empty());
    }

    #[test]
    fn extracts_pip_and_uv_index_and_trusted_host_flags() {
        let cwd = Path::new("/workspace/pyapp");

        let pip_plan = extract_install_plan(
            "pip",
            &s(&[
                "install",
                "-i",
                "https://pypi.internal/simple",
                "--extra-index-url",
                "https://mirror.internal/simple",
                "-f",
                "./wheelhouse",
                "--find-links=https://links.internal/wheels",
                "--trusted-host",
                "pypi.internal",
                "--cert",
                "certs/ca.pem",
                "--no-index",
                "--pre",
                "private-pkg==1.2.3",
            ]),
            cwd,
        );
        assert_eq!(pip_plan.targets, vec!["pypi:private-pkg==1.2.3"]);
        assert_eq!(
            pip_plan.staging_args,
            vec![
                "--index-url",
                "https://pypi.internal/simple",
                "--extra-index-url",
                "https://mirror.internal/simple",
                "--find-links",
                "/workspace/pyapp/./wheelhouse",
                "--find-links",
                "https://links.internal/wheels",
                "--trusted-host",
                "pypi.internal",
                "--cert",
                "/workspace/pyapp/certs/ca.pem",
                "--no-index",
                "--pre",
            ]
        );

        let pip3_eq_plan = extract_install_plan(
            "pip3",
            &s(&[
                "install",
                "--index-url=https://pypi.internal/simple",
                "--extra-index-url=https://m2.internal/simple",
                "--trusted-host=pypi.internal",
                "flask==3.0.0",
            ]),
            cwd,
        );
        assert_eq!(pip3_eq_plan.targets, vec!["pypi:flask==3.0.0"]);
        assert_eq!(
            pip3_eq_plan.staging_args,
            vec![
                "--index-url",
                "https://pypi.internal/simple",
                "--extra-index-url",
                "https://m2.internal/simple",
                "--trusted-host",
                "pypi.internal",
            ]
        );

        let uv_plan = extract_install_plan(
            "uv",
            &s(&[
                "pip",
                "install",
                "--default-index",
                "https://pypi.internal/simple",
                "--index",
                "corp=https://corp.internal/simple",
                "--allow-insecure-host",
                "corp.internal",
                "-f",
                "dist",
                "--no-index",
                "httpx==0.27.0",
            ]),
            cwd,
        );
        assert_eq!(uv_plan.targets, vec!["pypi:httpx==0.27.0"]);
        assert_eq!(
            uv_plan.staging_args,
            vec![
                "--index-url",
                "https://pypi.internal/simple",
                "--extra-index-url",
                "https://corp.internal/simple",
                "--trusted-host",
                "corp.internal",
                "--find-links",
                "/workspace/pyapp/dist",
                "--no-index",
            ]
        );
    }

    #[test]
    fn extracts_index_flags_from_requirements_files_and_cli() {
        let dir =
            std::env::temp_dir().join(format!("antibluff-req-flags-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let req_path = dir.join("requirements.txt");
        fs::write(
            &req_path,
            "--index-url https://req.internal/simple\n\
             --trusted-host req.internal # internal CA\n\
             -f wheels\n\
             private-lib==2.0.0\n",
        )
        .unwrap();

        let plan = extract_install_plan(
            "pip",
            &s(&[
                "install",
                "-r",
                "requirements.txt",
                "--extra-index-url",
                "https://cli.internal/simple",
            ]),
            &dir,
        );
        assert_eq!(plan.targets, vec!["pypi:private-lib==2.0.0"]);
        assert_eq!(
            plan.staging_args,
            vec![
                "--index-url",
                "https://req.internal/simple",
                "--trusted-host",
                "req.internal",
                "--find-links",
                &dir.join("wheels").display().to_string(),
                "--extra-index-url",
                "https://cli.internal/simple",
            ]
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn inherits_project_npmrc_unless_explicit_userconfig_is_provided() {
        let root = std::env::temp_dir().join(format!(
            "antibluff-npmrc-inherit-test-{}",
            std::process::id()
        ));
        let sub = root.join("subproj");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&sub).unwrap();
        let root_npmrc = root.join(".npmrc");
        let sub_npmrc = sub.join(".npmrc");
        fs::write(&root_npmrc, "@corp:registry=https://npm.internal/\n").unwrap();
        fs::write(&sub_npmrc, "@sub:registry=https://sub.internal/\n").unwrap();

        // Inherits `<cwd>/.npmrc` automatically when no `--userconfig` is passed.
        let plan = extract_install_plan("npm", &s(&["install", "@corp/ui@1.0.0"]), &root);
        assert_eq!(plan.targets, vec!["npm:@corp/ui@1.0.0"]);
        assert_eq!(
            plan.staging_args,
            vec!["--userconfig", &root_npmrc.display().to_string()]
        );

        // Explicit `--userconfig` takes precedence and suppresses automatic `.npmrc` inheritance.
        let explicit = extract_install_plan(
            "npm",
            &s(&[
                "install",
                "--userconfig",
                ".npmrc.override",
                "@corp/ui@1.0.0",
            ]),
            &root,
        );
        assert_eq!(
            explicit.staging_args,
            vec![
                "--userconfig",
                &root.join(".npmrc.override").display().to_string(),
            ]
        );

        // `--prefix` / `-C` / `--cwd` selects `<project_dir>/.npmrc`.
        let prefixed = extract_install_plan(
            "npm",
            &s(&["--prefix", "subproj", "install", "@sub/pkg@2.0.0"]),
            &root,
        );
        assert_eq!(
            prefixed.staging_args,
            vec!["--userconfig", &sub_npmrc.display().to_string()]
        );

        let yarn_cwd = extract_install_plan(
            "yarn",
            &s(&["--cwd", "subproj", "add", "@sub/pkg@2.0.0"]),
            &root,
        );
        assert_eq!(
            yarn_cwd.staging_args,
            vec!["--userconfig", &sub_npmrc.display().to_string()]
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn reads_package_json_from_prefix_c_dir_and_cwd_overrides() {
        let root =
            std::env::temp_dir().join(format!("antibluff-prefix-cwd-test-{}", std::process::id()));
        let target_dir = root.join("packages").join("web");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&target_dir).unwrap();
        fs::write(
            root.join("package.json"),
            r#"{"dependencies": {"root-only": "^1.0.0"}}"#,
        )
        .unwrap();
        fs::write(
            target_dir.join("package.json"),
            r#"{"dependencies": {"local-util": "file:../util", "web-dep": "^2.3.4"}}"#,
        )
        .unwrap();
        let target_npmrc = target_dir.join(".npmrc");
        fs::write(&target_npmrc, "registry=https://web.internal/\n").unwrap();

        let expected_local = root.join("packages").join("util").display().to_string();
        let expected_targets = vec![expected_local, "npm:web-dep@2.3.4".to_string()];

        // npm --prefix <dir> install
        let npm_plan =
            extract_install_plan("npm", &s(&["--prefix", "packages/web", "install"]), &root);
        assert_eq!(npm_plan.targets, expected_targets);
        assert_eq!(
            npm_plan.staging_args,
            vec!["--userconfig", &target_npmrc.display().to_string()]
        );

        // npm install --prefix=<dir>
        let npm_eq = extract_install_plan("npm", &s(&["install", "--prefix=packages/web"]), &root);
        assert_eq!(npm_eq.targets, expected_targets);

        // pnpm -C <dir> install
        let pnpm_c = extract_install_plan("pnpm", &s(&["-C", "packages/web", "install"]), &root);
        assert_eq!(pnpm_c.targets, expected_targets);

        // pnpm --dir=<dir> ci
        let pnpm_dir = extract_install_plan("pnpm", &s(&["--dir=packages/web", "ci"]), &root);
        assert_eq!(pnpm_dir.targets, expected_targets);

        // yarn --cwd <dir> (implicit install) and yarn --cwd=<dir> install
        let yarn_bare = extract_install_plan("yarn", &s(&["--cwd", "packages/web"]), &root);
        assert_eq!(yarn_bare.targets, expected_targets);

        let yarn_install =
            extract_install_plan("yarn", &s(&["--cwd=packages/web", "install"]), &root);
        assert_eq!(yarn_install.targets, expected_targets);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn resolves_local_filesystem_and_editable_targets_without_ecosystem_prefix() {
        let cwd = Path::new("/workspace/app");

        // npm / pnpm / yarn local paths, file: URLs, and .tgz archives
        assert_eq!(
            extract_install_targets(
                "npm",
                &s(&[
                    "install",
                    "./pkg",
                    "../shared-pkg",
                    "/opt/vendor/local-lib",
                    "dist/my-pkg-1.0.0.tgz",
                    "file:../linked",
                    "lodash@4.17.19",
                ]),
                cwd,
            ),
            vec![
                "/workspace/app/pkg",
                "/workspace/shared-pkg",
                "/opt/vendor/local-lib",
                "/workspace/app/dist/my-pkg-1.0.0.tgz",
                "/workspace/linked",
                "npm:lodash@4.17.19",
            ]
        );

        // pip local paths, .whl/.tar.gz archives, and -e / --editable (with extras)
        assert_eq!(
            extract_install_targets(
                "pip",
                &s(&[
                    "install",
                    "-e",
                    "./editable-pkg[dev]",
                    "--editable=../sibling",
                    "./local-dir",
                    "/abs/wheels/demo-1.0.0-py3-none-any.whl",
                    "dist/sdist-0.2.0.tar.gz",
                    "requests==2.31.0",
                ]),
                cwd,
            ),
            vec![
                "/workspace/app/editable-pkg",
                "/workspace/sibling",
                "/workspace/app/local-dir",
                "/abs/wheels/demo-1.0.0-py3-none-any.whl",
                "/workspace/app/dist/sdist-0.2.0.tar.gz",
                "pypi:requests==2.31.0",
            ]
        );

        // uv pip install -e . and uv add --editable ./pkg
        assert_eq!(
            extract_install_targets("uv", &s(&["pip", "install", "-e", "."]), cwd),
            vec!["/workspace/app"]
        );
        assert_eq!(
            extract_install_targets(
                "uv",
                &s(&["add", "--editable", "./local-mod", "httpx==0.27.0"]),
                cwd,
            ),
            vec!["/workspace/app/local-mod", "pypi:httpx==0.27.0"]
        );

        // Remote URL archives stay prefixed as registry/URL specs rather than local paths.
        assert_eq!(
            extract_install_targets(
                "pip",
                &s(&["install", "https://example.com/pkg-1.0.0-py3-none-any.whl"]),
                cwd,
            ),
            vec!["pypi:https://example.com/pkg-1.0.0-py3-none-any.whl"]
        );
    }
}
