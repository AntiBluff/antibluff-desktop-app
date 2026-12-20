//! Locate a finding's relative file path inside an installed package directory.

use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Find `relative` inside the installed package. `location` is the inventory
/// path (package directory, `package.json`, or `*.dist-info`).
#[must_use]
pub fn resolve_finding_file(location: &Path, relative: &str) -> Option<PathBuf> {
    let relative = relative.trim().trim_start_matches("./").replace('\\', "/");
    if relative.is_empty() || relative.split('/').any(|part| part == "..") {
        return None;
    }
    let rel = Path::new(&relative);
    if rel.is_absolute() {
        return rel.is_file().then(|| rel.to_path_buf());
    }

    let anchor = if location.is_file() {
        location.parent()?.to_path_buf()
    } else {
        location.to_path_buf()
    };
    let mut roots = Vec::new();
    let anchor_name = anchor
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    if (anchor_name.ends_with(".dist-info") || anchor_name.ends_with(".egg-info"))
        && let Some(parent) = anchor.parent()
    {
        roots.push(parent.to_path_buf());
    }
    roots.push(anchor.clone());
    if let Some(parent) = anchor.parent()
        && !roots.iter().any(|root| root == parent)
    {
        roots.push(parent.to_path_buf());
    }

    let suffixes = path_suffixes(rel);
    for root in &roots {
        for suffix in &suffixes {
            let candidate = root.join(suffix);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    let file_name = rel.file_name()?;
    let search_root = roots.first()?;
    let mut matched_name = None;
    let mut seen = 0usize;
    for entry in WalkDir::new(search_root)
        .max_depth(5)
        .into_iter()
        .filter_map(Result::ok)
    {
        seen += 1;
        if seen > 4000 {
            break;
        }
        if !entry.file_type().is_file() || entry.file_name() != file_name {
            continue;
        }
        let path = entry.into_path();
        if suffixes.iter().any(|suffix| path.ends_with(suffix)) {
            return Some(path);
        }
        if matched_name.is_none() {
            matched_name = Some(path);
        }
    }
    matched_name
}

/// Every trailing sub-path of `rel`, longest first, so a deep relative path
/// still matches when the install root repeats it.
fn path_suffixes(rel: &Path) -> Vec<PathBuf> {
    let parts: Vec<_> = rel.components().collect();
    (0..parts.len())
        .map(|start| parts[start..].iter().collect())
        .filter(|suffix: &PathBuf| !suffix.as_os_str().is_empty())
        .collect()
}
