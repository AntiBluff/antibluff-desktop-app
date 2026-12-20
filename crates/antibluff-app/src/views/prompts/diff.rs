//! Word-level diff against the engine's calibrated original prompt text.

use super::super::ui::*;
use gpui_kit::{Div, ParentElement as _, Styled as _, div, px, rgb};

/// How one run of words compares to the original.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum DiffKind {
    Same,
    Removed,
    Added,
}

/// One run of equally-compared words: unchanged context, words removed from
/// the original, or words added to it.
pub(super) type DiffSeg = (DiffKind, Vec<String>);

/// Word-level difference between the original prompt and the current text.
///
/// The common prefix and suffix are trimmed first, so a small edit inside a
/// long prompt compares only the changed middle; the middle itself is matched
/// with a longest-common-subsequence over words. Identical texts (ignoring
/// whitespace runs) produce nothing.
pub(super) fn word_segments(original: &str, current: &str) -> Vec<DiffSeg> {
    let a: Vec<&str> = original.split_whitespace().collect();
    let b: Vec<&str> = current.split_whitespace().collect();
    let mut segs: Vec<DiffSeg> = Vec::new();

    let mut lo = 0;
    while lo < a.len() && lo < b.len() && a[lo] == b[lo] {
        lo += 1;
    }
    let (mut hi_a, mut hi_b) = (a.len(), b.len());
    while hi_a > lo && hi_b > lo && a[hi_a - 1] == b[hi_b - 1] {
        hi_a -= 1;
        hi_b -= 1;
    }
    let mid_a = &a[lo..hi_a];
    let mid_b = &b[lo..hi_b];
    if mid_a.is_empty() && mid_b.is_empty() {
        return Vec::new();
    }

    // A pathological input (a wholly rewritten book) would blow the table up;
    // fall back to one coarse removed/added pair instead of refusing to diff.
    if mid_a.len().saturating_mul(mid_b.len()) > 4_000_000 {
        push_many(&mut segs, DiffKind::Same, a[..lo].iter().copied());
        push_many(&mut segs, DiffKind::Removed, mid_a.iter().copied());
        push_many(&mut segs, DiffKind::Added, mid_b.iter().copied());
        push_many(&mut segs, DiffKind::Same, a[hi_a..].iter().copied());
        return segs;
    }

    let (m, n) = (mid_a.len(), mid_b.len());
    let mut lcs = vec![vec![0u32; n + 1]; m + 1];
    for i in (0..m).rev() {
        for j in (0..n).rev() {
            lcs[i][j] = if mid_a[i] == mid_b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }

    push_many(&mut segs, DiffKind::Same, a[..lo].iter().copied());
    let (mut i, mut j) = (0, 0);
    while i < m && j < n {
        if mid_a[i] == mid_b[j] {
            push_many(&mut segs, DiffKind::Same, std::iter::once(mid_a[i]));
            i += 1;
            j += 1;
        } else if lcs[i + 1][j] >= lcs[i][j + 1] {
            push_many(&mut segs, DiffKind::Removed, std::iter::once(mid_a[i]));
            i += 1;
        } else {
            push_many(&mut segs, DiffKind::Added, std::iter::once(mid_b[j]));
            j += 1;
        }
    }
    push_many(&mut segs, DiffKind::Removed, mid_a[i..].iter().copied());
    push_many(&mut segs, DiffKind::Added, mid_b[j..].iter().copied());
    push_many(&mut segs, DiffKind::Same, a[hi_a..].iter().copied());
    segs
}

/// Append words as one segment, merging into the previous run when it already
/// compares the same way.
fn push_many<'a>(segs: &mut Vec<DiffSeg>, kind: DiffKind, words: impl Iterator<Item = &'a str>) {
    let mut run: Vec<String> = words.map(str::to_string).collect();
    if run.is_empty() {
        return;
    }
    if let Some((last_kind, last_words)) = segs.last_mut()
        && *last_kind == kind
    {
        last_words.append(&mut run);
    } else {
        segs.push((kind, run));
    }
}

/// Words added and words removed, for the row figures and the diff heading.
pub(super) fn diff_stats(segs: &[DiffSeg]) -> (usize, usize) {
    segs.iter()
        .fold((0, 0), |(added, removed), (kind, words)| match kind {
            DiffKind::Added => (added + words.len(), removed),
            DiffKind::Removed => (added, removed + words.len()),
            DiffKind::Same => (added, removed),
        })
}

/// Context words shown around a change: a short run stays whole, a long one is
/// elided to its first and last few words.
fn elided(words: &[String]) -> String {
    if words.len() <= 12 {
        words.join(" ")
    } else {
        format!(
            "{} … {}",
            words[..6].join(" "),
            words[words.len() - 6..].join(" ")
        )
    }
}

/// The live word-level comparison under an expanded, edited field: context
/// elided, removals struck through in red, additions in green.
pub(super) fn diff_panel(segs: &[DiffSeg], added: usize, removed: usize) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .mt(px(2.0))
        .pl(px(10.0))
        .border_l_1()
        .border_color(rgb(live().outline))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(section_label("Diff from original"))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .font_family(FONT_MONO)
                        .text_size(px(fs_xs()))
                        .child(
                            div()
                                .text_color(rgb(live().green))
                                .child(format!("+{added}")),
                        )
                        .child(
                            div()
                                .text_color(rgb(live().red))
                                .child(format!("-{removed}")),
                        ),
                ),
        )
        .children(segs.iter().map(|(kind, words)| {
            let text = match kind {
                DiffKind::Same => elided(words),
                DiffKind::Removed => format!("- {}", words.join(" ")),
                DiffKind::Added => format!("+ {}", words.join(" ")),
            };
            match kind {
                DiffKind::Same => div()
                    .text_size(px(fs_xs()))
                    .font_family(FONT_MONO)
                    .text_color(rgb(live().muted))
                    .whitespace_normal()
                    .child(text),
                DiffKind::Removed => div()
                    .text_size(px(fs_xs()))
                    .font_family(FONT_MONO)
                    .text_color(rgb(live().red))
                    .line_through()
                    .whitespace_normal()
                    .child(text),
                DiffKind::Added => div()
                    .text_size(px(fs_xs()))
                    .font_family(FONT_MONO)
                    .text_color(rgb(live().green))
                    .whitespace_normal()
                    .child(text),
            }
        }))
}
