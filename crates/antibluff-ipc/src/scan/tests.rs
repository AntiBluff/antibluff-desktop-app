use super::*;

/// A finding DTO with only the kind-telling fields set.
fn finding(rule_id: &str, category: &str, engine: &str) -> FindingDto {
    FindingDto {
        rule_id: rule_id.to_string(),
        title: String::new(),
        description: String::new(),
        severity: "HIGH".to_string(),
        confidence: "HIGH".to_string(),
        category: category.to_string(),
        engine: engine.to_string(),
        file_path: None,
        start_line: None,
        end_line: None,
        evidence_snippet: None,
        cve_ids: Vec::new(),
        remediation: None,
    }
}

#[test]
fn cve_advisories_are_not_behavioral_hits() {
    assert!(finding("OSV-GHSA-9hjg-9r4m-mvj7", "known_cve", "osv_cve").is_known_cve());
    assert!(finding("OSV-PYSEC-2026-2275", "known_cve", "osv-cve").is_known_cve());
    assert!(!finding("OSV-MAL-2024-1", "malicious_advisory", "osv_cve").is_known_cve());
    assert!(
        !finding(
            "AST-TAINT-EXFIL-001",
            "credential_exfiltration",
            "ast_taint"
        )
        .is_known_cve()
    );
}
