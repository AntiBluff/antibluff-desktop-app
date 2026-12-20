//! Stage-4 prompt text overrides and Jev question-set arrangement settings.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Every Stage-4 prompt text the Settings > Prompts page manages, in one place.
/// Absent fields mean the engine's built-in, measurement-calibrated defaults; the
/// page stores an override only when its text differs from that default, so a
/// clean file means unchanged prompts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PromptSettings {
    /// The generative auditor's prompt pair and request templates.
    #[serde(default)]
    pub llm: LlmPromptSettings,
    /// Context prose both auditors read.
    #[serde(default)]
    pub context: PromptContextSettings,
    /// The Jev question set's wording overrides — and its custom questions,
    /// keyed by the title each question is asked under.
    #[serde(default)]
    pub jev_questions: BTreeMap<String, JevQuestionSettings>,
    /// How the question set is arranged: order, disabled questions. Absent =
    /// the engine's calibrated set, catalog order, all on.
    #[serde(default)]
    pub arrangement: JevArrangementSettings,
}

/// Text overrides for the generative auditor's prompts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct LlmPromptSettings {
    /// The system half of the audit prompt pair.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_prompt: Option<String>,
    /// The user prompt's opening lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_header_template: Option<String>,
    /// The per-slice block appended for every audited slice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slice_template: Option<String>,
    /// The project-context wrapper appended to the user prompt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_block_template: Option<String>,
}

/// Overrides for the context prose both auditors read: what privileges each
/// ecosystem's code runs with, and what the inferred project types are expected
/// to do. Jev receives the trust-model line as the package's `how_it_runs` fact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PromptContextSettings {
    /// Ecosystem key (`npm`, `pypi`, `brew`, `browser-extension`, `obsidian`, `omz`,
    /// `insomnia`, `figma`, `vscode`, `cursor`, `raycast`, `nvim`, `comfyui`, `local`) → trust-model line.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub trust_models: BTreeMap<String, String>,
    /// Project-type key (`frontend`, `crypto`, `api_sdk`, `general`) → label / work.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub project_types: BTreeMap<String, ProjectTypeSettings>,
}

/// The label and expected-work prose of one inferred project type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ProjectTypeSettings {
    /// The "Inferred Project Type" label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The "Expected Work of Project" prose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_work: Option<String>,
}

/// Text overrides for one Jev question — or the full definition of a custom
/// one, keyed by the title it is asked under.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct JevQuestionSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no: Option<String>,
    /// For a built-in question asked under a changed title: the built-in id
    /// its answer keeps feeding, so a rename stays cosmetic on the wire.
    /// Absent for unrenamed built-ins and for custom questions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maps_to: Option<String>,
}

/// How the Jev question set is arranged: which questions are asked, in what
/// order, and which are kept but not sent. Absent everything means the
/// engine's calibrated set — catalog order, all questions on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct JevArrangementSettings {
    /// The titles the questions are asked under, in order. A title that is
    /// not a built-in id is a renamed built-in or a custom question; its
    /// wording lives under the same title in
    /// [`PromptSettings::jev_questions`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    /// Titles kept in the order list but not sent.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub disabled: BTreeSet<String>,
}
