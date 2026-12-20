//! Mapping persisted prompt and question-arrangement settings onto engine override types.

use antibluff_ipc::{PromptContextSettings, PromptSettings};
use antibluff_llm::jev::questions::JevQuestionArrangement;
use antibluff_llm::prompts::{
    ContextTextOverrides, JevQuestionOverrides, JevQuestionTexts, LlmPromptTexts, ProjectTypeTexts,
};

/// Trim an optional string, dropping blank entries so cleared fields fall back to defaults.
fn non_blank_trimmed(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// Map the app's persisted prompt settings onto the engine's override types. Blank
/// entries are dropped on the way in: a cleared field always means "the default".
pub(crate) fn llm_prompt_overrides(settings: &PromptSettings) -> LlmPromptTexts {
    LlmPromptTexts {
        system_prompt: non_blank_trimmed(settings.llm.system_prompt.as_deref()),
        user_header_template: non_blank_trimmed(settings.llm.user_header_template.as_deref()),
        slice_template: non_blank_trimmed(settings.llm.slice_template.as_deref()),
        context_block_template: non_blank_trimmed(settings.llm.context_block_template.as_deref()),
        context: context_overrides(&settings.context),
    }
}

/// The shared context prose: trust models and inferred project types.
pub(crate) fn context_overrides(settings: &PromptContextSettings) -> ContextTextOverrides {
    let trust_models = settings
        .trust_models
        .iter()
        .filter(|(_, text)| !text.trim().is_empty())
        .map(|(key, text)| (key.clone(), text.clone()))
        .collect();
    let project_types = settings
        .project_types
        .iter()
        .map(|(key, texts)| {
            (
                key.clone(),
                ProjectTypeTexts {
                    label: texts
                        .label
                        .as_deref()
                        .filter(|label| !label.trim().is_empty())
                        .map(str::to_string),
                    expected_work: texts
                        .expected_work
                        .as_deref()
                        .filter(|work| !work.trim().is_empty())
                        .map(str::to_string),
                },
            )
        })
        .collect();
    ContextTextOverrides {
        trust_models,
        project_types,
    }
}

/// The Jev question set: per-question wording overrides, keyed by the title
/// each question is asked under.
pub(crate) fn jev_question_overrides(settings: &PromptSettings) -> JevQuestionOverrides {
    settings
        .jev_questions
        .iter()
        .map(|(id, texts)| {
            (
                id.clone(),
                JevQuestionTexts {
                    instructions: non_blank_trimmed(texts.instructions.as_deref()),
                    yes: non_blank_trimmed(texts.yes.as_deref()),
                    no: non_blank_trimmed(texts.no.as_deref()),
                    // The built-in a renamed question keeps feeding; passed
                    // through untouched (blank or unknown ids are ignored by
                    // the engine's resolution).
                    maps_to: texts.maps_to.clone(),
                },
            )
        })
        .collect()
}

/// How the question set is arranged: order and disabled questions, exactly as
/// the settings hold them (empty = the engine's calibrated set).
pub(crate) fn jev_question_arrangement(settings: &PromptSettings) -> JevQuestionArrangement {
    JevQuestionArrangement {
        order: settings
            .arrangement
            .order
            .iter()
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty())
            .collect(),
        disabled: settings
            .arrangement
            .disabled
            .iter()
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty())
            .collect(),
    }
}
