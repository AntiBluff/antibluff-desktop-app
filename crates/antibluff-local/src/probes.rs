//! Live connection probes for the configured Stage-4 auditors.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use antibluff_core::{
    ArtifactFile, Ecosystem, ExtractedArtifact, FileKind, SuspiciousSlice, TargetSpec,
};
use antibluff_engine::ScanPipeline;
use antibluff_ipc::{APP_NAME_SLUG, is_local_endpoint};
use serde_json::{Value, json};

/// The result of one auditor's connection probe.
#[derive(Debug, Clone)]
pub struct AuditorProbe {
    /// "Jev" or "Generative LLM" (what the settings UI names the row).
    pub auditor: &'static str,
    /// Whether the app's settings configure this auditor at all.
    pub configured: bool,
    /// Whether the probe request was answered.
    pub ok: bool,
    /// The model the probe was sent to.
    pub model: String,
    /// Success detail or the failure reason.
    pub message: String,
    /// Wall-clock duration of the probe request in milliseconds.
    pub latency_ms: u64,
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
        latency_ms: 0,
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
    let started = Instant::now();
    let round = jev.audit_units(&package, &[unit]).await;
    let latency_ms = started.elapsed().as_millis() as u64;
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
                .as_deref()
                .map(format_probe_error)
                .unwrap_or_else(|| "The probe request failed.".to_string())
        },
        latency_ms,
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
    let started = Instant::now();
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
    let latency_ms = started.elapsed().as_millis() as u64;
    let message = if outcome.completed {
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
        diagnose_llm_failure(llm.config()).await
    };
    AuditorProbe {
        auditor: "Generative LLM",
        configured: true,
        ok: outcome.completed,
        model,
        message,
        latency_ms,
        requests: outcome.usage.requests,
        input_tokens: outcome.usage.input_tokens,
        output_tokens: outcome.usage.output_tokens,
    }
}

/// Extract a concise error message from an HTTP response body (JSON error object or raw text).
fn extract_error_detail(body: &str) -> Option<String> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(doc) = serde_json::from_str::<Value>(trimmed) {
        let extracted = doc
            .get("error")
            .and_then(|err| {
                err.get("message")
                    .and_then(Value::as_str)
                    .or_else(|| err.as_str())
            })
            .or_else(|| doc.get("detail").and_then(Value::as_str))
            .or_else(|| doc.get("message").and_then(Value::as_str));
        if let Some(msg) = extracted.map(str::trim).filter(|msg| !msg.is_empty()) {
            return Some(truncate_single_line(msg, 140));
        }
    }
    Some(truncate_single_line(trimmed, 140))
}

/// Collapse whitespace to single spaces and cap length for compact status UI display.
fn truncate_single_line(text: &str, max_chars: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= max_chars {
        collapsed
    } else {
        let mut out: String = collapsed.chars().take(max_chars).collect();
        out.push_str("...");
        out
    }
}

/// Format an HTTP status code with canonical reason phrase and concise response detail.
pub(crate) fn format_http_status_error(status: u16, body: &str) -> String {
    let reason = reqwest::StatusCode::from_u16(status)
        .ok()
        .and_then(|code| code.canonical_reason());
    let prefix = match reason {
        Some(r) => format!("HTTP {status} {r}"),
        None => format!("HTTP {status}"),
    };
    match extract_error_detail(body) {
        Some(detail) => format!("{prefix}: {detail}"),
        None => prefix,
    }
}

/// Normalize a raw auditor error string (such as `"HTTP 401: {...}"`) into a concise UI message.
pub(crate) fn format_probe_error(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("HTTP ") {
        let (code_str, body) = match rest.split_once(':') {
            Some((left, right)) => (left.trim(), right.trim()),
            None => (rest.trim(), ""),
        };
        if let Ok(status) = code_str.parse::<u16>() {
            return format_http_status_error(status, body);
        }
    }
    truncate_single_line(trimmed, 160)
}

/// Run a minimal diagnostic chat-completions request when `LlmAuditor::audit_slices_detailed`
/// fails, so the Settings UI surfaces the exact HTTP status code or transport error.
async fn diagnose_llm_failure(config: &antibluff_llm::LlmConfig) -> String {
    let mut builder =
        reqwest::Client::builder().timeout(Duration::from_secs(config.timeout_secs.clamp(1, 10)));
    if is_local_endpoint(&config.base_url) {
        builder = builder.no_proxy();
    }
    let client = match builder.build() {
        Ok(client) => client,
        Err(err) => {
            return format!(
                "HTTP client error: {}",
                truncate_single_line(&err.to_string(), 120)
            );
        }
    };
    let mut req = client.post(&config.base_url).json(&json!({
        "model": config.model,
        "messages": [{"role": "user", "content": "ping"}],
        "max_tokens": 1,
    }));
    if let Some(key) = config
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty())
    {
        req = req.bearer_auth(key);
    }
    match req.send().await {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            if (200..300).contains(&status) {
                "HTTP 200 but response was not valid audit JSON (check model compatibility)."
                    .to_string()
            } else {
                format_http_status_error(status, &body)
            }
        }
        Err(err) => {
            if err.is_timeout() {
                "Request timed out.".to_string()
            } else if err.is_connect() {
                "Connection failed (endpoint unreachable).".to_string()
            } else {
                truncate_single_line(&err.to_string(), 160)
            }
        }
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
