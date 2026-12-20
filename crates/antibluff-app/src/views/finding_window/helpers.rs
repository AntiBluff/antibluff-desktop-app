//! Pure text, classification, and keyboard-selection helpers for the finding
//! review window.

use antibluff_ipc::{FindingDto, primary_finding};

/// Advisory bodies arrive as flattened markdown (`### Summary A **Gzip
/// Bomb** in `node-tar` …`). Drop the markup so the text reads as prose.
pub(super) fn plain_text(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len());
    for token in markdown.split_whitespace() {
        // Heading markers and horizontal rules stand alone as tokens.
        if token.chars().all(|ch| ch == '#') || token.chars().all(|ch| matches!(ch, '-' | '*')) {
            if !out.is_empty()
                && !out.ends_with(['.', ':', '!', '?', '—', '–', '-'])
                && token.starts_with('#')
            {
                out.push('.');
            }
            continue;
        }
        let cleaned: String = token
            .chars()
            .filter(|ch| !matches!(ch, '`' | '*'))
            .collect();
        let cleaned = cleaned.trim_matches('_');
        if cleaned.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(cleaned);
    }
    out
}

/// The row the window opens on: the primary finding's position, matched by
/// rule, path, line, and title — the first row when nothing matches.
pub(super) fn lead_index(findings: &[FindingDto]) -> usize {
    let Some(lead) = primary_finding(findings) else {
        return 0;
    };
    findings
        .iter()
        .position(|finding| {
            finding.rule_id == lead.rule_id
                && finding.start_line == lead.start_line
                && finding.file_path == lead.file_path
                && finding.title == lead.title
        })
        .unwrap_or(0)
}

/// Advisory titles look like `GHSA-… in tar@6.2.1 (bundled/declared dependency)`.
/// The list shows the id and the package; other titles stay intact.
pub(super) fn finding_list_label(title: &str) -> (String, String) {
    let Some((head, rest)) = title.split_once(" in ") else {
        return (title.to_string(), String::new());
    };
    let looks_like_id = !head.contains(' ')
        && head.contains('-')
        && head
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_uppercase());
    if !looks_like_id {
        return (title.to_string(), String::new());
    }
    let package = rest.split(" (").next().unwrap_or(rest).trim();
    if package.is_empty() {
        return (title.to_string(), String::new());
    }
    (head.to_string(), package.to_string())
}

/// Map a finding's confidence onto a percentage. High, medium, and low are the
/// engine's labels; a numeric string is kept as-is.
pub(super) fn confidence_percent(raw: &str) -> Option<u8> {
    let raw = raw.trim().trim_end_matches('%');
    if let Ok(value) = raw.parse::<u8>() {
        return Some(value.min(100));
    }
    match raw.to_ascii_uppercase().as_str() {
        "HIGH" => Some(90),
        "MEDIUM" | "MODERATE" => Some(70),
        "LOW" => Some(40),
        _ => None,
    }
}

/// Unmodified Up and Down. Shift is allowed; command, control, and option stay free.
pub(super) fn arrow_delta(event: &gpui_kit::KeyDownEvent) -> Option<isize> {
    let mods = &event.keystroke.modifiers;
    if mods.control || mods.alt || mods.platform || mods.function {
        return None;
    }
    match event.keystroke.key.as_str() {
        "up" => Some(-1),
        "down" => Some(1),
        _ => None,
    }
}

/// The next row in a list of `len`, or nothing when the key would not move.
pub(super) fn stepped_index(current: usize, len: usize, delta: isize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let next = (current as isize + delta).clamp(0, len as isize - 1) as usize;
    (next != current).then_some(next)
}
