//! Single source of truth for the app's name and the identifiers derived
//! from it: rename the app by editing the two constants below and the whole
//! app follows — window title, tray menu, status banners, CLI output, the
//! `~/.<slug>` storage directory, OS scheduled-task names, shell RC
//! markers, and env-var names.
//!
//! The one thing this module cannot drive is the built binary and crate
//! names (`antibluff-app`, `antibluff-shim`, `antibluff-ipc`, …): Cargo reads
//! those from the `Cargo.toml` `name`/`[[bin]]` fields, which cannot be
//! derived from a constant at compile time. Keep them in step with
//! [`APP_NAME_SLUG`] when renaming; every lookup of the shim binary in
//! this workspace derives from the slug, so it follows once the built
//! name matches.
//!
//! Names from before the current brand ("Protect", "PackAV", "Haltzero",
//! "Slayzero") are frozen historical literals kept for migrating old
//! persisted banners, RC markers, and the retired `~/.haltzero` and
//! `~/.slayzero` data directories — they are intentionally not derived
//! from these constants.

/// The user-facing product name: window title, tray labels, banner prose,
/// CLI output, and OS job descriptions.
pub const APP_NAME: &str = "AntiBluff";

/// Lowercase slug for machine-facing identifiers: the `~/.<slug>` storage
/// directory, launchd/systemd/Windows job names, temp-file prefixes, and
/// env-var names.
pub const APP_NAME_SLUG: &str = "antibluff";

/// The stylized wordmark shown in the sidebar: the display name, uppercased.
pub fn app_wordmark() -> String {
    APP_NAME.to_ascii_uppercase()
}

/// The per-user storage directory under the home folder (`~/.<slug>`):
/// config, state, databases, shims, quarantine, and engine cache.
pub fn home_dir_name() -> String {
    format!(".{APP_NAME_SLUG}")
}

/// The segment under the home directory that holds the user-authored
/// detection skills (`~/.<slug>/skills`): one folder per skill, loaded by
/// the engine's `antibluff-skills` crate. Derived like every other path —
/// rename the app once and this follows.
pub fn skills_dir_name() -> &'static str {
    "skills"
}

/// An env-var name under the app's prefix, e.g. `env_var("BYPASS")` →
/// `ANTIBLUFF_BYPASS`.
pub fn env_var(suffix: &str) -> String {
    format!("{}_{}", APP_NAME_SLUG.to_ascii_uppercase(), suffix)
}

/// launchd job label for the daily audit, which also names its plist file.
pub fn launchd_audit_label() -> String {
    format!("com.{APP_NAME_SLUG}.audit")
}

/// Base systemd unit name shared by the daily audit's service and timer.
pub fn systemd_audit_unit() -> String {
    format!("{APP_NAME_SLUG}-audit")
}

/// Windows Task Scheduler task name for the daily audit.
pub fn windows_audit_task() -> String {
    format!("{APP_NAME}\\DailyAudit")
}

/// Tag appended to the shell RC `PATH` export so later runs can find and
/// replace that exact line.
pub fn rc_marker() -> String {
    format!("# {APP_NAME_SLUG}-cli-shims")
}

/// The GitHub `owner/repo` the update check polls for releases
/// (`https://github.com/{owner}/{repo}`), by default the app's own name on
/// both halves. Held in `config.json` (`update_repo`), so the builds can move
/// to another account without a rebuild.
pub fn update_repo_default() -> String {
    "AntiBluff/antibluff-desktop-app".to_string()
}

/// The CLI shim binary's file name (Windows callers append `.exe`).
pub fn shim_binary_name() -> String {
    format!("{APP_NAME_SLUG}-shim")
}

/// Home-directory names used by releases before the current brand, oldest
/// first. Frozen history: a rename appends the name it retired, and
/// [`migrate_legacy_home_dir`](crate::migrate_legacy_home_dir) carries any
/// data found under them into the current home directory.
pub const LEGACY_HOME_DIR_NAMES: &[&str] = &[".haltzero", ".slayzero"];

/// `update_repo` values written by releases before the current brand, when
/// the default was the app's own then-name on both halves. Frozen history:
/// a rename appends the default it retired, and
/// [`AppPersistedConfig::load`](crate::AppPersistedConfig::load) moves a
/// config still holding one onto the current default — a repo the user
/// chose themselves is a choice, not history, and survives a rename.
pub const LEGACY_UPDATE_REPOS: &[&str] = &["slayzero/slayzero", "antibluff/antibluff"];

/// Idle banner: the shield is standing watch.
pub fn banner_shield_active() -> String {
    format!("{APP_NAME} shield active")
}

/// Idle banner: signed out and waiting for a sign-in.
pub fn banner_signed_out() -> String {
    format!("Welcome to {APP_NAME} — sign in")
}
