//! Source-line excerpts and short `path:line` labels for findings.

use std::path::Path;

use super::resolve::resolve_finding_file;

/// Short `path:line` label for a finding. Paths keep the last two components.
#[must_use]
pub fn finding_locus(
    file_path: Option<&str>,
    start_line: Option<usize>,
    end_line: Option<usize>,
) -> Option<String> {
    let file = file_path.map(str::trim).filter(|path| !path.is_empty())?;
    let parts: Vec<&str> = file
        .split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .collect();
    let shown = if parts.len() >= 2 {
        format!("{}/{}", parts[parts.len() - 2], parts[parts.len() - 1])
    } else {
        parts.first().copied().unwrap_or(file).to_string()
    };
    Some(match (start_line, end_line) {
        (Some(start), Some(end)) if end > start => format!("{shown}:{start}-{end}"),
        (Some(start), _) if start > 0 => format!("{shown}:{start}"),
        _ => shown,
    })
}

/// One source line of an excerpt: its 1-based number, its text (tabs expanded
/// to spaces), and whether the finding blocks it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeLine {
    pub number: usize,
    pub text: String,
    pub highlighted: bool,
}

/// The resolved finding file plus the source lines shown around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeExcerpt {
    pub path: String,
    pub lines: Vec<CodeLine>,
    /// True when the highlighted range was longer than the window shows.
    pub truncated: bool,
}

/// Read the installed file around the finding, with a few lines of context.
pub fn read_code_excerpt(
    location: &Path,
    relative: &str,
    start_line: Option<usize>,
    end_line: Option<usize>,
) -> Result<CodeExcerpt, String> {
    let path = resolve_finding_file(location, relative)
        .ok_or_else(|| format!("Failed to find {relative} in the installed package"))?;
    let text = std::fs::read_to_string(&path)
        .map_err(|err| format!("Failed to read {}: {err}", path.display()))?;
    Ok(excerpt_from_source(
        path.display().to_string(),
        &text,
        start_line,
        end_line,
    ))
}

/// Build an excerpt from source text: highlight the finding's line range with
/// a few lines of context, cutting ranges longer than 80 lines (marked truncated).
#[must_use]
pub fn excerpt_from_source(
    path: String,
    text: &str,
    start_line: Option<usize>,
    end_line: Option<usize>,
) -> CodeExcerpt {
    let all: Vec<&str> = text.lines().collect();
    let start = start_line.unwrap_or(1).max(1);
    let end = end_line.unwrap_or(start).max(start);
    let last = all.len().max(1);
    let highlight_end = end.min(start.saturating_add(79)).min(last);
    let from = start.saturating_sub(6).max(1).min(last);
    let to = (highlight_end.saturating_add(8)).min(last).max(from);
    let lines = (from..=to)
        .map(|number| {
            let raw = all.get(number - 1).copied().unwrap_or("");
            CodeLine {
                number,
                text: raw.replace('\t', "    "),
                highlighted: (start..=highlight_end).contains(&number),
            }
        })
        .collect();
    CodeExcerpt {
        path,
        lines,
        truncated: highlight_end < end.min(last),
    }
}
