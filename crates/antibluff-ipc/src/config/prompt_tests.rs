use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn older_config_files_keep_the_calibrated_prompts() {
    // A config written before the prompt manager exists loads unchanged, with
    // every prompt at its engine default.
    let mut value = serde_json::to_value(AppPersistedConfig::default()).unwrap();
    value.as_object_mut().unwrap().remove("prompt_settings");
    let cfg: AppPersistedConfig = serde_json::from_value(value).unwrap();
    assert_eq!(cfg.prompt_settings, PromptSettings::default());
    assert!(cfg.prompt_settings.llm.system_prompt.is_none());
    assert!(cfg.prompt_settings.context.trust_models.is_empty());
    assert!(cfg.prompt_settings.jev_questions.is_empty());
}

#[test]
fn prompt_overrides_round_trip_through_json() {
    let cfg = AppPersistedConfig {
        prompt_settings: PromptSettings {
            llm: LlmPromptSettings {
                system_prompt: Some("Custom system prompt.".to_string()),
                ..LlmPromptSettings::default()
            },
            context: PromptContextSettings {
                trust_models: BTreeMap::from([(
                    "npm".to_string(),
                    "Custom trust line.".to_string(),
                )]),
                ..PromptContextSettings::default()
            },
            jev_questions: BTreeMap::from([
                (
                    "sends_secrets_out".to_string(),
                    JevQuestionSettings {
                        instructions: Some("Custom wording.".to_string()),
                        ..JevQuestionSettings::default()
                    },
                ),
                (
                    "leaks_secrets".to_string(),
                    JevQuestionSettings {
                        instructions: Some("Renamed wording.".to_string()),
                        yes: Some("It does.".to_string()),
                        no: Some("It does not.".to_string()),
                        maps_to: Some("sends_secrets_out".to_string()),
                    },
                ),
            ]),
            arrangement: JevArrangementSettings {
                order: vec!["leaks_secrets".to_string(), "malicious_overall".to_string()],
                disabled: BTreeSet::from(["malicious_overall".to_string()]),
            },
        },
        ..AppPersistedConfig::default()
    };
    let text = serde_json::to_string(&cfg).unwrap();
    let back: AppPersistedConfig = serde_json::from_str(&text).unwrap();
    assert_eq!(
        back.prompt_settings.llm.system_prompt.as_deref(),
        Some("Custom system prompt.")
    );
    assert_eq!(
        back.prompt_settings.context.trust_models["npm"],
        "Custom trust line."
    );
    assert_eq!(
        back.prompt_settings.jev_questions["sends_secrets_out"].instructions,
        Some("Custom wording.".to_string())
    );
    assert_eq!(
        back.prompt_settings.jev_questions["leaks_secrets"].maps_to,
        Some("sends_secrets_out".to_string())
    );
    assert_eq!(
        back.prompt_settings.arrangement.order,
        vec!["leaks_secrets".to_string(), "malicious_overall".to_string()]
    );
    assert!(
        back.prompt_settings
            .arrangement
            .disabled
            .contains("malicious_overall")
    );
    // Unset fields stay out of the file entirely.
    assert!(!text.contains("slice_template"));
}
