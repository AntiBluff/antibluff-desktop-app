//! User-authored detection skill opt-out settings.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Which user-authored detection skills are turned off, keyed by the folder
/// id under the skills directory ([`crate::antibluff_skills_dir`]). An opt-out
/// set: a skill written into the folder is active with no config edit, and
/// the Settings card's per-skill toggle only records the exceptions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SkillSettings {
    /// Skill ids (folder names) excluded from the catalog and its payloads.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub disabled: BTreeSet<String>,
}
