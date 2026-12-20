//! Homebrew discovery from the Cellar.

use std::fs;
use std::path::Path;

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};

use super::registry::{SeenSpecs, add_item};

/// One item per formula directory in the Cellar, keyed `brew:<formula>`; the first keg
/// (version folder) inside it supplies the version, defaulting to `installed`.
pub(super) fn discover_homebrew_cellar(
    cellar: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    max_items: usize,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let Ok(entries) = fs::read_dir(cellar) else {
        return;
    };
    let mut count = 0usize;
    for entry in entries.filter_map(Result::ok) {
        if count >= max_items {
            break;
        }
        let formula_dir = entry.path();
        if !formula_dir.is_dir() {
            continue;
        }
        let formula = formula_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        if formula.is_empty() {
            continue;
        }
        progress(&formula_dir, items.len());
        let version = fs::read_dir(&formula_dir)
            .ok()
            .and_then(|mut it| it.find_map(|e| e.ok()))
            .and_then(|e| e.file_name().into_string().ok())
            .unwrap_or_else(|| "installed".to_string());

        let spec = format!("brew:{}", formula);
        let location = ItemLocation::new(
            formula_dir.to_string_lossy().to_string(),
            "Homebrew Cellar",
            version.clone(),
        );
        if add_item(
            items,
            seen,
            spec.clone(),
            DiscoveredItem {
                kind: DiscoveredKind::HomebrewPackage,
                name: formula,
                version,
                source_label: "Homebrew Cellar".to_string(),
                location_path: formula_dir.to_string_lossy().to_string(),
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
