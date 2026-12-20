//! Global `node_modules` discovery, including version-manager layouts and `~/.npmrc`.

use std::fs;
use std::path::{Path, PathBuf};

/// Global `node_modules` roots that exist on this machine, resolved from the current home.
pub(in crate::discovery) fn candidate_global_npm_dirs() -> Vec<PathBuf> {
    global_npm_dirs(dirs::home_dir().as_deref())
}

/// Global `node_modules` directories, including version-manager layouts.
///
/// nvm keeps packages at `~/.nvm/versions/node/<version>/lib/node_modules`, not in
/// `~/.nvm/versions/node` itself. Treating the versions directory as a
/// `node_modules` root misses every nvm-installed package (on a typical Mac the
/// only hit left is Homebrew's `npm` and `corepack`).
pub(super) fn global_npm_dirs(home: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for path in [
        "/opt/homebrew/lib/node_modules",
        "/usr/local/lib/node_modules",
        "/usr/lib/node_modules",
    ] {
        push_existing_dir(&mut out, PathBuf::from(path));
    }

    let Some(home) = home else {
        return out;
    };

    for rel in [
        ".npm-global/lib/node_modules",
        ".npm-packages/lib/node_modules",
        ".node/lib/node_modules",
        ".local/lib/node_modules",
        ".config/yarn/global/node_modules",
        ".yarn/global/node_modules",
        ".bun/install/global/node_modules",
        "n/lib/node_modules",
    ] {
        push_existing_dir(&mut out, home.join(rel));
    }
    if let Some(prefix_modules) = npmrc_prefix_node_modules(&home.join(".npmrc"), home) {
        push_existing_dir(&mut out, prefix_modules);
    }

    // nvm, n, volta, asdf, fnm: one `node_modules` per installed Node version.
    for versions_root in [
        home.join(".nvm/versions/node"),
        home.join(".n/versions/node"),
        home.join(".volta/tools/image/node"),
        home.join(".asdf/installs/nodejs"),
        home.join(".local/share/fnm/node-versions"),
        home.join(".fnm/node-versions"),
        home.join("Library/Application Support/fnm/node-versions"),
    ] {
        collect_versioned_node_modules(&versions_root, &mut out);
    }
    if let Some(data_home) = dirs::data_dir() {
        collect_versioned_node_modules(&data_home.join("fnm/node-versions"), &mut out);
    }

    // pnpm global: `~/Library/pnpm/global/<major>/node_modules`
    for global_root in [
        home.join("Library/pnpm/global"),
        home.join(".local/share/pnpm/global"),
    ] {
        collect_child_node_modules(&global_root, &mut out);
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(roaming) = dirs::data_dir() {
            push_existing_dir(&mut out, roaming.join("npm/node_modules"));
            collect_versioned_node_modules(&roaming.join("nvm"), &mut out);
        }
    }

    out
}

/// Appends `path` when it is an existing directory not already listed.
fn push_existing_dir(out: &mut Vec<PathBuf>, path: PathBuf) {
    if path.is_dir() && !out.iter().any(|existing| existing == &path) {
        out.push(path);
    }
}

/// One `node_modules` per installed version under a version manager's versions root,
/// probing the `lib`, `installation/lib`, and flat layouts each manager uses.
fn collect_versioned_node_modules(versions_root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(versions_root) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let version_dir = entry.path();
        if !version_dir.is_dir() {
            continue;
        }
        for rel in [
            "lib/node_modules",
            "installation/lib/node_modules",
            "node_modules",
        ] {
            push_existing_dir(out, version_dir.join(rel));
        }
    }
}

/// A `node_modules` child of each directory under `parent` (pnpm's `global/<major>` layout).
fn collect_child_node_modules(parent: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        push_existing_dir(out, entry.path().join("node_modules"));
    }
}

/// The `prefix` from `~/.npmrc` resolved against `home`, as `<prefix>/lib/node_modules` or
/// the flat `<prefix>/node_modules`, whichever exists.
fn npmrc_prefix_node_modules(npmrc: &Path, home: &Path) -> Option<PathBuf> {
    let txt = fs::read_to_string(npmrc).ok()?;
    for line in txt.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != "prefix" {
            continue;
        }
        let raw = value.trim().trim_matches('"').trim_matches('\'');
        let prefix = if let Some(rest) = raw.strip_prefix("~/") {
            home.join(rest)
        } else if raw == "~" {
            home.to_path_buf()
        } else {
            PathBuf::from(raw)
        };
        let lib = prefix.join("lib/node_modules");
        if lib.is_dir() {
            return Some(lib);
        }
        let flat = prefix.join("node_modules");
        if flat.is_dir() {
            return Some(flat);
        }
    }
    None
}
