use std::collections::BTreeSet;

use antibluff_ipc::{AppPersistedConfig, JevSettings, LlmSettings, PromptSettings, SkillSettings};
use uuid::Uuid;

use crate::EngineSettings;
use crate::cache::cache_key;
use crate::dto::verdict_rank;

use super::scan_options;

#[test]
fn cache_keys_follow_the_options_that_change_the_pipeline() {
    let base = scan_options();
    let mut with_llm = base.clone();
    with_llm.enable_llm = false;
    assert_ne!(
        cache_key("npm:express@4.19.2", &base, ""),
        cache_key("npm:express@4.19.2", &with_llm, ""),
        "different pipeline options must not share a cache entry"
    );
    // The same target and options map to one key.
    assert_eq!(
        cache_key("npm:express@4.19.2", &base, ""),
        cache_key("npm:express@4.19.2", &base, "")
    );
    // A loaded skills catalog moves the key: cached reports from another
    // skills epoch are stale for the automated paths. No skills (the
    // empty digest) keeps the key exactly as it was before skills.
    assert_ne!(
        cache_key("npm:express@4.19.2", &base, ""),
        cache_key("npm:express@4.19.2", &base, "digest-a"),
        "a skills epoch must not share entries with the no-skills epoch"
    );
    assert_eq!(
        cache_key("npm:express@4.19.2", &base, "digest-a"),
        cache_key("npm:express@4.19.2", &base, "digest-a")
    );
}

#[test]
fn under_home_loads_the_skills_folder_and_its_opt_outs() {
    // The skills directory is the app's branding-derived folder; a
    // disabled id drops the skill from the catalog the engine will see.
    // The folder name is unique per run, so this never touches a real
    // skill and always cleans up after itself.
    let id = format!("local-test-{}", Uuid::new_v4().simple());
    let folder = antibluff_ipc::antibluff_skills_dir().join(&id);
    assert!(
        !folder.exists(),
        "a uuid-named test folder never collides with a real skill"
    );
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("SKILL.md"),
        "---\nname: Local test\ndescription: Loaded from the app's skills folder.\n---\nBody.\n",
    )
    .unwrap();

    let all = EngineSettings::under_home(
        JevSettings::default(),
        LlmSettings::default(),
        PromptSettings::default(),
        SkillSettings::default(),
    );
    assert!(all.skills.skills.contains_key(&id));
    assert!(!all.skills.digest.is_empty());

    let disabled = EngineSettings::under_home(
        JevSettings::default(),
        LlmSettings::default(),
        PromptSettings::default(),
        SkillSettings {
            disabled: BTreeSet::from([id.clone()]),
        },
    );
    assert!(!disabled.skills.skills.contains_key(&id));
    assert_ne!(disabled.skills.digest, all.skills.digest);

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn settings_default_to_disabled_stage4() {
    assert!(!JevSettings::default().is_configured());
    assert!(!LlmSettings::default().is_configured());
    // An explicit key configures the auditor.
    let keyed = LlmSettings {
        enabled: true,
        api_key: Some("key".to_string()),
        ..LlmSettings::default()
    };
    assert!(keyed.is_configured());
    // A localhost endpoint needs no key.
    let local = LlmSettings {
        enabled: true,
        base_url: "http://127.0.0.1:11434/v1".to_string(),
        ..LlmSettings::default()
    };
    assert!(local.is_configured());
}

#[test]
fn old_config_files_load_with_settings_disabled() {
    let mut value = serde_json::to_value(AppPersistedConfig::default()).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("jev_settings");
    object.remove("llm_settings");
    let config: AppPersistedConfig = serde_json::from_value(value).unwrap();
    assert!(!config.jev_settings.enabled);
    assert!(!config.llm_settings.enabled);
}

#[test]
fn verdict_rank_orders_the_worst_first() {
    assert!(verdict_rank("MALICIOUS_OR_CRITICAL") > verdict_rank("SUSPICIOUS"));
    assert!(verdict_rank("SUSPICIOUS") > verdict_rank("LOW_RISK"));
    assert!(verdict_rank("LOW_RISK") > verdict_rank("CLEAN"));
    assert!(verdict_rank("CLEAN") > verdict_rank(""));
}
