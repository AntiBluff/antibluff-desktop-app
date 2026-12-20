//! One-time migration from retired brand home directories into `~/.antibluff`.

use crate::branding::{LEGACY_HOME_DIR_NAMES, home_dir_name};
use std::fs;
use std::path::Path;

/// One-time move of the data a retired brand left behind (e.g. `~/.haltzero`)
/// into the current home directory, so past scans, verdicts, the usage ledger,
/// safe marks, and settings survive a rename.
///
/// * destination missing → the whole legacy folder is renamed in one atomic step;
/// * destination present (an early run may already have written defaults) →
///   only the entries it lacks are moved in; colliding entries stay behind in
///   the legacy folder, which is never deleted.
///
/// Best-effort like every other path helper here: a failure surfaces later
/// through whichever read actually needed the file.
pub fn migrate_legacy_home_dir() {
    let Some(base) = dirs::home_dir() else {
        return;
    };
    migrate_legacy_home(&base);
}

/// [`migrate_legacy_home_dir`] against an explicit base directory, so tests
/// can drive it with a throwaway folder instead of the real home.
pub(super) fn migrate_legacy_home(base: &Path) {
    let new = base.join(home_dir_name());
    for legacy in LEGACY_HOME_DIR_NAMES {
        let old = base.join(legacy);
        if !old.is_dir() {
            continue;
        }
        if !new.exists() && fs::rename(&old, &new).is_ok() {
            return;
        }
        // The current home already exists: backfill only what it lacks,
        // never clobbering what is already there.
        if let Ok(entries) = fs::read_dir(&old) {
            for entry in entries.flatten() {
                let target = new.join(entry.file_name());
                if !target.exists() {
                    let _ = fs::rename(entry.path(), &target);
                }
            }
        }
        // Drop the legacy shell only when every entry moved.
        if fs::read_dir(&old).is_ok_and(|mut entries| entries.next().is_none()) {
            let _ = fs::remove_dir(&old);
        }
    }
}
