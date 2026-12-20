//! Neovim / Vim plugin discovery from `~/.local/share/nvim/` (`lazy/`, `site/pack/`, `plugged/`).

use std::fs;
use std::path::{Path, PathBuf};

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};

use crate::discovery::git::{git_head_short_sha, git_origin_slug};
use crate::discovery::registry::{SeenSpecs, add_item, blank_item};

/// Candidate plugin manager roots under `$XDG_DATA_HOME/nvim` or `~/.local/share/nvim`.
pub(super) fn candidate_neovim_plugin_roots() -> Vec<(String, PathBuf)> {
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|h| h.join(".local").join("share")));
    let Some(data_home) = data_home else {
        return Vec::new();
    };
    let nvim = data_home.join("nvim");
    let mut out = vec![
        ("Neovim (lazy.nvim)".to_string(), nvim.join("lazy")),
        ("Neovim (vim-plug)".to_string(), nvim.join("plugged")),
    ];

    // Native packages (`site/pack/<manager>/{start,opt}/<plugin>`), used by packer.nvim,
    // mini.deps, paq, and Neovim's built-in `:packadd`.
    let pack_root = nvim.join("site").join("pack");
    if let Ok(managers) = fs::read_dir(&pack_root) {
        for mgr in managers.filter_map(Result::ok) {
            let mgr_path = mgr.path();
            if !mgr_path.is_dir() {
                continue;
            }
            let mgr_name = mgr.file_name().to_string_lossy().into_owned();
            for slot in ["start", "opt"] {
                let slot_dir = mgr_path.join(slot);
                if slot_dir.is_dir() {
                    out.push((format!("Neovim ({mgr_name}/{slot})"), slot_dir));
                }
            }
        }
    }
    out
}

/// Discovers installed Neovim plugins directly inside one plugin manager root.
pub(super) fn discover_neovim_plugins_in_root(
    source_label: &str,
    plugins_root: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let Ok(entries) = fs::read_dir(plugins_root) else {
        return;
    };
    for entry in entries.filter_map(Result::ok).take(300) {
        let plugin_dir = entry.path();
        if !plugin_dir.is_dir() || entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        progress(&plugin_dir, items.len());
        if !looks_like_neovim_plugin(&plugin_dir) {
            continue;
        }
        let dir_name = entry.file_name().to_string_lossy().into_owned();
        let path_str = plugin_dir.to_string_lossy().into_owned();
        let remote_slug = git_origin_slug(&plugin_dir);
        let version = git_head_short_sha(&plugin_dir).unwrap_or_else(|| "installed".to_string());
        let (spec, display) = match remote_slug {
            Some(slug) => (format!("nvim:{slug}"), slug),
            None => (path_str.clone(), dir_name),
        };
        let location = ItemLocation::new(path_str, source_label, version.clone());
        add_item(
            items,
            seen,
            spec.clone(),
            blank_item(DiscoveredKind::NeovimPlugin, display, version, spec),
            Some(location),
        );
    }
}

fn looks_like_neovim_plugin(dir: &Path) -> bool {
    [
        "lua", "plugin", "ftplugin", "autoload", "after", "colors", "syntax", "doc", "queries",
    ]
    .iter()
    .any(|sub| dir.join(sub).is_dir())
        || dir.join("init.lua").is_file()
        || dir.join(".git").exists()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::test_util::scratch_dir;

    #[test]
    fn discovers_lazy_neovim_plugin_with_git_remote_and_sha() {
        let root = scratch_dir("nvim-lazy");
        let plug = root.join("telescope.nvim");
        fs::create_dir_all(plug.join("lua/telescope")).unwrap();
        fs::create_dir_all(plug.join(".git/refs/heads")).unwrap();
        fs::write(
            plug.join(".git/config"),
            "[remote \"origin\"]\n\turl = https://github.com/nvim-telescope/telescope.nvim.git\n",
        )
        .unwrap();
        fs::write(plug.join(".git/HEAD"), "ref: refs/heads/master\n").unwrap();
        fs::write(
            plug.join(".git/refs/heads/master"),
            "0123456789abcdef0123456789abcdef01234567\n",
        )
        .unwrap();

        let mut items = Vec::new();
        let mut seen = SeenSpecs::new();
        discover_neovim_plugins_in_root(
            "Neovim (lazy.nvim)",
            &root,
            &mut items,
            &mut seen,
            &mut |_, _| {},
        );

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, DiscoveredKind::NeovimPlugin);
        assert_eq!(items[0].name, "nvim-telescope/telescope.nvim");
        assert_eq!(items[0].scan_spec, "nvim:nvim-telescope/telescope.nvim");
        assert_eq!(items[0].version, "0123456");
        let _ = fs::remove_dir_all(&root);
    }
}
