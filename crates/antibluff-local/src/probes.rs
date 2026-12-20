//! Live connection probes for the configured Stage-4 auditors.

use std::collections::BTreeMap;

use antibluff_core::{
    ArtifactFile, Ecosystem, ExtractedArtifact, FileKind, SuspiciousSlice, TargetSpec,
};
use antibluff_engine::ScanPipeline;
use antibluff_ipc::APP_NAME_SLUG;

/// The result of one auditor's connection probe.
#[derive(Debug, Clone)]
pub struct AuditorProbe {
    /// "Jev" or "Generative LLM" — what the settings UI names the row.
    pub auditor: &'static str,
    /// Whether the app's settings configure this auditor at all.
    pub configured: bool,
    /// Whether the probe request was answered.
    pub ok: bool,
    /// The model the probe was sent to.
    pub model: String,
    /// Success detail or the failure reason.
    pub message: String,
    /// Live spend of the probe request.
    pub requests: u64,
    /// Input tokens the probe spent.
    pub input_tokens: u64,
    /// Output tokens the probe spent.
    pub output_tokens: u64,
}

/// One tiny code unit for the probes: small enough to cost a few hundred tokens.
const PROBE_CODE: &str = "module.exports = function add(a, b) { return a + b; };\n";

fn unconfigured_probe(auditor: &'static str, model: String, message: &str) -> AuditorProbe {
    AuditorProbe {
        auditor,
        configured: false,
        ok: false,
        model,
        message: message.to_string(),
        requests: 0,
        input_tokens: 0,
        output_tokens: 0,
    }
}

/// One connection probe of the Jev auditor through the same audit-units path scans use.
pub(crate) async fn test_jev(pipeline: &ScanPipeline) -> AuditorProbe {
    let jev = &pipeline.jev_auditor;
    let model = jev.config().model.clone();
    if !jev.is_enabled() {
        return unconfigured_probe("Jev", model, "Not configured. Stage 4 runs without Jev.");
    }
    let context = antibluff_llm::build_project_context(
        Ecosystem::Npm,
        &probe_artifact(),
        None,
        &[],
        &[],
        &antibluff_llm::prompts::ContextTextOverrides::default(),
    );
    let package = antibluff_llm::jev::PackageState::new(
        &format!("{APP_NAME_SLUG}-connection-test"),
        "1.0.0",
        &context,
    );
    let unit = antibluff_llm::jev::AuditUnit {
        id: "probe".to_string(),
        file_path: "probe.js".to_string(),
        language: "javascript".to_string(),
        start_line: 1,
        end_line: 1,
        trigger_reason: "connection test".to_string(),
        sources: Vec::new(),
        sinks: Vec::new(),
        code: PROBE_CODE.to_string(),
        code_truncated: false,
        strong_static_linked: false,
        swept: false,
    };
    let round = jev.audit_units(&package, &[unit]).await;
    let ok = round.failed_requests == 0 && round.first_error.is_none();
    AuditorProbe {
        auditor: "Jev",
        configured: true,
        ok,
        model,
        message: if ok {
            format!(
                "Answered ({} request(s), verdict {:?}).",
                round.requests,
                round.outcome()
            )
        } else {
            round
                .first_error
                .unwrap_or_else(|| "The probe request failed.".to_string())
        },
        requests: round.requests.saturating_sub(round.cache_hits),
        input_tokens: round.input_tokens,
        output_tokens: round.output_tokens,
    }
}

/// One connection probe of the generative auditor through the same slice-audit path scans use.
pub(crate) async fn test_llm(pipeline: &ScanPipeline) -> AuditorProbe {
    let llm = &pipeline.llm_auditor;
    let model = llm.config().model.clone();
    if !llm.is_enabled() {
        return unconfigured_probe(
            "Generative LLM",
            model,
            "Not configured. Escalations run without the generative auditor.",
        );
    }
    let slice = SuspiciousSlice {
        id: "probe".to_string(),
        file_path: "probe.js".to_string(),
        language: "javascript".to_string(),
        trigger_reason: "connection test".to_string(),
        sources: Vec::new(),
        sinks: Vec::new(),
        start_line: 1,
        end_line: 1,
        code: PROBE_CODE.to_string(),
    };
    let outcome = llm
        .audit_slices_detailed(
            Ecosystem::Npm,
            &format!("{APP_NAME_SLUG}-connection-test"),
            "1.0.0",
            None,
            None,
            &[],
            &[slice],
        )
        .await;
    AuditorProbe {
        auditor: "Generative LLM",
        configured: true,
        ok: outcome.completed,
        model,
        message: if outcome.completed {
            format!(
                "Answered ({} slice verdict(s), {} benign).",
                outcome.slice_verdicts.len(),
                outcome
                    .slice_verdicts
                    .iter()
                    .filter(|v| !v.is_malicious_or_vulnerable)
                    .count()
            )
        } else {
            "The audit request did not complete. Check the base URL, key and model.".to_string()
        },
        requests: outcome.usage.requests,
        input_tokens: outcome.usage.input_tokens,
        output_tokens: outcome.usage.output_tokens,
    }
}

/// A synthetic one-file artifact for the probes' project context.
fn probe_artifact() -> ExtractedArtifact {
    let dir = std::env::temp_dir().join(format!("{APP_NAME_SLUG}-probe-artifact"));
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("index.js");
    let _ = std::fs::write(&file, PROBE_CODE);
    ExtractedArtifact {
        // The literal below is a known-good spec; failing to parse it is a bug.
        target: TargetSpec::parse(&format!("npm:{APP_NAME_SLUG}-connection-test"))
            .expect("the constant probe spec parses"),
        resolved_name: format!("{APP_NAME_SLUG}-connection-test"),
        resolved_version: "1.0.0".to_string(),
        download_urls: Vec::new(),
        archive_sha256: String::new(),
        extract_dir: dir,
        files: vec![ArtifactFile {
            relative_path: "index.js".to_string(),
            absolute_path: file,
            size_bytes: PROBE_CODE.len() as u64,
            sha256: String::new(),
            kind: FileKind::JavaScript,
        }],
        dependencies: Vec::new(),
        metadata: BTreeMap::new(),
    }
}
