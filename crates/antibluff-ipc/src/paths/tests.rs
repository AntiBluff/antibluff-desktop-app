use super::migrate::migrate_legacy_home;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// A fresh temp base unique to this test run.
fn scratch(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "antibluff-paths-{label}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

#[test]
fn a_missing_destination_takes_the_whole_legacy_folder() {
    let base = scratch("rename");
    fs::create_dir_all(base.join(".slayzero/engine")).unwrap();
    fs::write(base.join(".slayzero/config.json"), b"settings").unwrap();
    fs::write(base.join(".slayzero/engine/report-cache.redb"), b"cache").unwrap();

    migrate_legacy_home(&base);

    assert_eq!(
        fs::read(base.join(".antibluff/config.json")).unwrap(),
        b"settings"
    );
    assert_eq!(
        fs::read(base.join(".antibluff/engine/report-cache.redb")).unwrap(),
        b"cache"
    );
    assert!(!base.join(".slayzero").exists());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn an_existing_destination_is_backfilled_without_clobbering() {
    let base = scratch("merge");
    fs::create_dir_all(base.join(".slayzero/engine")).unwrap();
    fs::create_dir_all(base.join(".antibluff")).unwrap();
    fs::write(base.join(".slayzero/state.json"), b"full history").unwrap();
    fs::write(base.join(".slayzero/usage.db"), b"ledger").unwrap();
    fs::write(base.join(".slayzero/engine/cache.redb"), b"cache").unwrap();
    // Written by an early run of the current brand: must win over the
    // legacy file of the same name.
    fs::write(base.join(".antibluff/state.json"), b"new defaults").unwrap();

    migrate_legacy_home(&base);

    assert_eq!(
        fs::read(base.join(".antibluff/usage.db")).unwrap(),
        b"ledger"
    );
    assert_eq!(
        fs::read(base.join(".antibluff/engine/cache.redb")).unwrap(),
        b"cache"
    );
    assert_eq!(
        fs::read(base.join(".antibluff/state.json")).unwrap(),
        b"new defaults"
    );
    // The collision stayed behind rather than being clobbered or deleted.
    assert_eq!(
        fs::read(base.join(".slayzero/state.json")).unwrap(),
        b"full history"
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn no_legacy_folder_leaves_the_current_home_alone() {
    let base = scratch("noop");
    fs::create_dir_all(base.join(".antibluff")).unwrap();
    fs::write(base.join(".antibluff/config.json"), b"current").unwrap();

    migrate_legacy_home(&base);

    assert_eq!(
        fs::read(base.join(".antibluff/config.json")).unwrap(),
        b"current"
    );
    assert!(!base.join(".slayzero").exists());
    assert!(!base.join(".haltzero").exists());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn the_oldest_retired_home_still_migrates() {
    // `~/.haltzero` stayed in the legacy list when Slayzero retired, so a
    // machine that skipped every brand since then still lands its data in
    // the current home.
    let base = scratch("oldest");
    fs::create_dir_all(base.join(".haltzero/engine")).unwrap();
    fs::write(base.join(".haltzero/config.json"), b"settings").unwrap();

    migrate_legacy_home(&base);

    assert_eq!(
        fs::read(base.join(".antibluff/config.json")).unwrap(),
        b"settings"
    );
    assert!(!base.join(".haltzero").exists());
    let _ = fs::remove_dir_all(&base);
}
