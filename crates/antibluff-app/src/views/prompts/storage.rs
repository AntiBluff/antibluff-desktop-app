//! Reading and writing prompt overrides against persisted `PromptSettings`.

use super::catalog::{PromptQuestionSlot, catalog_question, split_question_key};
use antibluff_ipc::PromptSettings;
use antibluff_llm::jev::questions::QUESTIONS;

/// The stored override for a field key, if the config holds one.
pub(crate) fn stored_text(settings: &PromptSettings, key: &str) -> Option<String> {
    if let Some(value) = key.strip_prefix("llm:") {
        let llm = &settings.llm;
        return match value {
            "system" => llm.system_prompt.clone(),
            "header" => llm.user_header_template.clone(),
            "slice" => llm.slice_template.clone(),
            "context_block" => llm.context_block_template.clone(),
            _ => None,
        };
    }
    if let Some(key) = key.strip_prefix("trust:") {
        return settings.context.trust_models.get(key).cloned();
    }
    if let Some(value) = key.strip_prefix("type:") {
        let (kind, part) = value.split_once(':')?;
        let entry = settings.context.project_types.get(kind)?;
        return match part {
            "label" => entry.label.clone(),
            "work" => entry.expected_work.clone(),
            _ => None,
        };
    }
    if key.starts_with("q:") {
        // Question wording is stored under the slot's title, not its storage.
        let (storage, part) = split_question_key(key);
        return stored_question_text(
            settings,
            &question_slots_for_lookup(settings),
            storage,
            part,
        );
    }
    None
}

/// Question slots reconstructed from settings alone, for `stored_text` lookups
/// before the window state exists.
fn question_slots_for_lookup(settings: &PromptSettings) -> Vec<PromptQuestionSlot> {
    seed_question_slots(settings)
}

/// One question's stored wording: filed under its title, with the storage
/// saying which slot it belongs to.
pub(crate) fn stored_question_text(
    settings: &PromptSettings,
    slots: &[PromptQuestionSlot],
    storage: &str,
    part: &str,
) -> Option<String> {
    let title = slots
        .iter()
        .find(|slot| slot.storage == storage)
        .map(|slot| slot.title.as_str())
        .unwrap_or(storage);
    let entry = settings.jev_questions.get(title)?;
    let value = match part {
        "instructions" => entry.instructions.as_deref(),
        "yes" => entry.yes.as_deref(),
        "no" => entry.no.as_deref(),
        _ => None,
    }?;
    non_empty(value)
}

/// `Some(text)` unless the value is empty or blank.
fn non_empty(text: &str) -> Option<String> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Draft the question slots from the persisted arrangement: an absent or empty
/// order means the full catalog; each entry's wording (and, for a rename, the
/// built-in it feeds) says which storage its editors live under.
pub(crate) fn seed_question_slots(settings: &PromptSettings) -> Vec<PromptQuestionSlot> {
    let order: Vec<String> = if settings.arrangement.order.is_empty() {
        QUESTIONS.iter().map(|q| q.id.to_string()).collect()
    } else {
        settings
            .arrangement
            .order
            .iter()
            .map(|id| id.trim())
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .collect()
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut slots = Vec::new();
    for title in order {
        if !seen.insert(title.clone()) {
            continue;
        }
        // A renamed built-in records the built-in it feeds; anything else is
        // filed under its own title.
        let storage = settings
            .jev_questions
            .get(&title)
            .and_then(|texts| texts.maps_to.as_deref())
            .and_then(catalog_question)
            .map(|q| q.id.to_string())
            .unwrap_or_else(|| title.clone());
        let enabled = !settings.arrangement.disabled.contains(&title);
        slots.push(PromptQuestionSlot {
            title,
            storage,
            enabled,
        });
    }
    slots
}

/// Store a non-question field's override under its key. A blank text is never
/// stored — a cleared field always means "the default".
pub(super) fn set_override(settings: &mut PromptSettings, key: &str, text: String) {
    if let Some(value) = key.strip_prefix("llm:") {
        let llm = &mut settings.llm;
        match value {
            "system" => llm.system_prompt = Some(text),
            "header" => llm.user_header_template = Some(text),
            "slice" => llm.slice_template = Some(text),
            "context_block" => llm.context_block_template = Some(text),
            _ => {}
        }
    } else if let Some(value) = key.strip_prefix("trust:") {
        settings
            .context
            .trust_models
            .insert(value.to_string(), text);
    } else if let Some((kind, part)) = key
        .strip_prefix("type:")
        .and_then(|value| value.split_once(':'))
    {
        let entry = settings
            .context
            .project_types
            .entry(kind.to_string())
            .or_default();
        match part {
            "label" => entry.label = Some(text),
            "work" => entry.expected_work = Some(text),
            _ => {}
        }
    }
}
