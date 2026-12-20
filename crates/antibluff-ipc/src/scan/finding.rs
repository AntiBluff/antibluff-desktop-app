//! Individual scan finding DTO and finding-class predicates.

use serde::{Deserialize, Serialize};

/// One issue found inside a scanned artifact: which rule fired, how severe, and where.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindingDto {
    /// Rule identifier, e.g. `AST-TAINT-EXFIL-001` or an OSV advisory id.
    pub rule_id: String,
    /// Short human title shown in the findings list.
    pub title: String,
    /// What the rule detected and why it matters.
    pub description: String,
    /// `LOW` / `MEDIUM` / `HIGH` / `CRITICAL`.
    pub severity: String,
    /// How sure the engine is: `LOW` / `MEDIUM` / `HIGH`.
    pub confidence: String,
    /// Rule class, e.g. `known_cve`, `malicious_advisory`, `zero_day_vulnerability`.
    pub category: String,
    /// Stage that produced the finding (`osv_cve`, `ast_taint`, `llm_audit`, …).
    pub engine: String,
    /// File inside the artifact the finding points at, when there is one.
    pub file_path: Option<String>,
    /// 1-based line the evidence starts on, when known.
    pub start_line: Option<usize>,
    #[serde(default)]
    /// 1-based line the evidence ends on; `None` for single-line evidence.
    pub end_line: Option<usize>,
    #[serde(default)]
    /// Verbatim excerpt of the offending code, for the evidence pane.
    pub evidence_snippet: Option<String>,
    /// CVE/OSV ids backing the finding, when the rule is advisory-backed.
    pub cve_ids: Vec<String>,
    /// How to fix or mitigate the finding, when the rule carries advice.
    pub remediation: Option<String>,
}

impl FindingDto {
    /// Published vulnerability advisory (OSV / GHSA / PYSEC). Malicious-package
    /// advisories (`MAL-*`) stay on the behavioral side.
    #[must_use]
    pub fn is_known_cve(&self) -> bool {
        if self.category.eq_ignore_ascii_case("malicious_advisory") {
            return false;
        }
        if contains_ignore_ascii_case(&self.rule_id, "MAL-") {
            return false;
        }
        self.engine.eq_ignore_ascii_case("osv_cve")
            || self.engine.eq_ignore_ascii_case("osv-cve")
            || self.category.eq_ignore_ascii_case("known_cve")
            || self
                .rule_id
                .get(..4)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("OSV-"))
    }

    /// Code-level weakness without malicious intent (`zero_day_vulnerability`).
    /// The engine scores these in the vulnerability class, capped at low risk.
    #[must_use]
    pub fn is_vulnerability(&self) -> bool {
        self.category.eq_ignore_ascii_case("zero_day_vulnerability")
            || self.rule_id.starts_with("AST-ZERODAY-")
            || self.rule_id.starts_with("LLM-AUDIT-ZERO_DAY_")
    }
}

/// Byte-wise substring test that ignores ASCII case, without allocating.
fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    let needle = needle.as_bytes();
    if needle.is_empty() {
        return true;
    }
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle))
}
