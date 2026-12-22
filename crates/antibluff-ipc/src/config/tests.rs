use super::*;
use std::collections::BTreeSet;

#[test]
fn older_config_files_keep_the_default_audit_time() {
    let mut value = serde_json::to_value(AppPersistedConfig::default()).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("scheduled_audit_enabled");
    object.remove("scheduled_audit_minutes");
    object.remove("last_scheduled_audit_day");
    let cfg: AppPersistedConfig = serde_json::from_value(value).unwrap();
    assert!(!cfg.scheduled_audit_enabled);
    assert_eq!(cfg.scheduled_audit_minutes, 9 * 60);
    assert!(cfg.last_scheduled_audit_day.is_none());
}

#[test]
fn older_config_files_default_the_update_settings() {
    // A config written before the update mechanism exists loads unchanged:
    // the repo follows the app name, no check has run, no release is held —
    // and the mechanism itself is on, as a missing toggle means.
    let mut value = serde_json::to_value(AppPersistedConfig::default()).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("update_repo");
    object.remove("auto_update_enabled");
    object.remove("last_update_check_day");
    object.remove("available_update");
    let cfg: AppPersistedConfig = serde_json::from_value(value).unwrap();
    assert_eq!(cfg.update_repo, "AntiBluff/antibluff-desktop-app");
    assert!(cfg.auto_update_enabled);
    assert!(cfg.last_update_check_day.is_none());
    assert!(cfg.available_update.is_none());
    // An explicit `false` survives a round trip: turning the mechanism off
    // is a choice, not a default.
    let text = serde_json::to_string(&AppPersistedConfig {
        auto_update_enabled: false,
        ..AppPersistedConfig::default()
    })
    .unwrap();
    let back: AppPersistedConfig = serde_json::from_str(&text).unwrap();
    assert!(!back.auto_update_enabled);
}

#[test]
fn a_retired_brand_s_default_update_repo_moves_to_the_current_one() {
    // A config written while the app was called Slayzero holds that
    // brand's default repo; loading moves it onto the current default so
    // update checks keep arriving. A repo the user chose for themselves
    // is a choice, not history, and survives untouched.
    let retired = AppPersistedConfig {
        update_repo: "slayzero/slayzero".to_string(),
        ..AppPersistedConfig::default()
    }
    .with_current_brand();
    assert_eq!(retired.update_repo, update_repo_default());
    assert_eq!(retired.update_repo, "AntiBluff/antibluff-desktop-app");

    let chosen = AppPersistedConfig {
        update_repo: "my-account/antibluff".to_string(),
        ..AppPersistedConfig::default()
    }
    .with_current_brand();
    assert_eq!(chosen.update_repo, "my-account/antibluff");
}

#[test]
fn a_recorded_release_round_trips_through_json() {
    let cfg = AppPersistedConfig {
        update_repo: "my-account/antibluff".to_string(),
        last_update_check_day: Some("2026-11-26".to_string()),
        available_update: Some(AvailableUpdate {
            version: "0.2.0".to_string(),
            url: "https://github.com/my-account/antibluff/releases/tag/v0.2.0".to_string(),
            notes: "Faster scans".to_string(),
        }),
        ..AppPersistedConfig::default()
    };
    let text = serde_json::to_string(&cfg).unwrap();
    let back: AppPersistedConfig = serde_json::from_str(&text).unwrap();
    assert_eq!(back.update_repo, "my-account/antibluff");
    assert_eq!(back.last_update_check_day.as_deref(), Some("2026-11-26"));
    assert_eq!(
        back.available_update,
        Some(AvailableUpdate {
            version: "0.2.0".to_string(),
            url: "https://github.com/my-account/antibluff/releases/tag/v0.2.0".to_string(),
            notes: "Faster scans".to_string(),
        })
    );
}

#[test]
fn older_config_files_leave_every_skill_active() {
    // A config written before detection skills exist loads unchanged: no
    // skill is disabled, so every folder in the skills directory is live.
    let mut value = serde_json::to_value(AppPersistedConfig::default()).unwrap();
    value.as_object_mut().unwrap().remove("skill_settings");
    let cfg: AppPersistedConfig = serde_json::from_value(value).unwrap();
    assert_eq!(cfg.skill_settings, SkillSettings::default());
    assert!(cfg.skill_settings.disabled.is_empty());

    // An explicit opt-out round-trips; an empty set serializes empty
    // (`{}`), exactly the way every defaulted settings block does.
    let text = serde_json::to_string(&AppPersistedConfig {
        skill_settings: SkillSettings {
            disabled: BTreeSet::from(["old-skill".to_string()]),
        },
        ..AppPersistedConfig::default()
    })
    .unwrap();
    let back: AppPersistedConfig = serde_json::from_str(&text).unwrap();
    assert_eq!(
        back.skill_settings.disabled,
        BTreeSet::from(["old-skill".to_string()])
    );
    let emptied = serde_json::to_value(AppPersistedConfig::default()).unwrap();
    assert_eq!(
        emptied["skill_settings"],
        serde_json::json!({}),
        "an empty opt-out set writes an empty object, nothing else"
    );
}

