use std::collections::{BTreeMap, BTreeSet};

use antibluff_ipc::{
    JevArrangementSettings, JevQuestionSettings, LlmPromptSettings, ProjectTypeSettings,
    PromptContextSettings, PromptSettings,
};

use crate::prompts::{jev_question_arrangement, jev_question_overrides, llm_prompt_overrides};

#[test]
fn prompt_overrides_map_onto_the_engine_and_blanks_mean_default() {
    let settings = PromptSettings {
        llm: LlmPromptSettings {
            system_prompt: Some("Custom system prompt.".to_string()),
            // A blank template counts as absent: the engine default is kept.
            user_header_template: Some("   ".to_string()),
            slice_template: None,
            context_block_template: None,
        },
        context: PromptContextSettings {
            trust_models: BTreeMap::from([("npm".to_string(), "Custom trust model.".to_string())]),
            project_types: BTreeMap::from([(
                "frontend".to_string(),
                ProjectTypeSettings {
                    label: Some("Custom label.".to_string()),
                    expected_work: Some("  ".to_string()),
                },
            )]),
        },
        jev_questions: BTreeMap::from([(
            "sends_secrets_out".to_string(),
            JevQuestionSettings {
                instructions: Some("Custom wording.".to_string()),
                yes: None,
                no: Some(String::new()),
                maps_to: None,
            },
        )]),
        ..PromptSettings::default()
    };

    let llm = llm_prompt_overrides(&settings);
    assert_eq!(llm.system_prompt.as_deref(), Some("Custom system prompt."));
    assert_eq!(
        llm.user_header_template, None,
        "a blank override is dropped"
    );
    assert_eq!(
        llm.slice_template, None,
        "an unset field stays at the engine default"
    );
    // The shared context reaches both auditors through the same mapping.
    assert_eq!(
        llm.context.trust_model(antibluff_core::Ecosystem::Npm),
        "Custom trust model."
    );
    assert_eq!(
        llm.context.trust_model(antibluff_core::Ecosystem::PyPi),
        antibluff_llm::prompts::default_trust_model(antibluff_core::Ecosystem::PyPi),
        "an ecosystem without an override keeps its calibrated line"
    );
    assert_eq!(
        llm.context.project_type("frontend"),
        (
            "Custom label.".to_string(),
            antibluff_llm::prompts::PROJECT_TYPES[0].2.to_string()
        ),
        "a blank expected-work keeps the default prose"
    );

    let resolved = antibluff_llm::jev::questions::resolve_questions(
        &jev_question_overrides(&settings),
        &jev_question_arrangement(&settings),
    );
    assert_eq!(resolved[0].instructions, "Custom wording.");
    assert_eq!(
        resolved[0].yes,
        antibluff_llm::jev::questions::QUESTIONS[0].yes,
        "an unset field keeps the calibrated default"
    );
    assert_eq!(
        resolved[0].no,
        antibluff_llm::jev::questions::QUESTIONS[0].no,
        "a blank override keeps the calibrated default"
    );
    assert_eq!(
        resolved[1].instructions,
        antibluff_llm::jev::questions::QUESTIONS[1].instructions
    );
}

#[test]
fn the_question_arrangement_maps_onto_the_engine() {
    let settings = PromptSettings {
        arrangement: JevArrangementSettings {
            order: vec![
                "  malicious_overall ".to_string(),
                "leaks_secrets".to_string(),
                String::new(),
            ],
            disabled: BTreeSet::from(["leaks_secrets".to_string()]),
        },
        jev_questions: BTreeMap::from([(
            "leaks_secrets".to_string(),
            JevQuestionSettings {
                instructions: Some("Renamed wording.".to_string()),
                yes: Some("It does.".to_string()),
                no: Some("It does not.".to_string()),
                maps_to: Some("sends_secrets_out".to_string()),
            },
        )]),
        ..PromptSettings::default()
    };
    let arrangement = jev_question_arrangement(&settings);
    assert_eq!(
        arrangement.order,
        vec!["malicious_overall".to_string(), "leaks_secrets".to_string()],
        "titles are trimmed and blank entries dropped"
    );
    assert_eq!(
        arrangement.disabled,
        BTreeSet::from(["leaks_secrets".to_string()])
    );
    let resolved = antibluff_llm::jev::questions::resolve_questions(
        &jev_question_overrides(&settings),
        &arrangement,
    );
    // The disabled renamed question is not sent; the broad question is.
    assert_eq!(
        resolved.iter().map(|q| q.id.as_str()).collect::<Vec<_>>(),
        vec!["malicious_overall"]
    );
    // Re-enabling it keeps the rename feeding the built-in signal.
    let arrangement = antibluff_llm::jev::questions::JevQuestionArrangement {
        order: arrangement.order,
        disabled: BTreeSet::new(),
    };
    let resolved = antibluff_llm::jev::questions::resolve_questions(
        &jev_question_overrides(&settings),
        &arrangement,
    );
    assert_eq!(
        resolved.iter().map(|q| q.id.as_str()).collect::<Vec<_>>(),
        vec!["malicious_overall", "leaks_secrets"]
    );
    assert_eq!(resolved[1].maps_to, Some("sends_secrets_out"));
    assert_eq!(resolved[1].instructions, "Renamed wording.");
}
