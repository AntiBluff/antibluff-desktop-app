//! Saving, applying, counting, and resetting prompt drafts.

use super::super::AntiBluffMainWindow;
use super::catalog::{PromptField, QUESTION_PART_ROWS, catalog_question};
use super::storage::{seed_question_slots, set_override};
use antibluff_ipc::PromptSettings;
use antibluff_llm::jev::questions::QUESTIONS;
use gpui_kit::{Context, Window};

impl AntiBluffMainWindow {
    /// Whether a field's textarea currently holds something other than the
    /// engine's default text (leading and trailing whitespace aside).
    pub(super) fn field_is_customized(&self, key: &str, cx: &Context<Self>) -> bool {
        let Some(field) = self.prompt_fields.iter().find(|f| f.key == key) else {
            return false;
        };
        self.prompt_inputs
            .get(key)
            .is_some_and(|input| input.read(cx).value().trim() != field.default_text.trim())
    }

    /// How much of the prompt set differs from the engine's defaults: the
    /// edited LLM and context fields, plus the questions that were reworded,
    /// renamed, or added.
    pub(crate) fn customized_prompt_count(&self, cx: &Context<Self>) -> usize {
        let fields = self
            .prompt_fields
            .iter()
            .filter(|field| !field.key.starts_with("q:"))
            .filter(|field| self.field_is_customized(&field.key, cx))
            .count();
        let questions = self
            .prompt_questions
            .iter()
            .filter(|slot| self.slot_is_edited(slot, cx))
            .count();
        fields + questions
    }

    /// Write the drafted prompts into the persisted settings — storing only
    /// what differs from the engine's calibrated defaults — then rebuild the
    /// in-process engine so the next scan asks with the new texts.
    pub(crate) fn save_prompt_settings(&mut self, cx: &mut Context<Self>) {
        let fields: &[PromptField] = &self.prompt_fields;
        let mut settings = PromptSettings::default();

        // The LLM and context fields: an override only when the text moved
        // off the default.
        let mut customized = 0usize;
        for field in fields.iter().filter(|f| !f.key.starts_with("q:")) {
            let Some(input) = self.prompt_inputs.get(&field.key) else {
                continue;
            };
            let text = input.read(cx).value().to_string();
            let trimmed = text.trim();
            if trimmed != field.default_text.trim() {
                customized += 1;
                if !trimmed.is_empty() {
                    set_override(&mut settings, &field.key, trimmed.to_string());
                }
            }
        }

        // The question set: arrangement first (order, disabled), then each
        // slot's wording filed under its title. A renamed built-in records
        // the built-in it keeps feeding; a custom question is stored whole —
        // and only when it is complete enough for the engine to send it.
        for slot in &self.prompt_questions {
            let title = slot.title.trim();
            if title.is_empty() {
                continue;
            }
            let is_builtin = catalog_question(&slot.storage).is_some();
            let mut texts = antibluff_ipc::JevQuestionSettings::default();
            let mut text_moved = false;
            for &(part, _, _) in QUESTION_PART_ROWS {
                let key = format!("q:{}:{}", slot.storage, part);
                let text = self
                    .prompt_inputs
                    .get(&key)
                    .map(|input| input.read(cx).value().to_string())
                    .unwrap_or_default();
                let trimmed = text.trim();
                let moved = if is_builtin {
                    // A built-in stores only the parts that moved off the
                    // calibrated default.
                    let default = fields
                        .iter()
                        .find(|f| f.key == key)
                        .map(|f| f.default_text.trim())
                        .unwrap_or_default();
                    trimmed != default
                } else {
                    // A custom question is defined by its texts: blank parts
                    // are simply absent, and the engine skips an incomplete
                    // question rather than send it broken.
                    !trimmed.is_empty()
                };
                if moved && !trimmed.is_empty() {
                    match part {
                        "instructions" => texts.instructions = Some(trimmed.to_string()),
                        "yes" => texts.yes = Some(trimmed.to_string()),
                        "no" => texts.no = Some(trimmed.to_string()),
                        _ => {}
                    }
                    text_moved = true;
                }
            }
            if !is_builtin && texts.instructions.is_none() {
                // An unfinished custom question is not part of the set.
                continue;
            }
            if is_builtin && title != slot.storage {
                // A renamed built-in keeps feeding its original signal.
                texts.maps_to = Some(slot.storage.clone());
            }
            if text_moved || texts.maps_to.is_some() {
                settings.jev_questions.insert(title.to_string(), texts);
            }
            settings.arrangement.order.push(title.to_string());
            if !slot.enabled {
                settings.arrangement.disabled.insert(title.to_string());
            }
            if is_builtin && text_moved || !is_builtin {
                customized += 1;
            }
        }
        // An arrangement that reads as the calibrated set stays out of the
        // config file entirely.
        let default_order: Vec<String> = QUESTIONS.iter().map(|q| q.id.to_string()).collect();
        if settings.arrangement.order == default_order && settings.arrangement.disabled.is_empty() {
            settings.arrangement.order.clear();
        }

        {
            let Ok(mut guard) = self.state.lock() else {
                return;
            };
            guard.config.prompt_settings = settings;
            guard.save_config();
        }
        self.apply_prompt_settings(cx, customized);
    }

    /// Rebuild the engine from the persisted settings on a background thread,
    /// the way Model settings does, with a banner that says what moved.
    fn apply_prompt_settings(&mut self, cx: &mut Context<Self>, customized: usize) {
        let state = self.state.clone();
        std::thread::spawn(move || {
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
            let banner = match antibluff_local::install_runner(
                antibluff_local::EngineSettings::under_home(jev, llm, prompts, skills),
            ) {
                Ok(_) if customized == 0 => {
                    "Audit prompts restored to the engine's calibrated defaults.".to_string()
                }
                Ok(_) => format!("Audit prompts applied. {customized} field(s) customized."),
                Err(err) => format!("Failed to apply audit prompts: {err:#}"),
            };
            if let Ok(mut guard) = state.lock() {
                guard.status_banner = banner;
            }
            crate::state::persist_runtime_async(&state);
        });
        cx.notify();
    }

    /// Put one field's textarea back to the engine's default text. Draft only:
    /// nothing is saved until Save & apply.
    pub(super) fn reset_prompt_field(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(default_text) = self
            .prompt_fields
            .iter()
            .find(|f| f.key == key)
            .map(|f| f.default_text.clone())
        else {
            return;
        };
        let Some(input) = self.prompt_inputs.get(key).cloned() else {
            return;
        };
        input.update(cx, |state, cx| {
            state.set_value(default_text, window, cx);
        });
        cx.notify();
    }

    /// Every field back to the engine's defaults. Draft only.
    pub(super) fn reset_all_prompt_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let keys: Vec<String> = self
            .prompt_fields
            .iter()
            .map(|field| field.key.clone())
            .collect();
        for key in keys {
            self.reset_prompt_field(&key, window, cx);
        }
        // The question arrangement is part of the same reset: the set goes
        // back to the calibrated catalog, and custom questions are removed.
        self.prompt_questions = seed_question_slots(&PromptSettings::default());
        let customs: Vec<String> = self
            .prompt_title_inputs
            .keys()
            .filter(|storage| catalog_question(storage).is_none())
            .cloned()
            .collect();
        for storage in customs {
            self.remove_prompt_question(&storage);
        }
        cx.notify();
    }
}
