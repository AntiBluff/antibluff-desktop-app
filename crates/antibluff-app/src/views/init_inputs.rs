//! Input entity seeding for [`super::AntiBluffMainWindow`].

use std::collections::BTreeMap;

use antibluff_ipc::{JevSettings, LlmSettings, PromptSettings};
use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::{AppContext as _, Context, Entity, Window};

use super::{AntiBluffMainWindow, prompts};

/// All `InputState` / `TextareaState` entities created during window construction.
pub(super) struct SeededInputs {
    pub(super) add_folder_input: Entity<InputState>,
    pub(super) audit_time_input: Entity<InputState>,
    pub(super) location_query_input: Entity<InputState>,
    pub(super) jev_url_input: Entity<InputState>,
    pub(super) jev_key_input: Entity<InputState>,
    pub(super) jev_model_input: Entity<InputState>,
    pub(super) jev_temp_input: Entity<InputState>,
    pub(super) jev_price_in_input: Entity<InputState>,
    pub(super) jev_price_out_input: Entity<InputState>,
    pub(super) llm_url_input: Entity<InputState>,
    pub(super) llm_key_input: Entity<InputState>,
    pub(super) llm_model_input: Entity<InputState>,
    pub(super) llm_temp_input: Entity<InputState>,
    pub(super) llm_price_in_input: Entity<InputState>,
    pub(super) llm_price_out_input: Entity<InputState>,
    pub(super) prompt_fields: Vec<prompts::PromptField>,
    pub(super) prompt_questions: Vec<prompts::PromptQuestionSlot>,
    pub(super) prompt_inputs: BTreeMap<String, Entity<TextareaState>>,
}

/// Formats a non-zero price per million tokens for the settings inputs.
pub(super) fn price_str(value: f64) -> String {
    if value > 0.0 {
        format!("{value}")
    } else {
        String::new()
    }
}

/// Seeds every form input and prompt textarea from persisted config and view state.
pub(super) fn build_inputs(
    window: &mut Window,
    cx: &mut Context<AntiBluffMainWindow>,
    folder_default: &str,
    init_audit_time: &str,
    init_jev: &JevSettings,
    init_llm: &LlmSettings,
    init_prompts: &PromptSettings,
) -> SeededInputs {
    let add_folder_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("/Users/you/projects/my-app")
            .default_value(folder_default.to_string())
    });
    let audit_time_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("09:00 AM")
            .default_value(init_audit_time.to_string())
    });
    let location_query_input =
        cx.new(|cx| InputState::new(window, cx).placeholder("Filter folders…"));

    // Stage-4 model settings, seeded from the persisted config.
    let jev_url_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("https://api.sarvam.ai/v2/systemone")
            .default_value(init_jev.base_url.clone())
    });
    let jev_key_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("SARVAM_API_KEY")
            .default_value(init_jev.api_key.clone().unwrap_or_default())
            // A key is masked until its field's eye toggle reveals it; the
            // mirrored value the form saves is unaffected.
            .masked(true)
    });
    let jev_model_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("sarvam-prism")
            .default_value(init_jev.model.clone())
    });
    // The chat protocol's sampling temperature; SystemOne sends no sampling
    // parameters, so the row only shows under the OpenAI-compatible protocol.
    let jev_temp_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("0.0")
            .default_value(format!("{}", init_jev.temperature))
    });
    let jev_price_in_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("Input $")
            .default_value(price_str(init_jev.price_per_mtok_in))
    });
    let jev_price_out_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("Output $")
            .default_value(price_str(init_jev.price_per_mtok_out))
    });
    let llm_url_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("https://api.sarvam.ai/v2 (OpenAI-compatible)")
            .default_value(init_llm.base_url.clone())
    });
    let llm_key_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("API key")
            .default_value(init_llm.api_key.clone().unwrap_or_default())
            .masked(true)
    });
    let llm_model_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("deepseekv4.1-flash-1017")
            .default_value(init_llm.model.clone())
    });
    let llm_temp_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("0.0")
            .default_value(format!("{}", init_llm.temperature))
    });
    let llm_price_in_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("Input $")
            .default_value(price_str(init_llm.price_per_mtok_in))
    });
    let llm_price_out_input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("Output $")
            .default_value(price_str(init_llm.price_per_mtok_out))
    });

    let (prompt_fields, prompt_questions, prompt_inputs) =
        build_prompt_inputs(window, cx, init_prompts);

    SeededInputs {
        add_folder_input,
        audit_time_input,
        location_query_input,
        jev_url_input,
        jev_key_input,
        jev_model_input,
        jev_temp_input,
        jev_price_in_input,
        jev_price_out_input,
        llm_url_input,
        llm_key_input,
        llm_model_input,
        llm_temp_input,
        llm_price_in_input,
        llm_price_out_input,
        prompt_fields,
        prompt_questions,
        prompt_inputs,
    }
}

/// Builds the Prompt manager's field catalog, drafted question slots, and one
/// textarea per field seeded from persisted overrides or engine defaults.
fn build_prompt_inputs(
    window: &mut Window,
    cx: &mut Context<AntiBluffMainWindow>,
    init_prompts: &PromptSettings,
) -> (
    Vec<prompts::PromptField>,
    Vec<prompts::PromptQuestionSlot>,
    BTreeMap<String, Entity<TextareaState>>,
) {
    let prompt_fields = prompts::catalog();
    let prompt_questions = prompts::seed_question_slots(init_prompts);
    let mut prompt_inputs = BTreeMap::new();
    for field in &prompt_fields {
        let value = if field.key.starts_with("q:") {
            let (storage, part) = prompts::split_question_key(&field.key);
            prompts::stored_question_text(init_prompts, &prompt_questions, storage, part)
                .unwrap_or_else(|| field.default_text.clone())
        } else {
            prompts::stored_text(init_prompts, &field.key)
                .unwrap_or_else(|| field.default_text.clone())
        };
        let state = cx.new(|cx| {
            TextareaState::new(window, cx)
                .default_value(value)
                .auto_grow(field.min_rows, field.max_rows)
        });
        prompt_inputs.insert(field.key.clone(), state);
    }
    // Custom questions have no catalog field: their editors are created
    // here, seeded from the wording stored under their title.
    for slot in &prompt_questions {
        if prompts::catalog_question(slot.storage.as_str()).is_none() {
            for &(part, min_rows, max_rows) in prompts::QUESTION_PART_ROWS {
                let key = format!("q:{}:{}", slot.storage, part);
                let value = prompts::stored_question_text(
                    init_prompts,
                    &prompt_questions,
                    &slot.storage,
                    part,
                )
                .unwrap_or_default();
                let state = cx.new(|cx| {
                    TextareaState::new(window, cx)
                        .default_value(value)
                        .auto_grow(min_rows, max_rows)
                });
                prompt_inputs.insert(key, state);
            }
        }
    }
    (prompt_fields, prompt_questions, prompt_inputs)
}
