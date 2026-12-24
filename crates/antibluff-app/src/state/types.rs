//! Progress snapshots, model catalogs, and the skills-folder display snapshot
//! carried inside [`super::runtime::RuntimeAppState`].

use std::collections::BTreeSet;

use super::runtime::SharedAppState;

/// Live progress for the running scan session, shown in the footer.
#[derive(Debug, Clone)]
pub struct ActiveScanProgress {
    /// What started the session: a view action, the shim, or `scheduled_audit`.
    pub trigger_source: String,
    /// One-line summary of everything the session is scanning.
    pub target_summary: String,
    /// The pipeline stage now running, `queued` before the first job starts.
    pub stage: String,
    /// Whole-session progress from 0 to 100.
    pub progress_pct: u8,
    /// The status line for the banner.
    pub message: String,
    /// The batch position or target being scanned right now, when one is active.
    pub current_item: Option<String>,
    /// Findings already reported before the job finished.
    pub partial_findings_count: usize,
}

/// Live disk-rescan status shown in the bottom bar.
#[derive(Debug, Clone)]
pub struct DiscoveryProgress {
    /// Whole-walk progress from 0 to 100.
    pub progress_pct: u8,
    /// The folder the walker is in right now.
    pub folder: String,
    /// Items found so far on this walk.
    pub found: usize,
}

/// What the Settings model dropdown knows about one auditor's endpoint: the
/// models its provider listed for the configured URL and key. Runtime only —
/// refetched on demand, never persisted.
#[derive(Default, Clone)]
pub struct ModelCatalog {
    /// Model ids the provider's models endpoint listed, sorted. Empty until a
    /// fetch succeeds.
    pub ids: Vec<String>,
    /// Why the list may be unusable right now: a fetch in flight, or its
    /// error line.
    pub status: Option<String>,
    /// The endpoint and key the current list was fetched for
    /// (`"<url>|<key>"`), so a change in either triggers a refetch.
    pub fetched_for: String,
    /// One fetch at a time.
    pub fetching: bool,
}

/// Live readiness state of one probed local model server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalServerStatus {
    /// Server responded with at least one model and is ready to serve.
    Ready,
    /// Server is reachable on loopback but requires a Bearer API key (HTTP 401/403).
    AuthRequired,
    /// Server responded but listed no usable models or returned an unexpected status.
    NoModels(String),
    /// Could not connect within the local probe timeout.
    Offline,
}

/// Probe result for one well-known local model server (`:11434` or `:1337`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalServerProbe {
    /// Display name for the server row.
    pub label: String,
    /// Base URL applied when the user selects this server.
    pub base_url: String,
    /// Protocol for Jev (`"systemone"` or `"openai"`); empty for the generative LLM.
    pub protocol: String,
    /// Readiness status reported by the probe.
    pub status: LocalServerStatus,
    /// Sorted, deduplicated model IDs returned by the server.
    pub models: Vec<String>,
    /// Recommended model chosen from `models`.
    pub recommended_model: Option<String>,
    /// True when the probe confirmed a decision model (e.g., `tev1`).
    pub has_decision_model: bool,
    /// Round-trip probe latency in milliseconds when the server responded.
    pub latency_ms: Option<u64>,
}

/// Runtime snapshot of local model server auto-discovery in Settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalServersSnapshot {
    /// True while a background probe pass is in flight.
    pub probing: bool,
    /// True once at least one probe pass has been started this session.
    pub probed_once: bool,
    /// Probe result for the local Jev / Ollama server (`127.0.0.1:11434`).
    pub jev_server: Option<LocalServerProbe>,
    /// Probe result for the local OpenAI-compatible server (`127.0.0.1:1337`).
    pub llm_server: Option<LocalServerProbe>,
}

/// One skill folder the Settings card lists: what the engine's loader found,
/// plus the toggle state the config records. Runtime only — the folder on disk
/// is the source of truth, this is a display snapshot.
#[derive(Clone)]
pub struct SkillsSnapshotEntry {
    /// The folder name — the id `load_skill` resolves.
    pub id: String,
    /// Frontmatter display name.
    pub name: String,
    /// The one-line "when to use me" the agent's catalog prints.
    pub description: String,
    /// Frontmatter ecosystem hints, informational.
    pub ecosystems: Vec<String>,
    /// Which payloads the folder carries, shown as badges.
    pub has_questions: bool,
    pub has_context: bool,
    pub rule_files: usize,
    /// The config's opt-out: a disabled skill is still listed, its engine
    /// effects are not.
    pub disabled: bool,
}

/// The Settings card's view of the skills folder: every loadable skill (the
/// disabled ones included, marked), the loader's warnings, and the digest the
/// engine keys its caches on. Built on a background thread, never on render.
#[derive(Clone, Default)]
pub struct SkillsSnapshot {
    pub entries: Vec<SkillsSnapshotEntry>,
    pub warnings: Vec<String>,
    /// sha256 of the active (non-disabled) skills; empty when none.
    pub digest: String,
}

/// Rebuild the Settings card's skills snapshot from the folder on disk and
/// the config's opt-outs. Run on a calling thread that may block — startup,
/// the apply flow, the card's Reload — never the UI thread. The unfiltered
/// pass supplies the listing (disabled skills included and marked); the
/// engine's own view (disabled ids excluded) supplies the digest the
/// caches key on, so the card shows exactly the epoch the next scan runs.
pub fn refresh_skills_snapshot(state: &SharedAppState) {
    let disabled = state
        .lock()
        .map(|guard| guard.config.skill_settings.disabled.clone())
        .unwrap_or_default();
    let dir = antibluff_ipc::antibluff_skills_dir();
    let listed = antibluff_skills::load_skills_dir(&dir, &BTreeSet::new());
    let engine_digest = if disabled.is_empty() {
        listed.digest
    } else {
        antibluff_skills::load_skills_dir(&dir, &disabled).digest
    };
    let snapshot = SkillsSnapshot {
        entries: listed
            .skills
            .values()
            .map(|skill| SkillsSnapshotEntry {
                id: skill.id.clone(),
                name: skill.name.clone(),
                description: skill.description.clone(),
                ecosystems: skill.ecosystems.clone(),
                has_questions: !skill.payloads.jev_questions.is_empty(),
                has_context: !skill.payloads.context.trust_models.is_empty()
                    || !skill.payloads.context.project_types.is_empty(),
                rule_files: skill.payloads.yara_rule_files.len(),
                disabled: disabled.contains(&skill.id),
            })
            .collect(),
        warnings: listed.warnings,
        digest: engine_digest,
    };
    if let Ok(mut guard) = state.lock() {
        guard.skills_snapshot = Some(snapshot);
    }
}
