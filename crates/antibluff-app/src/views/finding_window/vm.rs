//! View-models for one finding under review and its background source-excerpt
//! loader.

use gpui_kit::{Div, SharedString};

use antibluff_ipc::{FindingDto, ItemLocation};

use crate::open_finding::{CodeLine, excerpt_from_source, finding_locus, read_code_excerpt};
use crate::views::ui::{live, status_chip};

pub(super) use super::helpers::{
    arrow_delta, confidence_percent, finding_list_label, lead_index, plain_text, stepped_index,
};

/// Which review bucket a single finding belongs to.
#[derive(Clone, Copy)]
pub(super) enum FindingKind {
    KnownCve,
    Vulnerability,
    Behavioural,
}

impl FindingKind {
    /// Classify a finding: known CVE first, other vulnerabilities next,
    /// everything else behavioural.
    pub(super) fn of(finding: &FindingDto) -> Self {
        if finding.is_known_cve() {
            Self::KnownCve
        } else if finding.is_vulnerability() {
            Self::Vulnerability
        } else {
            Self::Behavioural
        }
    }

    /// The colored chip the detail pane shows beside the severity.
    pub(super) fn chip(self) -> Div {
        match self {
            Self::KnownCve => status_chip(live().red, "Known CVE"),
            Self::Vulnerability => status_chip(live().red, "Vulnerability"),
            Self::Behavioural => status_chip(live().red, "Behavioural"),
        }
    }
}

/// One finding shaped for the window's panes: the text they render plus the
/// excerpt request that fills the evidence block.
pub(super) struct ReviewFinding {
    pub(super) severity: String,
    pub(super) title: String,
    pub(super) description: String,
    pub(super) remediation: Option<String>,
    pub(super) rule_id: String,
    pub(super) engine: String,
    pub(super) kind: FindingKind,
    pub(super) locus: String,
    pub(super) confidence: String,
    pub(super) relative_path: Option<String>,
    pub(super) start_line: Option<usize>,
    /// Install directory the excerpt is read from and that "Open in editor" uses.
    pub(super) source_root: String,
    /// What the excerpt loader needs. Reading the file can mean walking the
    /// package tree, so it runs off the UI thread after the window is open.
    pub(super) request: CodeRequest,
    pub(super) code: CodeState,
}

/// Inputs for reading one finding's source excerpt.
#[derive(Clone)]
pub(super) struct CodeRequest {
    source_root: String,
    relative_path: Option<String>,
    start_line: Option<usize>,
    end_line: Option<usize>,
    evidence_snippet: Option<String>,
}

/// Loaded excerpt for one finding.
#[derive(Clone)]
pub(super) struct CodeExcerptVm {
    pub(super) note: SharedString,
    pub(super) truncated: bool,
    pub(super) lines: Vec<RenderedCodeLine>,
}

/// The evidence block's state: the excerpt is still being read, or it is loaded.
#[derive(Clone)]
pub(super) enum CodeState {
    Loading,
    Ready(CodeExcerptVm),
}

impl CodeRequest {
    /// Read the excerpt from the installed file, falling back to the finding's
    /// embedded evidence snippet when the file cannot be read or was never
    /// reported. Lines become `SharedString`s so the UI thread only lays them out.
    pub(super) fn load(&self) -> CodeExcerptVm {
        let (lines, note, truncated) = match self.relative_path.as_deref() {
            Some(relative) => {
                match read_code_excerpt(
                    std::path::Path::new(&self.source_root),
                    relative,
                    self.start_line,
                    self.end_line,
                ) {
                    Ok(excerpt) => (excerpt.lines, excerpt.path, excerpt.truncated),
                    Err(err) => fallback_code(self, err),
                }
            }
            None => fallback_code(
                self,
                "The scan reported no source file for this issue.".into(),
            ),
        };
        CodeExcerptVm {
            note: SharedString::from(note),
            truncated,
            lines: lines
                .into_iter()
                .map(|line| RenderedCodeLine {
                    number_label: SharedString::from(format!("{}", line.number)),
                    text: SharedString::from(if line.text.is_empty() {
                        " ".to_string()
                    } else {
                        line.text
                    }),
                    highlighted: line.highlighted,
                })
                .collect(),
        }
    }
}

/// One row of the "Installed at" list in the window header.
pub(super) struct ReviewLocation {
    pub(super) path: String,
    pub(super) source_label: String,
}

impl ReviewLocation {
    /// One header row from an IPC location.
    pub(super) fn from_location(loc: &ItemLocation) -> Self {
        Self {
            path: loc.path.clone(),
            source_label: loc.source_label.clone(),
        }
    }
}

/// One source line pre-formatted for the excerpt block.
#[derive(Clone)]
pub(super) struct RenderedCodeLine {
    pub(super) number_label: SharedString,
    pub(super) text: SharedString,
    pub(super) highlighted: bool,
}

impl ReviewFinding {
    /// Build the display finding from the IPC DTO, anchored at the install
    /// directory its excerpt will be read from.
    pub(super) fn from_dto(location: &str, finding: &FindingDto) -> Self {
        let locus = finding_locus(
            finding.file_path.as_deref(),
            finding.start_line,
            finding.end_line,
        )
        .unwrap_or_else(|| "No source line".to_string());
        Self {
            severity: finding.severity.clone(),
            title: finding.title.clone(),
            description: if finding.description.trim().is_empty() {
                finding.title.clone()
            } else {
                plain_text(&finding.description)
            },
            remediation: finding.remediation.clone(),
            rule_id: finding.rule_id.clone(),
            engine: finding.engine.clone(),
            kind: FindingKind::of(finding),
            locus,
            confidence: finding.confidence.clone(),
            relative_path: finding.file_path.clone(),
            start_line: finding.start_line,
            source_root: location.to_string(),
            request: CodeRequest {
                source_root: location.to_string(),
                relative_path: finding.file_path.clone(),
                start_line: finding.start_line,
                end_line: finding.end_line,
                evidence_snippet: finding.evidence_snippet.clone(),
            },
            code: CodeState::Loading,
        }
    }
}

/// Serve the finding's embedded evidence snippet when the installed file could
/// not be read; lines keep the finding's start number and stay highlighted.
fn fallback_code(request: &CodeRequest, note: String) -> (Vec<CodeLine>, String, bool) {
    let snippet = request.evidence_snippet.as_deref().unwrap_or("");
    if snippet.trim().is_empty() {
        return (Vec::new(), note, false);
    }
    let start = request.start_line.unwrap_or(1);
    let excerpt = excerpt_from_source(note.clone(), snippet, Some(1), None);
    let lines = excerpt
        .lines
        .into_iter()
        .map(|mut line| {
            line.number = start + line.number - 1;
            line.highlighted = true;
            line
        })
        .collect();
    (lines, note, false)
}
