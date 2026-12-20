//! Parsing `~/.zshrc` for `$ZSH`, `$ZSH_CUSTOM`, `plugins=(...)`, and `ZSH_THEME`.

use std::fs;
use std::path::{Path, PathBuf};

/// `$ZSH` from `~/.zshrc` (`export ZSH="$HOME/.oh-my-zsh"`), else `~/.oh-my-zsh`.
pub(in crate::discovery) fn ohmyzsh_root(home: &Path, zshrc: &Path) -> PathBuf {
    if let Ok(txt) = fs::read_to_string(zshrc) {
        let home_str = home.to_string_lossy();
        for line in txt.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let rest = line
                .strip_prefix("export ZSH=")
                .or_else(|| line.strip_prefix("ZSH="));
            let Some(raw) = rest else {
                continue;
            };
            let raw = raw.trim().trim_matches('"').trim_matches('\'');
            let expanded = raw
                .replace("$HOME", &home_str)
                .replace("${HOME}", &home_str);
            let expanded = if let Some(rest) = expanded.strip_prefix("~/") {
                home.join(rest).to_string_lossy().into_owned()
            } else {
                expanded
            };
            if !expanded.is_empty() && !expanded.contains('$') {
                return PathBuf::from(expanded);
            }
        }
    }
    home.join(".oh-my-zsh")
}

/// `plugins=(git zsh-autosuggestions history)` from `~/.zshrc`, including the multi-line form.
pub(super) fn zshrc_enabled_plugins(zshrc_text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_list = false;
    for line in zshrc_text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let body = if in_list {
            Some(line)
        } else if let Some(rest) = line.strip_prefix("plugins=(") {
            in_list = true;
            Some(rest)
        } else if let Some(rest) = line.strip_prefix("plugins+=(") {
            in_list = true;
            Some(rest)
        } else {
            None
        };
        let Some(body) = body else {
            continue;
        };
        let (names, closed) = match body.split_once(')') {
            Some((inner, _)) => (inner, true),
            None => (body, false),
        };
        for name in names.split_whitespace() {
            let name = name.trim_matches(['"', '\'']);
            if !name.is_empty() && !out.iter().any(|n| n == name) {
                out.push(name.to_string());
            }
        }
        if closed {
            in_list = false;
        }
    }
    out
}

/// `ZSH_THEME="fletcherm"` from `~/.zshrc`. `random` and empty are not a theme.
pub(super) fn zshrc_theme(zshrc_text: &str) -> Option<String> {
    for line in zshrc_text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some(rest) = line.strip_prefix("ZSH_THEME=") else {
            continue;
        };
        let theme = rest.trim().trim_matches('"').trim_matches('\'');
        if theme.is_empty() || theme == "random" || theme.contains('$') {
            return None;
        }
        return Some(theme.to_string());
    }
    None
}

/// `$ZSH_CUSTOM` from `~/.zshrc`, else `$ZSH/custom`.
pub(super) fn custom_dir(zsh_root: &Path, zshrc_text: &str) -> PathBuf {
    let zsh_str = zsh_root.to_string_lossy();
    for line in zshrc_text.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let rest = line
            .strip_prefix("export ZSH_CUSTOM=")
            .or_else(|| line.strip_prefix("ZSH_CUSTOM="));
        let Some(raw) = rest else {
            continue;
        };
        let raw = raw.trim().trim_matches('"').trim_matches('\'');
        let expanded = raw.replace("$ZSH", &zsh_str).replace("${ZSH}", &zsh_str);
        let expanded = match (dirs::home_dir(), expanded.strip_prefix("~/")) {
            (Some(home), Some(rest)) => home.join(rest).to_string_lossy().into_owned(),
            _ => expanded.replace(
                "$HOME",
                &dirs::home_dir().unwrap_or_default().to_string_lossy(),
            ),
        };
        if !expanded.is_empty() && !expanded.contains('$') {
            return PathBuf::from(expanded);
        }
    }
    zsh_root.join("custom")
}