#[test]
fn older_jev_settings_load_with_the_systemone_protocol_and_default_cuts() {
    // A JevSettings block written before the protocol, the corroboration
    // knobs and the sampling temperature existed loads unchanged:
    // systemone, the calibrated cuts, deterministic 0.0.
    let mut value = serde_json::to_value(JevSettings::default()).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("protocol");
    object.remove("corroborate_static_above");
    object.remove("corroborate_manifest_above");
    object.remove("corroborate_llm_above");
    object.remove("temperature");
    let settings: JevSettings = serde_json::from_value(value).unwrap();
    assert_eq!(settings.protocol_name(), "systemone");
    assert_eq!(settings.corroborate_static_above, 0.45);
    assert_eq!(settings.corroborate_manifest_above, 0.45);
    assert_eq!(settings.corroborate_llm_above, 0.4);
    assert_eq!(settings.temperature, 0.0);
}

#[test]
fn the_jev_configuration_rules_follow_the_protocol() {
    // Remote SystemOne always needs a key.
    let systemone = JevSettings {
        enabled: true,
        api_key: None,
        ..JevSettings::default()
    };
    assert!(!systemone.is_configured());

    // Loopback SystemOne runs without a key.
    for url in [
        "http://127.0.0.1:11434/v1/systemone",
        "http://localhost:11434/v1/systemone",
        "http://[::1]:11434/v1/systemone",
    ] {
        let local_systemone = JevSettings {
            enabled: true,
            protocol: "systemone".to_string(),
            base_url: url.to_string(),
            api_key: None,
            ..JevSettings::default()
        };
        assert!(
            local_systemone.is_configured(),
            "expected loopback systemone to be configured for {url}"
        );
    }

    // A chat-protocol loopback endpoint runs without a key.
    let local_chat = JevSettings {
        enabled: true,
        protocol: "openai".to_string(),
        base_url: "http://127.0.0.1:11434/v1".to_string(),
        api_key: None,
        ..JevSettings::default()
    };
    assert!(local_chat.is_configured());

    // A remote chat endpoint still needs a key.
    let remote_chat = JevSettings {
        enabled: true,
        protocol: "openai".to_string(),
        base_url: "https://openrouter.ai/api/v1".to_string(),
        api_key: None,
        ..JevSettings::default()
    };
    assert!(!remote_chat.is_configured());

    // An unrecognized protocol value maps to systemone; remote still needs a key.
    let typo_remote = JevSettings {
        enabled: true,
        protocol: "openrouter".to_string(),
        base_url: "https://api.sarvam.ai/v2/systemone".to_string(),
        api_key: None,
        ..JevSettings::default()
    };
    assert!(!typo_remote.is_configured());
    assert_eq!(typo_remote.protocol_name(), "systemone");
}

#[test]
fn local_workstation_presets_are_configured_without_api_keys() {
    let jev = JevSettings::local_workstation();
    assert!(jev.enabled);
    assert_eq!(jev.protocol_name(), "systemone");
    assert_eq!(jev.base_url, "http://127.0.0.1:11434/v1/systemone");
    assert_eq!(jev.model, "tev1");
    assert_eq!(jev.api_key, None);
    assert!(jev.is_configured());

    let llm = LlmSettings::local_workstation();
    assert!(llm.enabled);
    assert_eq!(llm.base_url, "http://127.0.0.1:1337/v1");
    assert_eq!(llm.api_key, None);
    assert!(llm.is_configured());
}

#[test]
fn older_config_files_enable_every_inventory_source() {
    use crate::DiscoveredKind;

    let mut value = serde_json::to_value(AppPersistedConfig::default()).unwrap();
    value.as_object_mut().unwrap().remove("inventory_settings");
    let cfg: AppPersistedConfig = serde_json::from_value(value).unwrap();
    assert_eq!(cfg.inventory_settings, InventorySettings::default());
    assert_eq!(
        cfg.inventory_settings.enabled_count(),
        DiscoveredKind::ALL.len()
    );
    for kind in DiscoveredKind::ALL {
        assert!(cfg.inventory_settings.is_enabled(kind));
    }

    let mut settings = InventorySettings::default();
    assert!(!settings.toggle(DiscoveredKind::NpmPackage));
    assert!(!settings.is_enabled(DiscoveredKind::NpmPackage));
    assert_eq!(settings.enabled_count(), DiscoveredKind::ALL.len() - 1);

    let text = serde_json::to_string(&AppPersistedConfig {
        inventory_settings: settings,
        ..AppPersistedConfig::default()
    })
    .unwrap();
    let back: AppPersistedConfig = serde_json::from_str(&text).unwrap();
    assert!(
        !back
            .inventory_settings
            .is_enabled(DiscoveredKind::NpmPackage)
    );
    assert!(
        back.inventory_settings
            .is_enabled(DiscoveredKind::PyPiPackage)
    );

    let emptied = serde_json::to_value(AppPersistedConfig::default()).unwrap();
    assert_eq!(emptied["inventory_settings"], serde_json::json!({}));
}
