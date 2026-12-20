//! The Settings page's Prompts section: every Stage-4 prompt text in one place.
//!
//! The pane is a hierarchy, not a wall of editors: three collapsible groups —
//! the generative LLM's prompt pair and request templates, the shared context
//! prose both auditors read, and the Jev question set — and inside them one
//! quiet row per field. A row opens into its editor only on demand.
//!
//! A field never counts as edited merely because its text sits in a box: the
//! chip, the row figure, and the diff view all compare against the engine's
//! calibrated original, and only a real difference shows — word-level, with
//! what was added and what was removed.
//!
//! The Jev question set is managed, not just reworded: questions can be
//! reordered, disabled, removed, renamed, and added. A renamed built-in keeps
//! feeding the built-in signal it came from (the title is cosmetic on the
//! wire); a custom question is asked and its answer recorded, while the
//! calibrated decision cuts keep reading the built-in signals. The broad
//! question — the one that decides the verdict — carries its own warning when
//! it is off. Edits and resets are drafts until Save & apply, which rebuilds
//! both auditors so the next scan asks with the new texts.

mod actions;
mod catalog;
mod diff;
mod field_row;
mod header;
mod jev_parts;
mod jev_row;
mod questions;
mod section;
mod storage;
#[cfg(test)]
mod tests;

pub(crate) use catalog::{
    PromptField, PromptQuestionSlot, QUESTION_PART_ROWS, catalog, catalog_question,
    split_question_key,
};
pub(crate) use storage::{seed_question_slots, stored_question_text, stored_text};
