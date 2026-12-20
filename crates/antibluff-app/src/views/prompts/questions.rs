//! Draft management for the Jev question set: rename, toggle, reorder, add, remove.

use super::super::AntiBluffMainWindow;
use super::catalog::{PromptQuestionSlot, QUESTION_PART_ROWS, catalog_question};
use super::diff::{diff_stats, word_segments};
use antibluff_llm::jev::questions::QUESTIONS;
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::{AppContext as _, Context, Window};

impl AntiBluffMainWindow {
    /// Rename the question filed under `storage` — its title on the wire. The
    /// editors never move; a blank, duplicate, or built-in-claiming title is
    /// ignored (the built-in id itself is allowed only for the question that
    /// came from it).
    fn set_prompt_question_title(&mut self, storage: &str, value: &str) {
        let title = value.trim();
        if title.is_empty() || title == storage {
            return;
        }
        // A title claiming another built-in's id would silently rewire the
        // engine's resolution; a title already in use collides on the wire.
        let storage_is_that_builtin = catalog_question(storage).is_some_and(|q| q.id == title);
        if catalog_question(title).is_some() && !storage_is_that_builtin {
            return;
        }
        if self
            .prompt_questions
            .iter()
            .any(|slot| slot.title == title && slot.storage != storage)
        {
            return;
        }
        if let Some(slot) = self
            .prompt_questions
            .iter_mut()
            .find(|slot| slot.storage == storage)
        {
            slot.title = title.to_string();
        }
    }

    /// Create the one-line title editor for a question, on demand, keeping it
    /// for the session.
    pub(super) fn ensure_prompt_title_input(
        &mut self,
        storage: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.prompt_title_inputs.contains_key(storage) {
            return;
        }
        let title = self
            .prompt_questions
            .iter()
            .find(|slot| slot.storage == storage)
            .map(|slot| slot.title.clone())
            .unwrap_or_default();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(title));
        let storage = storage.to_string();
        let sub = cx.subscribe_in(&input, window, {
            let storage = storage.clone();
            move |this, input, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = input.read(cx).value().to_string();
                    this.set_prompt_question_title(&storage, &value);
                    cx.notify();
                }
            }
        });
        self._subscriptions.push(sub);
        self.prompt_title_inputs.insert(storage, input);
    }

    /// Send this question or not.
    pub(super) fn set_prompt_question_enabled(&mut self, storage: &str, enabled: bool) {
        if let Some(slot) = self
            .prompt_questions
            .iter_mut()
            .find(|slot| slot.storage == storage)
        {
            slot.enabled = enabled;
        }
    }

    /// Move the question at `idx` earlier (delta -1) or later (delta 1).
    pub(super) fn move_prompt_question(&mut self, idx: usize, delta: isize) {
        let Some(target) = idx
            .checked_add_signed(delta)
            .filter(|t| *t < self.prompt_questions.len())
        else {
            return;
        };
        self.prompt_questions.swap(idx, target);
    }

    /// Remove a question from the drafted set. A built-in keeps its editors so
    /// Restore removed brings them back untouched; a custom question is gone
    /// for good, so its editors go with it.
    pub(super) fn remove_prompt_question(&mut self, storage: &str) {
        let is_builtin = catalog_question(storage).is_some();
        self.prompt_questions.retain(|slot| slot.storage != storage);
        self.prompt_open.remove(&format!("q:{storage}"));
        self.prompt_title_inputs.remove(storage);
        if !is_builtin {
            for (part, _, _) in QUESTION_PART_ROWS {
                self.prompt_inputs.remove(&format!("q:{storage}:{part}"));
            }
        }
    }

    /// Add every removed built-in question back, at the end of the set.
    pub(super) fn restore_removed_prompt_questions(&mut self) {
        let present: std::collections::BTreeSet<String> = self
            .prompt_questions
            .iter()
            .map(|s| s.storage.clone())
            .collect();
        for question in QUESTIONS {
            if !present.contains(question.id) {
                self.prompt_questions.push(PromptQuestionSlot {
                    title: question.id.to_string(),
                    storage: question.id.to_string(),
                    enabled: true,
                });
            }
        }
    }

    /// Add a fresh custom question, opened with its editors ready. A custom
    /// question needs instructions and both criteria before it is sent —
    /// Save & apply keeps an unfinished one out of the config.
    pub(super) fn add_prompt_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A key that collides with neither a built-in id nor an existing
        // editor's.
        let mut counter = 0;
        let key = loop {
            counter += 1;
            let candidate = format!("custom_question_{counter}");
            let taken = catalog_question(&candidate).is_some()
                || self
                    .prompt_inputs
                    .contains_key(&format!("q:{candidate}:instructions"))
                || self.prompt_questions.iter().any(|s| s.title == candidate);
            if !taken {
                break candidate;
            }
        };
        for &(part, min_rows, max_rows) in QUESTION_PART_ROWS {
            let state = cx.new(|cx| {
                TextareaState::new(window, cx)
                    .default_value(String::new())
                    .auto_grow(min_rows, max_rows)
            });
            self.prompt_inputs.insert(format!("q:{key}:{part}"), state);
        }
        self.prompt_questions.push(PromptQuestionSlot {
            title: key.clone(),
            storage: key.clone(),
            enabled: true,
        });
        self.ensure_prompt_title_input(&key, window, cx);
        self.prompt_open.insert(format!("q:{key}"));
        cx.notify();
    }

    /// Whether a slot's wording differs from the calibrated original — always
    /// true for a custom question, which exists only because someone added it.
    pub(super) fn slot_is_edited(&self, slot: &PromptQuestionSlot, cx: &Context<Self>) -> bool {
        if catalog_question(&slot.storage).is_none() {
            return true;
        }
        QUESTION_PART_ROWS.iter().any(|(part, _, _)| {
            self.field_is_customized(&format!("q:{}:{}", slot.storage, part), cx)
        })
    }

    /// The summed word-level difference of a built-in question's three fields.
    pub(super) fn slot_diff_stats(
        &self,
        slot: &PromptQuestionSlot,
        cx: &Context<Self>,
    ) -> (usize, usize) {
        let mut added = 0;
        let mut removed = 0;
        for (part, _, _) in QUESTION_PART_ROWS {
            let key = format!("q:{}:{}", slot.storage, part);
            let Some(field) = self.prompt_fields.iter().find(|f| f.key == key) else {
                continue;
            };
            let Some(input) = self.prompt_inputs.get(&key) else {
                continue;
            };
            let current = input.read(cx).value().to_string();
            if current.trim() != field.default_text.trim() {
                let (a, r) = diff_stats(&word_segments(&field.default_text, &current));
                added += a;
                removed += r;
            }
        }
        (added, removed)
    }
}
