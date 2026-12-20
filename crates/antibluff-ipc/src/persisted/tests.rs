use super::*;

#[test]
fn a_session_from_an_older_state_file_never_forces_a_refresh() {
    let session = PersistedScanSession::enqueue(
        vec![vec!["npm:left-pad@1.3.0".to_string()]],
        "shim".to_string(),
        None,
    );
    assert!(!session.force_refresh, "enqueue defaults to the cache path");

    // A state.json written before the field existed loads with it off.
    let mut value = serde_json::to_value(&session).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("force_refresh");
    let older: PersistedScanSession = serde_json::from_value(value).unwrap();
    assert!(!older.force_refresh, "the missing field reads as false");
}

#[test]
fn older_ui_state_defaults_to_dark_theme_and_base_font() {
    let ui: PersistedUi = serde_json::from_str("{}").unwrap();
    assert_eq!(ui.theme_mode, "dark");
    assert_eq!(ui.font_family, "ibm_plex_sans");
    assert_eq!(ui.font_size, 13.0);
}
