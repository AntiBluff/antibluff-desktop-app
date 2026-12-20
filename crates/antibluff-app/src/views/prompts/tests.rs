//! Unit tests for prompt diffing, key parsing, and Jev question slot seeding.

use super::catalog::split_question_key;
use super::diff::{DiffKind, diff_stats, word_segments};
use super::storage::seed_question_slots;
use antibluff_ipc::{JevArrangementSettings, JevQuestionSettings, PromptSettings};
use antibluff_llm::jev::questions::QUESTIONS;

#[test]
fn identical_texts_produce_no_diff() {
    let text = "You are an elite supply-chain reverse engineer. Analyze the code.";
    assert!(word_segments(text, text).is_empty());
    // Whitespace-only changes are not differences either.
    assert!(word_segments(text, &format!("  {text}  \n\n")).is_empty());
}

#[test]
fn a_small_edit_diffs_only_the_changed_words() {
    let original = "Does code read credentials or secrets and send them to a remote server?";
    let current = "Does code read credentials or secrets and POST them to a remote webhook host?";
    let segs = word_segments(original, current);
    let (added, removed) = diff_stats(&segs);
    assert_eq!(added, 3, "{segs:?}");
    assert_eq!(removed, 2, "{segs:?}");
    // Exactly the changed words carry a marker; everything between them
    // arrives as unchanged context.
    let removed_words: Vec<String> = segs
        .iter()
        .filter(|(kind, _)| *kind == DiffKind::Removed)
        .flat_map(|(_, words)| words.clone())
        .collect();
    assert_eq!(removed_words.join(" "), "send server?");
    let added_words: Vec<String> = segs
        .iter()
        .filter(|(kind, _)| *kind == DiffKind::Added)
        .flat_map(|(_, words)| words.clone())
        .collect();
    assert_eq!(added_words.join(" "), "POST webhook host?");
    let kinds: Vec<DiffKind> = segs.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(
        kinds,
        vec![
            DiffKind::Same,
            DiffKind::Removed,
            DiffKind::Added,
            DiffKind::Same,
            DiffKind::Removed,
            DiffKind::Added,
        ]
    );
}

#[test]
fn a_pure_addition_or_removal_is_counted_once() {
    let segs = word_segments("one two three", "one two three four");
    assert_eq!(diff_stats(&segs), (1, 0));
    let segs = word_segments("one two three four", "one two three");
    assert_eq!(diff_stats(&segs), (0, 1));
}

#[test]
fn the_default_arrangement_seeds_the_full_catalog() {
    let slots = seed_question_slots(&PromptSettings::default());
    assert_eq!(slots.len(), QUESTIONS.len());
    assert!(slots.iter().all(|slot| slot.enabled));
    assert_eq!(slots[0].title, QUESTIONS[0].id);
    assert_eq!(slots[0].storage, QUESTIONS[0].id);
}

#[test]
fn a_renamed_builtin_keeps_its_storage_and_a_disabled_one_stays_in_order() {
    let settings = PromptSettings {
        arrangement: JevArrangementSettings {
            order: vec!["leaks_secrets".to_string(), "malicious_overall".to_string()],
            disabled: std::collections::BTreeSet::from(["leaks_secrets".to_string()]),
        },
        jev_questions: std::collections::BTreeMap::from([(
            "leaks_secrets".to_string(),
            JevQuestionSettings {
                maps_to: Some("sends_secrets_out".to_string()),
                ..JevQuestionSettings::default()
            },
        )]),
        ..PromptSettings::default()
    };
    let slots = seed_question_slots(&settings);
    assert_eq!(slots.len(), 2);
    // Renamed: filed under the built-in it feeds, so its editors are the
    // built-in's and a restore would not duplicate it.
    assert_eq!(slots[0].title, "leaks_secrets");
    assert_eq!(slots[0].storage, "sends_secrets_out");
    assert!(!slots[0].enabled);
    assert_eq!(slots[1].storage, "malicious_overall");
    assert!(slots[1].enabled);
}

#[test]
fn split_question_keys_tolerates_colons_in_the_storage() {
    assert_eq!(
        split_question_key("q:my:custom:id:instructions"),
        ("my:custom:id", "instructions")
    );
    assert_eq!(
        split_question_key("q:sends_secrets_out:yes"),
        ("sends_secrets_out", "yes")
    );
}
