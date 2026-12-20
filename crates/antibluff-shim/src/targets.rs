//! CLI argument parsing and manifest readers for extracting install target specs.

use serde_json::Value;
use std::fs;
use std::path::Path;

const MAX_PACKAGE_JSON_ENTRIES: usize = 25;
const MAX_REQUIREMENTS_LINES: usize = 35;

/// Parse package manager CLI arguments to detect installation subcommands and normalize target specs.
pub(crate) fn extract_install_targets(tool: &str, args: &[String], cwd: &Path) -> Vec<String> {
    let tool_lower = tool.to_ascii_lowercase();
    let positional: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|arg| !arg.starts_with('-'))
        .collect();

    match tool_lower.as_str() {
        "npm" | "pnpm" => extract_npm_targets(&positional, cwd),
        "yarn" => extract_yarn_targets(&positional, cwd),
        "pip" | "pip3" => extract_pip_targets(args, &positional, cwd),
        "uv" => extract_uv_targets(&positional),
        "brew" => extract_brew_targets(&positional),
        _ => Vec::new(),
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
    for window in args.windows(2) {
        if matches!(window[0].as_str(), "-r" | "--requirement") {
            return read_requirements_txt_targets(&cwd.join(&window[1]));
        }
    }
    prefixed_targets("pypi", &positional[1..])
}

fn extract_uv_targets(positional: &[&str]) -> Vec<String> {
    match positional {
        ["pip", "install", rest @ ..] | ["add", rest @ ..] => prefixed_targets("pypi", rest),
        _ => Vec::new(),
    }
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

    #[test]
    fn test_extract_install_targets_across_package_managers() {
        let cwd = Path::new(".");

        let npm_targets = extract_install_targets(
            "npm",
            &[
                "install".to_string(),
                "--save".to_string(),
                "lodash@4.17.19".to_string(),
            ],
            cwd,
        );
        assert_eq!(npm_targets, vec!["npm:lodash@4.17.19"]);

        let yarn_targets = extract_install_targets(
            "yarn",
            &["add".to_string(), "express@4.18.2".to_string()],
            cwd,
        );
        assert_eq!(yarn_targets, vec!["npm:express@4.18.2"]);

        let pip_targets = extract_install_targets(
            "pip",
            &["install".to_string(), "requests==2.28.0".to_string()],
            cwd,
        );
        assert_eq!(pip_targets, vec!["pypi:requests==2.28.0"]);

        let brew_targets =
            extract_install_targets("brew", &["install".to_string(), "jq".to_string()], cwd);
        assert_eq!(brew_targets, vec!["brew:jq"]);

        // Non-install commands should return empty
        let non_install = extract_install_targets("npm", &["test".to_string()], cwd);
        assert!(non_install.is_empty());
    }
}
