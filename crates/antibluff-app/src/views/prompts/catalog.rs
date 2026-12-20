//! Catalog of every editable Stage-4 prompt field and Jev question slot.

use antibluff_llm::jev::questions::QUESTIONS;
use antibluff_llm::prompts::{
    DEFAULT_CONTEXT_BLOCK_TEMPLATE, DEFAULT_LLM_SLICE_TEMPLATE, DEFAULT_LLM_SYSTEM_PROMPT,
    DEFAULT_LLM_USER_HEADER_TEMPLATE, PROJECT_TYPES, TRUST_MODELS,
};

/// How many fields the Generative LLM group holds (the catalog's first four).
pub(super) const LLM_FIELDS: usize = 4;
/// Where the Shared context group ends in the catalog: trust models plus the
/// project-type label/work pairs.
pub(super) const CONTEXT_FIELDS: usize = TRUST_MODELS.len() + 2 * PROJECT_TYPES.len();

/// A Jev question's editable texts, and the textarea size each gets.
pub(crate) const QUESTION_PART_ROWS: &[(&str, usize, usize)] =
    &[("instructions", 2, 5), ("yes", 2, 5), ("no", 2, 5)];

/// One editable prompt field: the stable key its override is stored under, the
/// row's name and hint, the engine's default text, and the textarea's size
/// range in rows.
#[derive(Clone)]
pub(crate) struct PromptField {
    pub key: String,
    pub(super) label: String,
    pub(super) hint: String,
    pub default_text: String,
    pub min_rows: usize,
    pub max_rows: usize,
}

/// One question in the drafted Jev set. `storage` is the stable key the
/// question's wording textareas are filed under — the built-in id it came
/// from, or its own key for a custom question — so renaming (which only
/// changes `title`) never moves an editor.
pub(crate) struct PromptQuestionSlot {
    /// The title the question is asked under on the wire; editable.
    pub title: String,
    /// The stable key its wording textareas are filed under: a built-in id
    /// (even when renamed), or the question's own key when custom.
    pub storage: String,
    /// Whether the question is sent at all.
    pub enabled: bool,
}

/// Every editable prompt field, in display order. Built from the engine's own
/// catalogs, so a field here is exactly a text the engine can be made to send.
pub(crate) fn catalog() -> Vec<PromptField> {
    let mut fields = vec![
        PromptField {
            key: "llm:system".to_string(),
            label: "System prompt".to_string(),
            hint: "The system half of every audit request: what to look for, what is \
                   out of scope, and the JSON schema the answer must match."
                .to_string(),
            default_text: DEFAULT_LLM_SYSTEM_PROMPT.to_string(),
            min_rows: 12,
            max_rows: 32,
        },
        PromptField {
            key: "llm:header".to_string(),
            label: "Request header".to_string(),
            hint: "The user prompt's opening lines. Placeholders: {name} {version} \
                   {ecosystem} {slice_count}. An unknown name stays literal in the \
                   rendered prompt."
                .to_string(),
            default_text: DEFAULT_LLM_USER_HEADER_TEMPLATE.to_string(),
            min_rows: 2,
            max_rows: 4,
        },
        PromptField {
            key: "llm:slice".to_string(),
            label: "Slice block".to_string(),
            hint: "One block per audited slice, appended after the project context. \
                   Placeholders: {index} {file} {language} {trigger} {sources} {sinks} \
                   {start_line} {end_line} {code}"
                .to_string(),
            default_text: DEFAULT_LLM_SLICE_TEMPLATE.to_string(),
            min_rows: 6,
            max_rows: 12,
        },
        PromptField {
            key: "llm:context_block".to_string(),
            label: "Context block".to_string(),
            hint: "The project context appended to the user prompt. Placeholders: \
                   {ecosystem} {runtime_trust_model} {verified_trusted_provider} \
                   {declared_publisher_or_author} {declared_repository_or_homepage} \
                   {declared_summary} {inferred_project_type} {expected_work} {total_files} \
                   {js_ts_files} {python_files} {native_binaries} {anomaly_count} {anomalies}"
                .to_string(),
            default_text: DEFAULT_CONTEXT_BLOCK_TEMPLATE.to_string(),
            min_rows: 12,
            max_rows: 26,
        },
    ];
    for (key, text) in TRUST_MODELS {
        fields.push(PromptField {
            key: format!("trust:{key}"),
            label: format!("Runtime trust model · {key}"),
            hint: "What privileges this ecosystem's code runs with. Jev reads the same \
                   line as the package's `how_it_runs` fact."
                .to_string(),
            default_text: (*text).to_string(),
            min_rows: 3,
            max_rows: 9,
        });
    }
    for (key, label, work) in PROJECT_TYPES {
        fields.push(PromptField {
            key: format!("type:{key}:label"),
            label: format!("Project type · {label}"),
            hint: "Fills 'Inferred Project Type' when a package matches this type.".to_string(),
            default_text: (*label).to_string(),
            min_rows: 1,
            max_rows: 2,
        });
        fields.push(PromptField {
            key: format!("type:{key}:work"),
            label: format!("Expected work · {label}"),
            hint: "Fills 'Expected Work of Project' when a package matches this type.".to_string(),
            default_text: (*work).to_string(),
            min_rows: 3,
            max_rows: 7,
        });
    }
    for question in QUESTIONS {
        fields.push(PromptField {
            key: format!("q:{}:instructions", question.id),
            label: "Instructions".to_string(),
            hint: String::new(),
            default_text: question.instructions.to_string(),
            min_rows: 2,
            max_rows: 5,
        });
        fields.push(PromptField {
            key: format!("q:{}:yes", question.id),
            label: "Counts as YES when".to_string(),
            hint: String::new(),
            default_text: question.yes.to_string(),
            min_rows: 2,
            max_rows: 5,
        });
        fields.push(PromptField {
            key: format!("q:{}:no", question.id),
            label: "Counts as NO when".to_string(),
            hint: String::new(),
            default_text: question.no.to_string(),
            min_rows: 2,
            max_rows: 5,
        });
    }
    fields
}

/// The built-in question a storage key refers to, if it is one.
pub(crate) fn catalog_question(storage: &str) -> Option<&antibluff_llm::jev::questions::Question> {
    QUESTIONS.iter().find(|q| q.id == storage)
}

/// Split a catalog field key `q:<storage>:<part>` into its two halves. The
/// split is from the right, so a title containing `:` still parses.
pub(crate) fn split_question_key(key: &str) -> (&str, &str) {
    let value = key.strip_prefix("q:").expect("a question key");
    value
        .rsplit_once(':')
        .expect("question keys are storage:part")
}
