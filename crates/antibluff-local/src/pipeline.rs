//! Constructing a [`ScanPipeline`] from explicit [`EngineSettings`].

use antibluff_engine::ScanPipeline;
use antibluff_fetch::FetchConfig;
use anyhow::Result;

use crate::config::EngineSettings;
use crate::prompts::{
    context_overrides, jev_question_arrangement, jev_question_overrides, llm_prompt_overrides,
};

/// Build the pipeline from explicit settings. No environment variable is consulted: the app
/// owns Stage 4 through `JevSettings`/`LlmSettings`/`PromptSettings`; unset means the
/// audit stage is off and scans run offline-deterministic.
pub(crate) fn build_pipeline(
    settings: &EngineSettings,
    force_refresh: bool,
) -> Result<ScanPipeline> {
    let fetch_cfg = FetchConfig {
        cache_dir: settings.cache_dir.join("artifacts"),
        force_refresh,
        ..FetchConfig::default()
    };
    let binary_cfg = antibluff_binary::BinaryScanConfig::default();
    let llm_cfg = antibluff_llm::LlmConfig::from_settings(
        !settings.llm.is_configured(),
        &settings.llm.base_url,
        settings.llm.api_key.as_deref(),
        &settings.llm.model,
        settings.llm.temperature,
        6,
        settings.llm.timeout_secs,
        settings.llm.reasoning_effort.as_deref(),
        settings.llm.max_tokens,
    )
    .with_prompts(llm_prompt_overrides(&settings.prompts));
    let pipeline = ScanPipeline::new(fetch_cfg, binary_cfg, llm_cfg, None)?;

    let jev_cfg = antibluff_llm::jev::JevConfig::from_settings(
        settings.jev.is_configured(),
        settings.jev.base_url.clone(),
        settings.jev.api_key.clone(),
        settings.jev.model.clone(),
        // The chat protocol's sampling temperature; SystemOne sends no
        // sampling parameters, so the value only applies under `openai`.
        settings.jev.temperature,
        settings.jev.concurrency.max(1) as usize,
        settings.jev.max_slices.max(1) as usize,
        settings.jev.sweep_budget_chars as usize,
        settings.jev.timeout_secs.max(1),
        settings.jev.round_timeout_secs.max(1),
        settings.jev.corroborate_static_above,
        settings.jev.corroborate_manifest_above,
        settings.jev.corroborate_llm_above,
        true,
    )
    // The wire protocol the endpoint speaks: `systemone` (the calibrated
    // native protocol) or `openai` (any OpenAI-compatible chat endpoint, whose
    // self-reported probabilities are uncalibrated against the cuts above).
    .with_protocol(antibluff_llm::jev::JevProtocol::from_name(
        settings.jev.protocol_name(),
    ))
    .with_questions(jev_question_overrides(&settings.prompts))
    .with_arrangement(jev_question_arrangement(&settings.prompts))
    .with_context(context_overrides(&settings.prompts.context));

    // The agentic auditor is the app's default Stage-4 method: every package the
    // referral gate selects (any non-CVE rule firing) gets a tool-driven deep audit
    // that reads files, searches, decodes payloads, and can trigger binary triage or
    // Ghidra. It reuses the generative auditor's connection settings (endpoint, key,
    // model) and keeps the engine's loop budgets (16 rounds / 24 tool calls / 600 s);
    // temperature is pinned to 0.0 for deterministic adjudication, independent of the
    // generative auditor's sampling setting. When the settings are unconfigured the
    // agent stays disabled and Stage 4 falls back to the Jev questioner below — the
    // engine dispatches whichever auditor is enabled, agent first.
    let agent_cfg = antibluff_llm::AgentConfig::from_settings(
        !settings.llm.is_configured(),
        &settings.llm.base_url,
        settings.llm.api_key.as_deref(),
        &settings.llm.model,
        0.0,
        settings.llm.timeout_secs.max(1),
        600,
        16,
        24,
    );

    // Last, on top of the caller's explicit configurations: the detection
    // skills merge their payloads under the prompt settings above, load their
    // rules into the static analyzer, and hand the agent its catalog. An empty
    // catalog is a no-op that keeps prompts byte-identical.
    Ok(pipeline
        .with_jev_config(jev_cfg)
        .with_agent_config(agent_cfg)
        .with_skills(&settings.skills))
}
