//! Real-time browser-extension guard: watches Chrome/Brave/Edge/Chromium
//! extension directories, moves a newly installed extension into quarantine
//! while the in-app engine scans it, then restores or keeps it by verdict.

use crate::{
    discovery::candidate_browser_extension_dirs,
    state::{SharedAppState, checkpoint_session, run_persisted_session_with},
};
use antibluff_ipc::{PersistedQuarantine, PersistedScanSession, antibluff_quarantine_dir};
use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Put an extension back, or leave it in quarantine, after its scan finishes.
pub fn settle_quarantine(hold: &PersistedQuarantine, allow: bool) {
    let quarantine_path = PathBuf::from(&hold.quarantine_path);
    let original_dir = PathBuf::from(&hold.original_dir);
    if allow {
        if hold.moved_to_quarantine {
            let _ = fs::rename(&quarantine_path, &original_dir);
        }
    } else if !hold.moved_to_quarantine {
        let _ = fs::rename(&original_dir, &quarantine_path);
    }
}

/// Watch browser extension directories (Chrome, Brave, Edge, Chromium) in real time.
/// When a new extension version folder or `.crx`/`.xpi` is installed, holds it in
/// `~/.antibluff/quarantine`, scans it with the in-app engine, and only restores
/// it to the browser directory if `allow_installation` is true.
pub fn start_browser_extension_watcher(state: SharedAppState) {
    std::thread::spawn(move || {
        let (tx, rx) = channel();
        let Ok(mut watcher) = RecommendedWatcher::new(tx, Config::default()) else {
            return;
        };

        let mut watched_any = false;
        for (_, ext_dir) in candidate_browser_extension_dirs() {
            if ext_dir.exists() && watcher.watch(&ext_dir, RecursiveMode::Recursive).is_ok() {
                watched_any = true;
            }
        }
        if !watched_any {
            return;
        }

        // Folders already quarantined once, so the burst of Create events one install
        // fires (the directory, then manifest.json inside it) is handled exactly once.
        // Entries are deliberately kept for the watcher's lifetime: restoring a folder
        // back into the watched directory fires another Create event, and re-handling
        // it would quarantine-then-restore the same extension forever. A later install
        // of the *same version* lands on the same path and is skipped; a new version
        // gets a new folder name and is handled normally.
        let mut recently_handled: HashSet<PathBuf> = HashSet::new();

        while let Ok(Ok(event)) = rx.recv() {
            if !matches!(event.kind, EventKind::Create(_)) {
                continue;
            }

            let guard_enabled = state
                .lock()
                .map(|g| g.config.browser_ext_guard_enabled)
                .unwrap_or(false);
            if !guard_enabled {
                continue;
            }

            for path in event.paths {
                let manifest_dir =
                    if path.file_name().and_then(|n| n.to_str()) == Some("manifest.json") {
                        path.parent().map(|p| p.to_path_buf())
                    } else if path.is_dir() && path.join("manifest.json").exists() {
                        Some(path.clone())
                    } else {
                        None
                    };

                let Some(target_dir) = manifest_dir else {
                    continue;
                };
                if recently_handled.contains(&target_dir) {
                    continue;
                }
                recently_handled.insert(target_dir.clone());

                // Hold extension in ~/.antibluff/quarantine while the in-app engine scans it
                let ts = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or(Duration::from_secs(0))
                    .as_secs();
                let folder_name = target_dir
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("ext");
                let quarantine_path =
                    antibluff_quarantine_dir().join(format!("ext_{}_{}", folder_name, ts));

                let moved_to_quarantine = fs::rename(&target_dir, &quarantine_path).is_ok();
                let state_clone = state.clone();
                let original_dir = target_dir.clone();
                std::thread::spawn(move || {
                    let original = original_dir.to_string_lossy().to_string();
                    let quarantined = quarantine_path.to_string_lossy().to_string();
                    let scan_target = if moved_to_quarantine {
                        quarantined.clone()
                    } else {
                        original
                    };
                    let session = PersistedScanSession::enqueue(
                        vec![vec![scan_target]],
                        "ext_watch".to_string(),
                        Some(PersistedQuarantine {
                            quarantine_path: quarantined,
                            original_dir: original_dir.to_string_lossy().to_string(),
                            moved_to_quarantine,
                        }),
                    );
                    checkpoint_session(&state_clone, &session);
                    let _ = run_persisted_session_with(&state_clone, session, |_| {});
                });
            }
        }
    });
}
