//! Background actions for the Skills section: toggling opt-outs, writing the
//! example skill, and rebuilding the engine runner.

use super::example::{EXAMPLE_SKILL_ID, EXAMPLE_SKILL_MD, EXAMPLE_SKILL_YAR};
use crate::views::AntiBluffMainWindow;
use gpui_kit::Context;

impl AntiBluffMainWindow {
    /// The card's per-skill switch: an opt-out in `config.json`, saved at once,
    /// then the engine rebuild that makes it live for the next scan.
    pub(crate) fn set_skill_enabled(&mut self, id: String, enabled: bool, cx: &mut Context<Self>) {
        {
            let mut guard = self.state.lock().unwrap_or_else(|err| err.into_inner());
            if enabled {
                guard.config.skill_settings.disabled.remove(&id);
            } else {
                guard.config.skill_settings.disabled.insert(id);
            }
            guard.save_config();
        }
        self.apply_skills_settings(cx);
    }

    /// Write the example skill (only when its folder is absent), then apply so
    /// it is live for the next scan.
    pub(crate) fn create_example_skill(&mut self, cx: &mut Context<Self>) {
        let state = self.state.clone();
        std::thread::spawn(move || {
            let folder = antibluff_ipc::antibluff_skills_dir().join(EXAMPLE_SKILL_ID);
            if folder.join("SKILL.md").exists() {
                if let Ok(mut guard) = state.lock() {
                    guard.status_banner =
                        "The example skill already exists — open the folder to edit it."
                            .to_string();
                }
                return;
            }
            let wrote = std::fs::create_dir_all(folder.join("rules"))
                .and_then(|()| std::fs::write(folder.join("SKILL.md"), EXAMPLE_SKILL_MD))
                .and_then(|()| {
                    std::fs::write(
                        folder.join("rules").join("webhook-lookalike.yar"),
                        EXAMPLE_SKILL_YAR,
                    )
                });
            let banner = match wrote {
                Ok(()) => format!(
                    "Example skill written to {EXAMPLE_SKILL_ID}/ — it is active for the next scan."
                ),
                Err(err) => format!("Could not write the example skill: {err:#}"),
            };
            if let Ok(mut guard) = state.lock() {
                guard.status_banner = banner;
            }
            apply_skills_engine(&state);
        });
        cx.notify();
    }

    /// Re-read the folder and rebuild the engine on a background thread: the
    /// Reload action, and the follow-through of every toggle. The old
    /// pipeline keeps serving running scans until it is dropped.
    pub(crate) fn apply_skills_settings(&mut self, cx: &mut Context<Self>) {
        let state = self.state.clone();
        std::thread::spawn(move || {
            apply_skills_engine(&state);
        });
        // Drop the shield cache so the rail's count re-reads on the next render.
        self.shield_cache = None;
        cx.notify();
    }
}

/// The background half of every skills action: rebuild the engine from the
/// persisted settings, refresh the card's snapshot from the folder, and land a
/// banner that says what the next scan sees.
fn apply_skills_engine(state: &crate::state::SharedAppState) {
    let (jev, llm, prompts, skills) = {
        let Ok(guard) = state.lock() else {
            return;
        };
        (
            guard.config.jev_settings.clone(),
            guard.config.llm_settings.clone(),
            guard.config.prompt_settings.clone(),
            guard.config.skill_settings.clone(),
        )
    };
    let banner = match antibluff_local::install_runner(antibluff_local::EngineSettings::under_home(
        jev, llm, prompts, skills,
    )) {
        Ok(_) => "Detection skills applied.".to_string(),
        Err(err) => format!("Failed to apply detection skills: {err:#}"),
    };
    crate::state::refresh_skills_snapshot(state);
    // The snapshot knows the count the banner should carry.
    let banner = {
        let Ok(guard) = state.lock() else {
            return;
        };
        match &guard.skills_snapshot {
            Some(snapshot) => {
                let active = snapshot
                    .entries
                    .iter()
                    .filter(|entry| !entry.disabled)
                    .count();
                format!("{banner} {active} skill(s) active.")
            }
            None => banner,
        }
    };
    if let Ok(mut guard) = state.lock() {
        guard.status_banner = banner;
    }
    crate::state::persist_runtime_async(state);
}
