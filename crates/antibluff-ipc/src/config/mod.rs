//! The desktop app's persisted configuration, `~/.antibluff/config.json`.
//!
//! Watched folders, scan options, the scheduled-audit slot, the two Stage-4
//! auditor connections (the Jev questioner and the generative LLM), and the
//! prompt texts the Settings > Prompts page manages live here.

mod auditors;
mod inventory;
#[cfg(test)]
mod prompt_tests;
mod prompts;
mod skills;
#[cfg(test)]
mod tests;

pub use auditors::{JevSettings, LlmSettings};
pub use inventory::InventorySettings;
pub use prompts::{
    JevArrangementSettings, JevQuestionSettings, LlmPromptSettings, ProjectTypeSettings,
    PromptContextSettings, PromptSettings,
};
pub use skills::SkillSettings;

use crate::branding::update_repo_default;
use crate::paths::antibluff_config_path;
use crate::scan::ScanOptionsDto;
use serde::{Deserialize, Serialize};

/// Persisted Desktop App Configuration (`~/.antibluff/config.json`).
///
/// The standalone app has no account, license, or service endpoint: every field here is a
/// fact about this Mac. Older config files load unchanged — their account and license keys
/// are ignored on read.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPersistedConfig {
    /// Folders the discovery pass sweeps for installed packages on every audit.
    pub watched_folders: Vec<String>,
    /// Whether the app installs its CLI shims (`~/.antibluff/bin`) to intercept installs.
    pub cli_shims_enabled: bool,
    /// Whether the extension watcher quarantines new browser extensions for scanning.
    pub browser_ext_guard_enabled: bool,
    /// Pipeline toggles every scan launched from this app runs with.
    pub scan_options: ScanOptionsDto,
    /// Stage-4 auditor settings. The app owns these; no service or environment variable is
    /// consulted. Absent in older config files → disabled, scans run offline-deterministic.
    #[serde(default)]
    pub jev_settings: JevSettings,
    #[serde(default)]
    pub llm_settings: LlmSettings,
    /// Every Stage-4 prompt text in one place: the generative auditor's prompt pair and
    /// request templates, the context prose both auditors read, and the Jev question set.
    /// Absent in older config files → the engine's calibrated defaults, unchanged prompts.
    #[serde(default)]
    pub prompt_settings: PromptSettings,
    /// User-authored detection skills: which folder ids under the skills
    /// directory (`~/.antibluff/skills`) are turned off. Absent in older
    /// config files → every present skill is active; the skills live in
    /// files, the config only records the opt-outs.
    #[serde(default)]
    pub skill_settings: SkillSettings,
    /// Which inventory ecosystems are tracked and scanned. Absent in older
    /// config files → every ecosystem is tracked and scanned.
    #[serde(default)]
    pub inventory_settings: InventorySettings,
    /// When true, the OS service manager starts a daily audit at [`Self::scheduled_audit_minutes`].
    #[serde(default)]
    pub scheduled_audit_enabled: bool,
    /// Local minutes from midnight (00:00 = 0). Default 09:00.
    #[serde(default = "default_scheduled_audit_minutes")]
    pub scheduled_audit_minutes: u16,
    /// Local `YYYY-MM-DD` of the audit slot that last finished. Written by the headless run.
    #[serde(default)]
    pub last_scheduled_audit_day: Option<String>,
    /// The GitHub `owner/repo` whose releases the update check polls
    /// (`https://github.com/{owner}/{repo}`). Defaults to the app's own name
    /// on both halves; edit this field to host the builds elsewhere.
    #[serde(default = "update_repo_default")]
    pub update_repo: String,
    /// Whether the app updates itself: polls GitHub at every open and once a
    /// day, and installs a newer release it finds. Off means no automatic
    /// polls — the Settings card's "Check now" and "Update & restart" still
    /// work. Default on.
    #[serde(default = "default_auto_update_enabled")]
    pub auto_update_enabled: bool,
    /// Local `YYYY-MM-DD` of the last completed update check, written by the
    /// on-open check and the daily audit's headless run. A failed poll leaves
    /// it unset so the next open retries.
    #[serde(default)]
    pub last_update_check_day: Option<String>,
    /// A release newer than the running build, as the last check recorded it —
    /// or `None` once the running version catches up.
    #[serde(default)]
    pub available_update: Option<AvailableUpdate>,
}

/// What the update check records in [`AppPersistedConfig::available_update`]:
/// the release GitHub currently marks latest, reduced to the three things the
/// window shows. The download URL is not stored — the "Update & restart"
/// action re-polls, so a release edited or deleted since never installs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvailableUpdate {
    /// The release's tag with any `v` prefix stripped, e.g. `0.2.0`.
    pub version: String,
    /// The release's browser page, opened by the card's "View release" action.
    pub url: String,
    /// The release's title, shown beside the version as the one-line summary.
    pub notes: String,
}

/// The default audit slot, 09:00 local time.
const fn default_scheduled_audit_minutes() -> u16 {
    9 * 60
}

/// The update mechanism is on until it is switched off.
const fn default_auto_update_enabled() -> bool {
    true
}

impl Default for AppPersistedConfig {
    /// Home folder watched, extension guard on, CLI shims off, audits disabled.
    fn default() -> Self {
        let mut default_folders = Vec::new();
        if let Some(home) = dirs::home_dir() {
            default_folders.push(home.to_string_lossy().into_owned());
        }
        Self {
            watched_folders: default_folders,
            cli_shims_enabled: false,
            browser_ext_guard_enabled: true,
            scan_options: ScanOptionsDto::default(),
            jev_settings: JevSettings::default(),
            llm_settings: LlmSettings::default(),
            prompt_settings: PromptSettings::default(),
            skill_settings: SkillSettings::default(),
            inventory_settings: InventorySettings::default(),
            scheduled_audit_enabled: false,
            scheduled_audit_minutes: default_scheduled_audit_minutes(),
            last_scheduled_audit_day: None,
            update_repo: update_repo_default(),
            auto_update_enabled: default_auto_update_enabled(),
            last_update_check_day: None,
            available_update: None,
        }
    }
}

impl AppPersistedConfig {
    /// Reads `~/.antibluff/config.json`; a missing or unparsable file falls back to defaults.
    #[must_use]
    pub fn load() -> Self {
        let path = antibluff_config_path();
        if let Ok(txt) = std::fs::read_to_string(&path)
            && let Ok(cfg) = serde_json::from_str::<Self>(&txt)
        {
            return cfg.with_current_brand();
        }
        Self::default()
    }

    /// Identifiers a retired brand wrote onto the identifiers of the current
    /// one: an `update_repo` still holding a retired default would keep
    /// polling a repo that no longer receives releases, so it moves to the
    /// current default. A repo the user chose themselves is never touched.
    pub(super) fn with_current_brand(mut self) -> Self {
        if crate::branding::LEGACY_UPDATE_REPOS.contains(&self.update_repo.as_str()) {
            self.update_repo = update_repo_default();
        }
        self
    }

    /// Pretty-prints the whole config back to `~/.antibluff/config.json` in one direct write.
    pub fn save(&self) -> anyhow::Result<()> {
        let path = antibluff_config_path();
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)?;
        Ok(())
    }
}
