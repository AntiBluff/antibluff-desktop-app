//! Lightweight `.git` inspection helpers shared by git-backed plugin discovery modules.

use std::fs;
use std::path::Path;

/// `owner/repo` from `[remote "origin"]` in `<repo>/.git/config` when pointing to GitHub.
pub(in crate::discovery) fn git_origin_slug(repo: &Path) -> Option<String> {
    let config = fs::read_to_string(repo.join(".git/config")).ok()?;
    let mut in_origin = false;
    for line in config.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_origin = line.replace(' ', "") == "[remote\"origin\"]";
            continue;
        }
        if in_origin && let Some(url) = line.strip_prefix("url") {
            let url = url.trim_start_matches([' ', '=']).trim();
            return parse_github_owner_repo(url);
        }
    }
    None
}

/// `owner/repo` from a GitHub remote URL (https, ssh, or `git://`), else `None`.
pub(in crate::discovery) fn parse_github_owner_repo(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://github.com/")
        .or_else(|| url.strip_prefix("http://github.com/"))
        .or_else(|| url.strip_prefix("git@github.com:"))
        .or_else(|| url.strip_prefix("ssh://git@github.com/"))
        .or_else(|| url.strip_prefix("git://github.com/"))?;
    let mut parts = rest.trim_end_matches('/').splitn(3, '/');
    let owner = parts.next()?.trim();
    let repo = parts.next()?.trim().trim_end_matches(".git");
    if owner.is_empty() || repo.is_empty() {
        return None;
    }
    Some(format!("{owner}/{repo}"))
}

/// Short sha of `HEAD` from `.git/HEAD` (+ the ref file or `packed-refs`), without invoking git.
pub(in crate::discovery) fn git_head_short_sha(repo: &Path) -> Option<String> {
    let head = fs::read_to_string(repo.join(".git/HEAD")).ok()?;
    let head = head.trim();
    let sha = if let Some(reference) = head.strip_prefix("ref:") {
        let reference = reference.trim();
        match fs::read_to_string(repo.join(".git").join(reference)) {
            Ok(s) => s.trim().to_string(),
            Err(_) => {
                let packed = fs::read_to_string(repo.join(".git/packed-refs")).ok()?;
                packed.lines().find_map(|l| {
                    let (sha, name) = l.split_once(' ')?;
                    (name.trim() == reference).then(|| sha.trim().to_string())
                })?
            }
        }
    } else {
        head.to_string()
    };
    if sha.len() < 7 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(sha[..7].to_string())
}
