//! Short install-place naming and multi-copy summaries for inventory rows.

use std::collections::HashSet;

use super::path_rules::{
    INSTALL_MARKERS, is_generic_dir, is_install_root, is_volume_dir, split_path,
};

/// Project or environment directory that owns an install path.
///
/// `…/news_lp/node_modules/lodash` is `news_lp`. A global install
/// (`…/global/node_modules/lodash`) has no project, so this returns nothing
/// and the caller keeps the source label.
pub fn place_name(path: &str) -> Option<String> {
    let parts = split_path(path);
    let idx = parts
        .iter()
        .rposition(|part| INSTALL_MARKERS.contains(part))?;
    if idx == 0 {
        return None;
    }
    let parent = parts[idx - 1];
    if is_install_root(parent) {
        return None;
    }
    if is_generic_dir(parent) {
        if idx >= 2 {
            let grand = parts[idx - 2];
            if !is_install_root(grand) && !is_volume_dir(grand) {
                return Some(format!("{grand}/{parent}"));
            }
        }
        return Some(parent.to_string());
    }
    Some(parent.to_string())
}

/// One short place name for a list row. Never includes the filesystem path.
pub fn install_place(source_label: &str, path: &str) -> String {
    place_name(path).unwrap_or_else(|| source_label.to_string())
}

/// Label and hover text for one package version.
///
/// Several copies of the same spec collapse to `44 installs`. The paths stay
/// in the tooltip. Duplicate paths count once.
pub fn installs_summary(
    source_label: &str,
    location_path: &str,
    locations: &[(&str, &str)],
) -> (String, String) {
    let mut places: Vec<(&str, &str)> = Vec::new();
    let mut seen = HashSet::new();
    let fallback = [(source_label, location_path)];
    let source: &[_] = if locations.is_empty() {
        &fallback
    } else {
        locations
    };
    for &(label, path) in source {
        if path.is_empty() || !seen.insert(path) {
            continue;
        }
        places.push((label, path));
    }
    if places.is_empty() {
        return (source_label.to_string(), String::new());
    }
    let label = if places.len() == 1 {
        install_place(places[0].0, places[0].1)
    } else {
        format!("{} installs", places.len())
    };
    let tooltip = if places.len() == 1 {
        places[0].1.to_string()
    } else {
        let shown: Vec<String> = places
            .iter()
            .take(8)
            .map(|(src, path)| install_place(src, path))
            .collect();
        let mut tip = shown.join(", ");
        let extra = places.len().saturating_sub(8);
        if extra > 0 {
            tip.push_str(&format!(", +{extra} more"));
        }
        tip
    };
    (label, tooltip)
}
