//! Manifest-only `package.json` dependency discovery and exact-pin version filtering.

use std::fs;
use std::path::Path;

use antibluff_ipc::{DiscoveredItem, DiscoveredKind};
use serde_json::Value;

use crate::discovery::registry::{SeenSpecs, add_item};

/// Manifest-declared dependencies whose version is an exact pin (see
/// [`usable_dep_version`]); installed copies come from the `node_modules` walk instead.
pub(super) fn discover_from_package_json(
    pkg_json: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
) {
    let Ok(txt) = fs::read_to_string(pkg_json) else {
        return;
    };
    let Ok(doc) = serde_json::from_str::<Value>(&txt) else {
        return;
    };
    let pkg_json_path = pkg_json.to_string_lossy();
    for field in ["dependencies", "devDependencies", "optionalDependencies"] {
        let Some(deps) = doc.get(field).and_then(Value::as_object) else {
            continue;
        };
        for (name, ver_val) in deps {
            let Some(raw_ver) = ver_val.as_str() else {
                continue;
            };
            let Some(clean) = usable_dep_version(raw_ver) else {
                continue;
            };
            let spec = format!("npm:{name}@{clean}");
            // A manifest declaration has no install directory, so it contributes no location;
            // if the package is also installed somewhere, that copy owns the item.
            add_item(
                items,
                seen,
                spec.clone(),
                DiscoveredItem {
                    kind: DiscoveredKind::NpmPackage,
                    name: name.clone(),
                    version: clean.to_string(),
                    source_label: "package.json".to_string(),
                    location_path: pkg_json_path.as_ref().to_string(),
                    scan_spec: spec,
                    last_verdict: None,
                    last_risk_score: None,
                    last_scanned_at: None,
                    content_hash: None,
                    findings: Vec::new(),
                    locations: Vec::new(),
                },
                None,
            );
        }
    }
}

/// Resolve a manifest dependency declaration to a concrete version to scan, or `None`.
///
/// A *range* (`^1.2.3`, `~1.2.3`, `>=1.0.0`, `1.2.x`) does not tell us which version is actually
/// resolved on disk. Treating the range floor as an exact version both scans the *wrong* version
/// and produces spurious "version not found" scan failures for floors that were never published
/// (`typescript@5.0.0`, `@babel/core@7.20.0`, ...). So a manifest declaration only yields a
/// standalone scan target when it is an *exact pin*. If the dependency is actually installed, that
/// installed copy owns the item and is scanned at its real resolved version regardless.
pub(super) fn usable_dep_version(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed == "*"
        || trimmed == "latest"
        // Range operators / unions / hyphen ranges are not concrete versions.
        || trimmed.starts_with(['^', '~', '>', '<'])
        || trimmed.contains("||")
        || trimmed.contains(" - ")
        // Aliases, URLs, git/file/workspace specifiers.
        || trimmed.contains(':')
        || trimmed.contains('/')
    {
        return None;
    }
    // Accept an exact pin, optionally written `=1.2.3`.
    let clean = trimmed.trim_start_matches('=');
    if clean.is_empty()
        || !clean.starts_with(|c: char| c.is_ascii_digit())
        // `x`/`*` wildcard components (`1.2.x`, `1.x`) are ranges, not exact versions.
        || clean
            .split('.')
            .any(|part| matches!(part, "x" | "X" | "*"))
    {
        return None;
    }
    Some(clean)
}
