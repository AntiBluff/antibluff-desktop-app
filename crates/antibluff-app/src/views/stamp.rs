//! Change detection for the poll loop: a digest of every field the window paints
//! that background threads mutate.

use crate::state::RuntimeAppState;

/// Fields the window paints that background threads mutate (scan SSE, discovery).
/// The poll loop notifies only when this changes, so an idle inventory list is
/// not rebuilt several times a second while the user scrolls.
#[derive(Clone, PartialEq, Eq, Default)]
pub(super) struct LiveUiStamp {
    pub(super) banner: String,
    pub(super) cli_shims: bool,
    pub(super) ext_guard: bool,
    /// The engine row and the settings switches follow the configured auditors.
    pub(super) stage4_jev: bool,
    pub(super) stage4_llm: bool,
    pub(super) audit_enabled: bool,
    pub(super) audit_minutes: u16,
    pub(super) audit_error: String,
    /// The release the update card is advertising, folded with the check
    /// state, so a poll landing in the background repaints the card.
    pub(super) update_mix: u64,
    pub(super) watched_folders_len: usize,
    pub(super) scan_pct: Option<u8>,
    pub(super) scan_stage: String,
    pub(super) scan_item: String,
    pub(super) discovery_pct: Option<u8>,
    pub(super) discovery_folder: String,
    pub(super) discovery_found: usize,
    pub(super) scan_findings: usize,
    pub(super) busy: bool,
    pub(super) inventory_settled: bool,
    pub(super) discovered_len: usize,
    /// Low bits are sources currently loading; high bits are sources already loaded.
    pub(super) source_bits: u32,
    /// Bitmask of enabled ecosystems in [`crate::discovery::INVENTORY_SOURCES`].
    pub(super) inventory_sources_bits: u16,
    pub(super) verdict_mix: u64,
    pub(super) recent_len: usize,
    pub(super) recent_head: Option<uuid::Uuid>,
    pub(super) log_len: usize,
    /// Live queue positions across every session, so row marks follow scans
    /// running behind the front session too.
    pub(super) queue_mix: u64,
    /// Digest of both model catalogs: a fetch landing (loading → listed, or a
    /// new list) repaints the window, so an open Models dropdown shows its
    /// rows without waiting for the next interaction.
    pub(super) model_catalogs_mix: u64,
    /// Digest of local model server auto-discovery probes (`:11434` & `:1337`),
    /// so readiness chips and model counts repaint as soon as a probe lands.
    pub(super) local_servers_mix: u64,
    /// Digest of the tracked price snapshot: a refresh landing (a new
    /// fetched-at, or the first snapshot at all) repaints the Usage card's
    /// estimated cost.
    pub(super) live_prices_mix: u64,
    /// Digest of the detection-skills snapshot: a background refresh landing
    /// (startup, an apply, the card's Reload) repaints the Skills card and
    /// the settings rail's count.
    pub(super) skills_mix: u64,
}

/// One FNV-1a step: folds `value` into `acc`.
fn mix(acc: u64, value: u64) -> u64 {
    acc.wrapping_mul(16777619).wrapping_add(value)
}

/// Bitmask of enabled ecosystems in [`crate::discovery::INVENTORY_SOURCES`] order.
pub(super) fn inventory_sources_bits(settings: &antibluff_ipc::InventorySettings) -> u16 {
    let mut bits = 0u16;
    for (index, (_, kind)) in crate::discovery::INVENTORY_SOURCES.iter().enumerate() {
        if settings.is_enabled(*kind) {
            bits |= 1 << index;
        }
    }
    bits
}

