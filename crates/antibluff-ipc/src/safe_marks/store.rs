//! On-disk persistence and hash-keyed CRUD for `~/.antibluff/safe_marks.json`.

use super::SafeMark;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// On-disk shape of `~/.antibluff/safe_marks.json`.
#[derive(Debug, Clone, Deserialize, Default)]
struct SafeMarkFile {
    marks: Vec<SafeMark>,
}

/// Borrowed serialization view of [`SafeMarkFile`] so writes avoid cloning the mark slice.
#[derive(Serialize)]
struct SafeMarkFileRef<'a> {
    marks: &'a [SafeMark],
}

/// The local mark store: `~/.antibluff/safe_marks.json`.
#[must_use]
pub fn safe_marks_path() -> PathBuf {
    crate::antibluff_home_dir().join("safe_marks.json")
}

/// Every mark in the local store; an unreadable or corrupt file reads as none.
#[must_use]
pub fn load_safe_marks() -> Vec<SafeMark> {
    load_safe_marks_from(&safe_marks_path())
}

/// [`load_safe_marks`] against an explicit path, for tests and rewrites.
#[must_use]
pub fn load_safe_marks_from(path: &Path) -> Vec<SafeMark> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str::<SafeMarkFile>(&text)
        .map(|file| file.marks)
        .unwrap_or_default()
}

/// Insert or replace the mark for this content hash and write the local file.
pub fn upsert_safe_mark(mark: &SafeMark) -> anyhow::Result<SafeMark> {
    let path = safe_marks_path();
    let mut marks = load_safe_marks_from(&path);
    let stored = upsert_mark_in(&mut marks, mark)?;
    write_safe_marks_to(&path, &marks)?;
    Ok(stored)
}

/// Remove the mark for this content hash and write the local file. The mark
/// that was removed, or `None` when the store never had one.
pub fn remove_safe_mark(content_hash: &str) -> anyhow::Result<Option<SafeMark>> {
    let path = safe_marks_path();
    let mut marks = load_safe_marks_from(&path);
    let removed = remove_mark_from(&mut marks, content_hash);
    if removed.is_some() {
        write_safe_marks_to(&path, &marks)?;
    }
    Ok(removed)
}

/// Folds incoming marks into the local store, skipping hashes already present;
/// returns how many actually landed.
pub fn merge_safe_marks(incoming: &[SafeMark]) -> anyhow::Result<usize> {
    if incoming.is_empty() {
        return Ok(0);
    }
    let path = safe_marks_path();
    let mut marks = load_safe_marks_from(&path);
    let mut added = 0usize;
    for mark in incoming {
        let hash = normalize_hash(&mark.content_hash);
        if marks.iter().any(|existing| existing.content_hash == hash) {
            continue;
        }
        if upsert_mark_in(&mut marks, mark).is_ok() {
            added += 1;
        }
    }
    if added > 0 {
        write_safe_marks_to(&path, &marks)?;
    }
    Ok(added)
}

/// Whether any mark carries this hash (case-insensitive); an empty hash never matches.
#[must_use]
pub fn safe_marks_contain(marks: &[SafeMark], hash: &str) -> bool {
    let hash = normalize_hash(hash);
    !hash.is_empty() && marks.iter().any(|mark| mark.content_hash == hash)
}

/// Validates one mark (sha256 hex, sane labels) and inserts or replaces by hash,
/// returning the stored, normalized form.
pub(super) fn upsert_mark_in(
    marks: &mut Vec<SafeMark>,
    mark: &SafeMark,
) -> anyhow::Result<SafeMark> {
    let hash = normalize_hash(&mark.content_hash);
    if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        anyhow::bail!("content hash must be a sha256 hex digest");
    }
    let name = clean_label(&mark.name, "package name", 256)?;
    let version = clean_label(&mark.version, "version", 128)?;
    let ecosystem = clean_label(&mark.ecosystem, "ecosystem", 64)?;
    let stored = SafeMark {
        content_hash: hash,
        ecosystem,
        name,
        version,
        marked_at: mark.marked_at,
        prior_verdict: mark.prior_verdict.clone(),
        prior_risk_score: mark.prior_risk_score,
    };
    if let Some(existing) = marks
        .iter_mut()
        .find(|item| item.content_hash == stored.content_hash)
    {
        *existing = stored.clone();
    } else {
        marks.push(stored.clone());
    }
    Ok(stored)
}

/// Drop the mark carrying this hash (case-insensitive) and return it.
pub(super) fn remove_mark_from(marks: &mut Vec<SafeMark>, content_hash: &str) -> Option<SafeMark> {
    let hash = normalize_hash(content_hash);
    let index = marks.iter().position(|mark| mark.content_hash == hash)?;
    Some(marks.remove(index))
}

/// Pretty-prints the whole store to `path`, creating parent directories.
pub(super) fn write_safe_marks_to(path: &Path, marks: &[SafeMark]) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = SafeMarkFileRef { marks };
    fs::write(path, serde_json::to_string_pretty(&file)?)?;
    Ok(())
}

/// Lower-cased, trimmed hash so marks compare equal regardless of input spelling.
fn normalize_hash(hash: &str) -> String {
    hash.trim().to_ascii_lowercase()
}

/// Rejects blank, over-long, or control-character values so labels stay displayable.
fn clean_label(raw: &str, field: &str, max: usize) -> anyhow::Result<String> {
    let value = raw.trim();
    if value.is_empty() || value.len() > max || value.chars().any(char::is_control) {
        anyhow::bail!("{field} is invalid");
    }
    Ok(value.to_string())
}
