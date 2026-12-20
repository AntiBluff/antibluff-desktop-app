//! Local-only bookkeeping that used to talk to the service: safe marks and dock updates.
//! With the engine inside the app there is no remote side to sync with — a safe mark is a
//! fact about this Mac, stored with the app's other state.

use chrono::Utc;

use antibluff_ipc::{
    APP_NAME, FindingDto, SafeMark, ScanJobResponseDto, remove_safe_mark, upsert_safe_mark,
    verdict_from_findings,
};

use super::persist::persist_runtime;
use super::runtime::SharedAppState;

/// No-op on macOS: the dock tile is repainted on the main thread by the app-level foreground poll.
#[cfg(target_os = "macos")]
pub(crate) fn update_os_dock_from_bg(_progress_pct: Option<u8>, _status_badge: Option<&str>) {
    // On macOS, NSDockTile updates are synced on the main thread inside the app-level poll loop.
}

/// Push progress and a badge to the OS dock straight from a background thread.
#[cfg(not(target_os = "macos"))]
pub(crate) fn update_os_dock_from_bg(progress_pct: Option<u8>, status_badge: Option<&str>) {
    crate::tray_and_dock::update_os_dock_progress(progress_pct, status_badge);
}

/// Write a local safe mark and update the inventory row. The verdict from the scan that
/// produced the content hash stays the source of truth — the mark remembers it so an
/// undo can put it back — and the mark just says "I have looked at this and accept it
/// on this Mac".
pub fn mark_item_safe(state: SharedAppState, scan_spec: String) {
    {
        let Ok(mut guard) = state.lock() else {
            return;
        };
        let Some(item) = guard
            .discovered_items
            .iter_mut()
            .find(|item| item.scan_spec == scan_spec)
        else {
            return;
        };
        let Some(hash) = item.content_hash.clone().filter(|hash| !hash.is_empty()) else {
            guard.status_banner = format!(
                "Scan {} again before marking it safe. {APP_NAME} needs the package hash.",
                item.name
            );
            return;
        };
        // What the scan said before the mark overrides it. A re-mark of an item that
        // is already marked safe keeps no verdict of its own to remember.
        let prior_verdict = match item.last_verdict.as_deref() {
            Some("MARKED_SAFE") | None => None,
            Some(verdict) => Some(verdict.to_string()),
        };
        let prior_risk_score = prior_verdict
            .is_some()
            .then_some(item.last_risk_score)
            .flatten();
        let mark = SafeMark {
            content_hash: hash,
            ecosystem: item.kind.ecosystem_name().to_string(),
            name: item.name.clone(),
            version: item.version.clone(),
            marked_at: Utc::now(),
            prior_verdict,
            prior_risk_score,
        };
        if let Err(err) = upsert_safe_mark(&mark) {
            guard.status_banner = format!("Failed to save the safe mark on this Mac: {err}");
            return;
        }
        // Bound before the records sync: `item` borrows the guard, and the sync needs
        // the guard mutably right after.
        let item_label = format!("{} {}", item.name, item.version);
        item.last_verdict = Some("MARKED_SAFE".to_string());
        item.last_risk_score = Some(0);
        crate::scan_runtime::sync_item_records(&mut guard);
        guard.status_banner = format!("Marked {item_label} safe on this Mac");
    }
    persist_runtime(&state);
}

/// Remove this Mac's safe mark for the item and put its pre-mark verdict back: the
/// value the mark remembered when it was written, or — for marks older than the undo
/// feature — a band derived from the findings the scan left behind. The next scan
/// recomputes the engine's exact verdict either way.
///
/// Returns the restored verdict, or `None` when there was nothing to undo.
pub fn unmark_item_safe(state: SharedAppState, scan_spec: String) -> Option<String> {
    let restored = {
        let Ok(mut guard) = state.lock() else {
            return None;
        };
        let item = guard
            .discovered_items
            .iter_mut()
            .find(|item| item.scan_spec == scan_spec)?;
        let removed = match item.content_hash.as_deref().filter(|hash| !hash.is_empty()) {
            Some(hash) => match remove_safe_mark(hash) {
                Ok(removed) => removed,
                Err(err) => {
                    guard.status_banner =
                        format!("Failed to remove the safe mark on this Mac: {err}");
                    return None;
                }
            },
            // No hash means no mark to remove, but a verdict left over from one
            // still wants restoring below.
            None => None,
        };
        // No mark in the store and no verdict overridden by one: nothing to undo.
        if removed.is_none() && item.last_verdict.as_deref() != Some("MARKED_SAFE") {
            return None;
        }
        let (verdict, score) = match removed.as_ref().and_then(|mark| mark.prior_verdict.clone()) {
            // The mark remembered what the scan said before it was overridden.
            Some(prior) => (
                prior,
                removed
                    .as_ref()
                    .and_then(|mark| mark.prior_risk_score)
                    .unwrap_or(0),
            ),
            // Older marks stored no verdict; the retained findings pick the band.
            None => verdict_from_findings(&item.findings),
        };
        // Bound before the records sync: `item` borrows the guard, and the sync needs
        // the guard mutably right after.
        let item_label = format!("{} {}", item.name, item.version);
        item.last_verdict = Some(verdict.clone());
        item.last_risk_score = Some(score);
        crate::scan_runtime::sync_item_records(&mut guard);
        guard.status_banner =
            format!("Removed the safe mark for {item_label}. A scan will confirm the verdict.");
        Some(verdict)
    };
    if restored.is_some() {
        persist_runtime(&state);
    }
    restored
}

/// Every finding from every report of a finished job.
pub fn collect_all_findings(job: &ScanJobResponseDto) -> Vec<FindingDto> {
    job.reports
        .iter()
        .flat_map(|report| report.findings.iter())
        .cloned()
        .collect()
}

/// Flips the CLI-shim guard: installs or removes the shims, saves the config,
/// and reports the outcome through the status banner. Callable from both the
/// window UI and the menu-bar tray even when no window is open.
pub fn toggle_cli_shims(state: &SharedAppState) {
    let mut guard = state.lock().unwrap_or_else(|err| err.into_inner());
    let new_val = !guard.config.cli_shims_enabled;
    if new_val {
        match crate::shim_installer::install_cli_shims() {
            Ok(msg) => {
                guard.config.cli_shims_enabled = true;
                guard.status_banner = msg;
            }
            Err(e) => {
                guard.status_banner = format!("Failed to install CLI shims: {e}");
            }
        }
    } else {
        match crate::shim_installer::uninstall_cli_shims() {
            Ok(msg) => {
                guard.config.cli_shims_enabled = false;
                guard.status_banner = msg;
            }
            Err(e) => {
                guard.status_banner = format!("Failed to remove CLI shims: {e}");
            }
        }
    }
    guard.save_config();
}
