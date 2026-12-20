//! Engine configuration derived from the app's persisted settings.

use std::path::PathBuf;

use antibluff_ipc::{JevSettings, LlmSettings, PromptSettings};

/// Everything the runner needs to build a pipeline: where the caches live, which models
/// (if any) run Stage 4, which prompt texts they send, and which detection skills the
/// engine consults. Derived from [`antibluff_ipc::AppPersistedConfig`].
#[derive(Debug, Clone)]
pub struct EngineSettings {
    /// Root for the engine's artifact extracts and its redb caches.
    pub cache_dir: PathBuf,
    /// Stage-4 Jev auditor settings; unconfigured means Stage 4 runs without Jev.
    pub jev: JevSettings,
    /// Stage-4 generative auditor settings; unconfigured means escalations run without it.
    pub llm: LlmSettings,
    /// Prompt-text overrides for both auditors. Empty means the engine's built-in,
    /// measurement-calibrated defaults.
    pub prompts: PromptSettings,
    /// The user-authored detection skills loaded from the app's skills folder,
    /// minus the ids the Settings card disabled. The catalog is engine-bound:
    /// the app only picks the directory and the opt-outs. Empty means the
    /// calibrated no-skills pipeline, byte-identical prompts.
    pub skills: antibluff_skills::SkillCatalog,
}

impl EngineSettings {
    /// The app's default location: everything under `~/.antibluff/engine`, with the
    /// skills loaded from `~/.antibluff/skills` minus the disabled ids.
    pub fn under_home(
        jev: JevSettings,
        llm: LlmSettings,
        prompts: PromptSettings,
        skills: antibluff_ipc::SkillSettings,
    ) -> Self {
        let skills = antibluff_skills::load_skills_dir(
            &antibluff_ipc::antibluff_skills_dir(),
            &skills.disabled,
        );
        for warning in &skills.warnings {
            tracing::warn!("detection skills: {warning}");
        }
        Self {
            cache_dir: antibluff_ipc::antibluff_home_dir().join("engine"),
            jev,
            llm,
            prompts,
            skills,
        }
    }
}