/// Reads the runtime state into the digest the poll loop compares against.
pub(super) fn live_ui_stamp(state: &RuntimeAppState) -> LiveUiStamp {
    let mut verdict_mix = state.discovered_items.len() as u64;
    for item in &state.discovered_items {
        let mut verdict_hash = item.findings.len() as u64;
        if let Some(verdict) = &item.last_verdict {
            for byte in verdict.bytes() {
                verdict_hash = verdict_hash.wrapping_mul(131).wrapping_add(u64::from(byte));
            }
        }
        verdict_mix = mix(
            verdict_mix,
            verdict_hash
                .wrapping_add(item.last_risk_score.unwrap_or(0) as u64)
                .wrapping_add(
                    item.last_scanned_at
                        .map_or(0, |dt| dt.timestamp().cast_unsigned()),
                ),
        );
    }
    let scan = state.active_scan.as_ref();
    // Each session's queue position: how far it has run, what is left, and
    // whether its head job is live. Row marks flip on these, including for a
    // session whose progress never reaches the activity card.
    let mut queue_mix = state.scan_sessions.len() as u64;
    for session in &state.scan_sessions {
        queue_mix = mix(queue_mix, (session.completed + session.failed) as u64);
        queue_mix = mix(queue_mix, session.remaining_jobs.len() as u64);
        queue_mix = mix(queue_mix, u64::from(session.in_flight_job_id.is_some()));
        queue_mix = mix(queue_mix, u64::from(session.progress.is_some()));
    }
    // The model dropdowns' catalogs: what the last fetch listed, and whether
    // one is in flight — the digest changes when a fetch lands, which is
    // exactly when the Settings dropdowns need a repaint.
    let mut model_catalogs_mix = 0u64;
    for catalog in [&state.jev_models, &state.llm_models] {
        model_catalogs_mix = mix(model_catalogs_mix, catalog.ids.len() as u64);
        model_catalogs_mix = mix(model_catalogs_mix, u64::from(catalog.fetching));
        for id in &catalog.ids {
            for byte in id.bytes() {
                model_catalogs_mix = model_catalogs_mix
                    .wrapping_mul(131)
                    .wrapping_add(u64::from(byte));
            }
        }
        if let Some(status) = &catalog.status {
            for byte in status.bytes() {
                model_catalogs_mix = model_catalogs_mix
                    .wrapping_mul(131)
                    .wrapping_add(u64::from(byte));
            }
        }
    }
    // Local model server auto-discovery: probing flag plus each probed server's
    // status, latency, and discovered models so the Settings card repaints when
    // background discovery lands.
    let mut local_servers_mix = mix(
        u64::from(state.local_servers.probing),
        u64::from(state.local_servers.probed_once),
    );
    for probe in [
        state.local_servers.jev_server.as_ref(),
        state.local_servers.llm_server.as_ref(),
    ] {
        local_servers_mix = mix(local_servers_mix, u64::from(probe.is_some()));
        if let Some(probe) = probe {
            let status_tag: u64 = match &probe.status {
                crate::state::LocalServerStatus::Ready => 1,
                crate::state::LocalServerStatus::AuthRequired => 2,
                crate::state::LocalServerStatus::NoModels(_) => 3,
                crate::state::LocalServerStatus::Offline => 4,
            };
            local_servers_mix = mix(local_servers_mix, status_tag);
            local_servers_mix = mix(local_servers_mix, probe.models.len() as u64);
            local_servers_mix = mix(local_servers_mix, u64::from(probe.has_decision_model));
            local_servers_mix = mix(local_servers_mix, probe.latency_ms.unwrap_or(0));
            if let Some(rec) = &probe.recommended_model {
                for byte in rec.bytes() {
                    local_servers_mix = local_servers_mix
                        .wrapping_mul(131)
                        .wrapping_add(u64::from(byte));
                }
            }
            if let crate::state::LocalServerStatus::NoModels(msg) = &probe.status {
                for byte in msg.bytes() {
                    local_servers_mix = local_servers_mix
                        .wrapping_mul(131)
                        .wrapping_add(u64::from(byte));
                }
            }
        }
    }
    // The update card: the advertised release's version, url, and title, the
    // automatic-updates toggle, plus the in-flight and error lines, so a
    // background poll landing or a toggle flip repaints it.
    let mut update_mix = u64::from(state.update_in_flight);
    update_mix = mix(update_mix, u64::from(state.config.auto_update_enabled));
    if let Some(update) = &state.config.available_update {
        for field in [
            update.version.bytes(),
            update.url.bytes(),
            update.notes.bytes(),
        ] {
            for byte in field {
                update_mix = update_mix.wrapping_mul(131).wrapping_add(u64::from(byte));
            }
        }
    }
    for byte in state.update_error.bytes() {
        update_mix = update_mix.wrapping_mul(131).wrapping_add(u64::from(byte));
    }
    // The tracked price snapshot: whether one is loaded, how many models it
    // prices, and the moment it was fetched — the digest changes when a
    // refresh lands, which is exactly when the Usage card's cost figure
    // needs a repaint.
    let mut live_prices_mix = u64::from(state.live_prices.is_some());
    if let Some(prices) = &state.live_prices {
        live_prices_mix = mix(live_prices_mix, prices.len() as u64);
        for byte in prices.fetched_at.bytes() {
            live_prices_mix = live_prices_mix
                .wrapping_mul(131)
                .wrapping_add(u64::from(byte));
        }
    }
    // The detection-skills snapshot: the entry set with its toggle states,
    // the loader's warnings, and the digest — a background refresh landing
    // (startup, apply, the card's Reload) repaints the Skills card and the
    // settings rail's count.
    let mut skills_mix = u64::from(state.skills_snapshot.is_some());
    if let Some(skills) = &state.skills_snapshot {
        skills_mix = mix(skills_mix, skills.entries.len() as u64);
        skills_mix = mix(skills_mix, skills.warnings.len() as u64);
        for entry in &skills.entries {
            skills_mix = mix(skills_mix, u64::from(entry.disabled));
            skills_mix = mix(skills_mix, entry.rule_files as u64);
            for byte in entry.id.bytes() {
                skills_mix = skills_mix.wrapping_mul(131).wrapping_add(u64::from(byte));
            }
        }
        for byte in skills.digest.bytes() {
            skills_mix = skills_mix.wrapping_mul(131).wrapping_add(u64::from(byte));
        }
    }
    LiveUiStamp {
        banner: state.status_banner.clone(),
        cli_shims: state.config.cli_shims_enabled,
        ext_guard: state.config.browser_ext_guard_enabled,
        stage4_jev: state.config.jev_settings.is_configured(),
        stage4_llm: state.config.llm_settings.is_configured(),
        audit_enabled: state.config.scheduled_audit_enabled,
        audit_minutes: state.config.scheduled_audit_minutes,
        audit_error: state.audit_schedule_error.clone(),
        update_mix,
        watched_folders_len: state.config.watched_folders.len(),
        scan_pct: scan.map(|s| s.progress_pct),
        scan_stage: scan.map(|s| s.stage.clone()).unwrap_or_default(),
        scan_item: scan
            .and_then(|s| s.current_item.clone())
            .unwrap_or_default(),
        discovery_pct: state.discovery.as_ref().map(|d| d.progress_pct),
        discovery_folder: state
            .discovery
            .as_ref()
            .map(|d| d.folder.clone())
            .unwrap_or_default(),
        discovery_found: state.discovery.as_ref().map(|d| d.found).unwrap_or(0),
        scan_findings: scan.map(|s| s.partial_findings_count).unwrap_or(0),
        busy: state.scan_busy,
        inventory_settled: state.inventory_settled,
        discovered_len: state.discovered_items.len(),
        source_bits: state.source_bits(),
        inventory_sources_bits: inventory_sources_bits(&state.config.inventory_settings),
        verdict_mix,
        recent_len: state.recent_scans.len(),
        recent_head: state.recent_scans.first().map(|s| s.id),
        log_len: state.interception_log.len(),
        queue_mix,
        model_catalogs_mix,
        local_servers_mix,
        live_prices_mix,
        skills_mix,
    }
}
