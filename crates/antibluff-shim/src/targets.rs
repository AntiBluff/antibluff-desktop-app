//! CLI argument parsing and manifest readers for extracting install target specs.

use serde_json::Value;
use std::fs;
use std::path::Path;

const MAX_PACKAGE_JSON_ENTRIES: usize = 25;
const MAX_REQUIREMENTS_LINES: usize = 35;

/// Parse package manager CLI arguments to detect installation subcommands and normalize target specs.
pub(crate) fn extract_install_targets(tool: &str, args: &[String], cwd: &Path) -> Vec<String> {
    let tool_lower = tool.to_ascii_lowercase();
    let positional = extract_positional_args(&tool_lower, args);

    match tool_lower.as_str() {
        "npm" | "pnpm" => extract_npm_targets(&positional, cwd),
        "yarn" => extract_yarn_targets(&positional, cwd),
        "pip" | "pip3" => extract_pip_targets(args, &positional, cwd),
        "uv" => extract_uv_targets(args, &positional, cwd),
        "brew" => extract_brew_targets(&positional),
        _ => Vec::new(),
    }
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
        "npm" | "pnpm" => matches!(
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
        ),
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

fn extract_pip_targets(args: &[String], positional: &[&str], cwd: &Path) -> Vec<String> {
    let Some(&sub) = positional.first() else {
        return Vec::new();
    };
    if sub != "install" {
        return Vec::new();
    }
    let mut targets = collect_requirement_file_targets(args, cwd);
    targets.extend(prefixed_targets("pypi", &positional[1..]));
    targets
}

fn extract_uv_targets(args: &[String], positional: &[&str], cwd: &Path) -> Vec<String> {
    match positional {
        ["pip", "install", rest @ ..] => {
            let mut targets = collect_requirement_file_targets(args, cwd);
            targets.extend(prefixed_targets("pypi", rest));
            targets
        }
        ["add", rest @ ..] => prefixed_targets("pypi", rest),
        _ => Vec::new(),
    }
}

/// Extract targets from every `-r <file>`, `--requirement <file>`, or
/// `--requirement=<file>` argument on the command line.
fn collect_requirement_file_targets(args: &[String], cwd: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            break;
        }
        if matches!(arg, "-r" | "--requirement") {
            if let Some(path) = args.get(i + 1) {
                out.extend(read_requirements_txt_targets(&cwd.join(path)));
            }
            i += 2;
            continue;
        }
        if let Some(path) = arg.strip_prefix("--requirement=") {
            out.extend(read_requirements_txt_targets(&cwd.join(path)));
        }
        i += 1;
    }
    out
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

/// `pypi:<req>` specs from a requirements file (up to 35 lines, comment text stripped and
/// `-` option lines skipped).
fn read_requirements_txt_targets(req_path: &Path) -> Vec<String> {
    let Ok(txt) = fs::read_to_string(req_path) else {
        return Vec::new();
    };
    txt.lines()
        .take(MAX_REQUIREMENTS_LINES)
        .filter_map(|line| {
            let trimmed = line.split('#').next().unwrap_or("").trim();
            (!trimmed.is_empty() && !trimmed.starts_with('-')).then(|| format!("pypi:{trimmed}"))
        })
        .collect()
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
}
