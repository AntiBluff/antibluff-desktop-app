//! Browser-extension discovery for Chrome, Brave, Edge, and Chromium.

use std::fs;
use std::path::{Path, PathBuf};

use antibluff_ipc::{DiscoveredItem, DiscoveredKind, ItemLocation};
use serde_json::Value;

use super::registry::{SeenSpecs, add_item};

/// Extension roots per browser, as `(label, root)`.
pub(crate) fn candidate_browser_extension_dirs() -> Vec<(String, PathBuf)> {
    let mut dirs = Vec::new();
    let Some(home) = dirs::home_dir() else {
        return dirs;
    };

    #[cfg(target_os = "macos")]
    {
        let app_support = home.join("Library/Application Support");
        dirs.push((
            "Chrome".to_string(),
            app_support.join("Google/Chrome/Default/Extensions"),
        ));
        dirs.push((
            "Brave".to_string(),
            app_support.join("BraveSoftware/Brave-Browser/Default/Extensions"),
        ));
        dirs.push((
            "Edge".to_string(),
            app_support.join("Microsoft Edge/Default/Extensions"),
        ));
    }

    #[cfg(target_os = "linux")]
    {
        let cfg = home.join(".config");
        dirs.push((
            "Chrome".to_string(),
            cfg.join("google-chrome/Default/Extensions"),
        ));
        dirs.push((
            "Brave".to_string(),
            cfg.join("BraveSoftware/Brave-Browser/Default/Extensions"),
        ));
        dirs.push((
            "Chromium".to_string(),
            cfg.join("chromium/Default/Extensions"),
        ));
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(local_appdata) = dirs::data_local_dir() {
            dirs.push((
                "Chrome".to_string(),
                local_appdata.join("Google\\Chrome\\User Data\\Default\\Extensions"),
            ));
            dirs.push((
                "Edge".to_string(),
                local_appdata.join("Microsoft\\Edge\\User Data\\Default\\Extensions"),
            ));
            dirs.push((
                "Brave".to_string(),
                local_appdata.join("BraveSoftware\\Brave-Browser\\User Data\\Default\\Extensions"),
            ));
        }
    }

    dirs
}

/// One item per installed extension version under one browser's `Extensions/` root. The
/// dedup key is `<id>:<version>` while the scan spec is the Web Store id (`ext:<id>`), and
/// `__MSG_*` placeholder names resolve through the extension's `_locales` messages.
pub(super) fn discover_browser_extensions_in_dir(
    browser_label: &str,
    ext_root: &Path,
    items: &mut Vec<DiscoveredItem>,
    seen: &mut SeenSpecs,
    progress: &mut dyn FnMut(&Path, usize),
) {
    let Ok(ext_entries) = fs::read_dir(ext_root) else {
        return;
    };

    for ext_entry in ext_entries.filter_map(Result::ok).take(40) {
        let ext_id_path = ext_entry.path();
        if !ext_id_path.is_dir() {
            continue;
        }
        let ext_id = ext_id_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        if ext_id.is_empty() || ext_id == "Temp" {
            continue;
        }
        progress(&ext_id_path, items.len());

        let Ok(ver_entries) = fs::read_dir(&ext_id_path) else {
            continue;
        };
        for ver_entry in ver_entries.filter_map(Result::ok) {
            let ver_path = ver_entry.path();
            let manifest_path = ver_path.join("manifest.json");
            if !manifest_path.is_file() {
                continue;
            }
            let Ok(txt) = fs::read_to_string(&manifest_path) else {
                continue;
            };
            let Ok(doc) = serde_json::from_str::<Value>(&txt) else {
                continue;
            };

            let raw_name = doc.get("name").and_then(|v| v.as_str()).unwrap_or(&ext_id);
            let resolved_name = if raw_name.starts_with("__MSG_") {
                resolve_ext_locale_name(&ver_path, raw_name).unwrap_or_else(|| ext_id.clone())
            } else {
                raw_name.to_string()
            };
            let version = doc
                .get("version")
                .and_then(|v| v.as_str())
                .unwrap_or("1.0")
                .to_string();

            let key = format!("ext:{}:{}", ext_id, version);
            let source_label = format!("{} Extension", browser_label);
            let location = ItemLocation::new(
                ver_path.to_string_lossy().to_string(),
                source_label.clone(),
                version.clone(),
            );
            add_item(
                items,
                seen,
                key,
                DiscoveredItem {
                    kind: DiscoveredKind::BrowserExtension,
                    name: format!("{} ({})", resolved_name, &ext_id[..ext_id.len().min(8)]),
                    version,
                    source_label,
                    location_path: ver_path.to_string_lossy().to_string(),
                    // Can scan either via Chrome Web Store ID or local unpacked folder upload
                    scan_spec: format!("ext:{}", ext_id),
                    last_verdict: None,
                    last_risk_score: None,
                    last_scanned_at: None,
                    content_hash: None,
                    findings: Vec::new(),
                    locations: Vec::new(),
                },
                Some(location),
            );
        }
    }
}

/// Looks a `__MSG_key__` placeholder up in the extension's `_locales/{en,en_US,en_GB}`
/// messages, case-insensitively.
fn resolve_ext_locale_name(ver_dir: &Path, msg_placeholder: &str) -> Option<String> {
    let key = msg_placeholder.strip_prefix("__MSG_")?.strip_suffix("__")?;
    for locale in ["en", "en_US", "en_GB"] {
        let msg_file = ver_dir.join("_locales").join(locale).join("messages.json");
        if let Ok(txt) = fs::read_to_string(&msg_file)
            && let Ok(doc) = serde_json::from_str::<Value>(&txt)
            && let Some(obj) = doc.as_object()
        {
            for (k, v) in obj {
                if k.eq_ignore_ascii_case(key)
                    && let Some(message) = v.get("message").and_then(|s| s.as_str())
                {
                    return Some(message.to_string());
                }
            }
        }
    }
    None
}
