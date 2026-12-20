//! Lightweight `.git` inspection for Oh My Zsh checkouts and custom plugins.

use std::fs;
use std::path::Path;

pub(super) use crate::discovery::git::git_head_short_sha;
use crate::discovery::git::{git_origin_slug, parse_github_owner_repo};

/// `owner/repo` from a custom plugin checkout: a `URL` file (Oh My Zsh's own convention for
/// `custom/plugins/<name>/URL`) or `.git/config`'s `origin` remote. Only GitHub remotes map to
/// an `omz:<owner>/<repo>` spec the engine can fetch.
pub(super) fn custom_plugin_github_repo(plugin_dir: &Path) -> Option<String> {
    if let Ok(url) = fs::read_to_string(plugin_dir.join("URL"))
        && let Some(repo) = parse_github_owner_repo(url.trim())
    {
        return Some(repo);
    }
    git_origin_slug(plugin_dir)
}

/// The Oh My Zsh checkout's short `HEAD` sha, used as every built-in's version.
pub(super) fn ohmyzsh_head_sha(zsh_root: &Path) -> Option<String> {
    git_head_short_sha(zsh_root)
}
