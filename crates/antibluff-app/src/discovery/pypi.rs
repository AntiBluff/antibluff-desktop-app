//! Python / PyPI discovery from system, user, and virtualenv `site-packages` directories.

use std::fs;
use std::path::{Path, PathBuf};

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};

use super::registry::{SeenSpecs, add_item};

/// `site-packages` roots on this machine: macOS framework Python (`~/Library/Python/<ver>`),
/// `~/.local/lib/python3.*`, and Homebrew's `python3.*` lib directories.
pub(super) fn candidate_python_site_packages_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(home) = dirs::home_dir() {
        // macOS user Python site-packages
        let mac_py = home.join("Library/Python");
        if let Ok(entries) = fs::read_dir(&mac_py) {
            for e in entries.filter_map(Result::ok) {
                out.push(e.path().join("lib/python/site-packages"));
            }
        }
        // Linux / Unix ~/.local/lib/python3.*/site-packages
        let local_lib = home.join(".local/lib");
        if let Ok(entries) = fs::read_dir(&local_lib) {
            for e in entries.filter_map(Result::ok) {
                out.push(e.path().join("site-packages"));
            }
        }
    }
    for base in ["/opt/homebrew/lib", "/usr/local/lib"] {
        if let Ok(entries) = fs::read_dir(base) {
            for e in entries.filter_map(Result::ok) {
                if e.file_name().to_string_lossy().starts_with("python3") {
                    out.push(e.path().join("site-packages"));
                }
            }
        }
    }
    out
}

/// One item per `<name>-<version>.dist-info` directory, keyed `pypi:<name>==<version>`,
/// with name and version read from its `METADATA` header.
pub(super) fn discover_pypi_site_packages(
    source_label: &str,
    sp_dir: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    max_items: usize,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let Ok(entries) = fs::read_dir(sp_dir) else {
        return;
    };
    let mut count = 0usize;

    for entry in entries.filter_map(Result::ok) {
        if count >= max_items {
            break;
        }
        let path = entry.path();
        let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !fname.ends_with(".dist-info") {
            continue;
        }
        progress(&path, items.len());
        let metadata_path = path.join("METADATA");
        let Ok(txt) = fs::read_to_string(&metadata_path) else {
            continue;
        };

        let mut name = None;
        let mut version = None;
        for line in txt.lines().take(30) {
            if name.is_none()
                && let Some(v) = line.strip_prefix("Name:")
            {
                name = Some(v.trim().to_string());
            }
            if version.is_none()
                && let Some(v) = line.strip_prefix("Version:")
            {
                version = Some(v.trim().to_string());
            }
            if name.is_some() && version.is_some() {
                break;
            }
        }

        if let (Some(n), Some(v)) = (name, version) {
            let spec = format!("pypi:{}=={}", n, v);
            let location = ItemLocation::new(
                path.to_string_lossy().to_string(),
                source_label.to_string(),
                v.clone(),
            );
            if add_item(
                items,
                seen,
                spec.clone(),
                DiscoveredItem {
                    kind: DiscoveredKind::PyPiPackage,
                    name: n,
                    version: v,
                    source_label: source_label.to_string(),
                    location_path: path.to_string_lossy().to_string(),
                    scan_spec: spec,
                    last_verdict: None,
                    last_risk_score: None,
                    last_scanned_at: None,
                    content_hash: None,
                    findings: Vec::new(),
                    locations: Vec::new(),
                },
                Some(location),
            ) {
                count += 1;
            }
        }
    }
}
