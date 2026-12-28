//! CLI argument parsing and manifest readers for extracting install target specs.

use serde_json::Value;
use std::fs;
use std::path::Path;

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

    let (targets, mut staging_args) = match tool_lower.as_str() {
        "npm" | "pnpm" => (extract_npm_targets(&positional, cwd), Vec::new()),
        "yarn" => (extract_yarn_targets(&positional, cwd), Vec::new()),
        "pip" | "pip3" => extract_pip_plan(args, &positional, cwd),
        "uv" => extract_uv_plan(args, &positional, cwd),
        "brew" => (extract_brew_targets(&positional), Vec::new()),
        _ => (Vec::new(), Vec::new()),
    };

    if targets.is_empty() {
        return InstallPlan::default();
    }

    staging_args.extend(extract_staging_args(&tool_lower, args, cwd));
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
            "-i" | "--index-url"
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
            "-i" | "--index-url"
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

fn extract_npm_targets(positional: &[&str], cwd: &Path) -> Vec<String> {
    let Some(&sub) = positional.first() else {
        return Vec::new();
    };
    if !matches!(sub, "install" | "i" | "add" | "ci") {
        return Vec::new();
    }
    let pkg_args = prefixed_targets("npm", &positional[1..]);
    if !pkg_args.is_empty() {
        return pkg_args;
    }
    read_package_json_targets(&cwd.join("package.json"))
}

fn extract_yarn_targets(positional: &[&str], cwd: &Path) -> Vec<String> {
    let Some(&sub) = positional.first() else {
        return read_package_json_targets(&cwd.join("package.json"));
    };
    match sub {
        "add" => prefixed_targets("npm", &positional[1..]),
        "install" => read_package_json_targets(&cwd.join("package.json")),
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
    targets.extend(prefixed_targets("pypi", &positional[1..]));
    (targets, req_flags)
}

fn extract_uv_plan(args: &[String], positional: &[&str], cwd: &Path) -> (Vec<String>, Vec<String>) {
    match positional {
        ["pip", "install", rest @ ..] => {
            let (mut targets, req_flags) = collect_requirement_file_plan(args, cwd);
            targets.extend(prefixed_targets("pypi", rest));
            (targets, req_flags)
        }
        ["add", rest @ ..] => (prefixed_targets("pypi", rest), Vec::new()),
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
    for section in ["dependencies", "devDependencies"] {
        let Some(obj) = doc.get(section).and_then(Value::as_object) else {
            continue;
        };
        for (name, val) in obj.iter().take(MAX_PACKAGE_JSON_ENTRIES) {
            if let Some(ver) = val.as_str() {
                let clean = ver.trim_start_matches('^').trim_start_matches('~').trim();
                out.push(format!("npm:{name}@{clean}"));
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
            flags.extend(extract_staging_args("pip", &tokens, base_dir));
        } else {
            targets.push(format!("pypi:{trimmed}"));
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
}
