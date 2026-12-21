# antibluff-local

Embeds the antibluff detection pipeline inside the app process. It replaces the old
`haltzero_service` round trips: one job per call, one report per target, progress
events in the DTO shape the app's views consume, and an on-disk report
cache so repeat scans of the same target under the same options answer instantly.

## Public API & module layout

Public exports from `lib.rs`:

- `EngineSettings` (`cache_dir`, `jev`, `llm`, `prompts`, `skills`) and
  `EngineSettings::under_home(jev, llm, prompts, skills)`.
- `LocalRunner` (`new`, `engine_version`, `scan_job`, `cached_targets`, `test_auditors`).
- Process-wide singleton helpers `install_runner(settings)` and `runner()`.
- `AuditorProbe` (`auditor`, `configured`, `ok`, `model`, `message`, `requests`,
  `input_tokens`, `output_tokens`).

Internal modules: `cache.rs`, `config.rs`, `dto.rs`, `job.rs`, `local_runner.rs`,
`pipeline.rs`, `probes.rs`, `prompts.rs`, plus `tests/{config_tests,prompt_tests,runner_tests}.rs`
(12 unit tests).

## Architecture diagram

```mermaid
flowchart TB
    Caller["antibluff-app (scan_runtime / Settings)"]
    Caller -->|"install_runner / runner()"| Runner["LocalRunner"]
    Caller -->|"test_auditors()"| Probes["probes.rs (Jev + Generative LLM probes)"]

    subgraph RunnerInternals["LocalRunner Internals"]
        RT["2-worker tokio runtime (antibluff-engine)"]
        Job["job.rs (sequential targets, fail-closed allow_installation)"]
        Cache[("ResultCache (report-cache.redb)")]
        Placeholder["placeholder() fallback (1-worker + temp cache)"]
    end

    Runner --> RT
    Runner --> Job
    Runner --> Cache
    Runner -.->|"on init error"| Placeholder

    subgraph Build["build_pipeline (EngineSettings)"]
        Cfg["config.rs (ScanOptions)"]
        Prompts["prompts.rs (PromptSettings overrides)"]
        Skills["~/.antibluff/skills/ (antibluff-skills)"]
    end

    Job --> Pipeline["Arc<ScanPipeline>"]
    Cfg --> Pipeline
    Prompts --> Pipeline
    Skills --> Pipeline

    subgraph Stage4["Stage 4 Auditors"]
        Agent["Agentic auditor (default when LlmSettings configured)"]
        LLM["Generative LLM auditor"]
        Jev["Jev questioner (fallback: systemone / openai)"]
    end

    Pipeline --> Stage4
    Probes --> LLM
    Probes --> Jev

    subgraph Engine["Sibling ../antibluff Crates"]
        Crates["core · engine · fetch · cve · static · binary · llm · skills"]
    end

    Pipeline --> Crates
```

## How a job runs

`LocalRunner::scan_job(targets, options, trigger_source, on_event)`:

1. Parses each target: an on-disk path is scanned in place (nothing packed,
   uploaded, or downloaded); a registry spec (`npm:pkg@ver`, `pypi:pkg==ver`, …) is
   fetched from the public registry. `engine_scan_options` always sets
   `enable_registry_metadata = true`.
2. Targets scan sequentially; any target parse or pipeline failure stops scanning
   remaining targets and returns `Ok(ScanJobResponseDto)` with `status = "failed"`,
   `error_message` populated, `allow_installation = false`, and any earlier targets'
   reports preserved (`scan_job` only returns `Err` if the spawned worker exits without
   sending its completion message).
3. Progress streams through the caller's callback (with a synthetic
   `ScanStage::Completed` tick at `progress_pct = 100`, `status = "running"`,
   `final_result = None` after each non-cached target); the job's overall verdict is
   the worst of its reports (`MALICIOUS_OR_CRITICAL > SUSPICIOUS > LOW_RISK > CLEAN`).
4. `allow_installation` is fail-closed: `succeeded && verdict_allows(&overall_verdict, options.block_on_suspicious)` —
   any failed job denies, `MALICIOUS_OR_CRITICAL` always denies, and `SUSPICIOUS` denies
   when `block_on_suspicious` is set.

A normal runner owns a 2-worker tokio runtime (`antibluff-engine`), an `Arc<ScanPipeline>`
built from `EngineSettings`, and a redb-backed `ResultCache`.

## The report cache

- Cache key: sha256 over the target plus the six pipeline-option flags (`enable_cve`,
  `enable_static`, `enable_binary`, `enable_ghidra`, `enable_llm`, `block_on_suspicious`),
  plus the detection-skills digest when skills are active. Two epochs govern what a
  hit may serve: skills (their digest is in the key) and the engine build (a
  cached report records the `ENGINE_VERSION` that produced it, and a hit only
  serves while that matches the engine this app ships). Either changing makes
  the automated path re-scan instead of serving another epoch's findings; no
  skills keeps the key exactly as it was.
- `force_refresh` skips cache **reads** (and makes `cached_targets` return an empty
  `Vec`; every user-started scan sets it), while freshly completed scans still write
  their updated report back into `ResultCache`. `build_pipeline` always passes
  `force_refresh = false` to `FetchConfig`, keeping extracted artifact caches intact.
- A cache hit is rescored with the current formula (`ScanReport::compute_score_and_verdict`),
  marks `cache_hit = true`, emits no progress events, and clears `usage = None` so the
  ledger never double-counts.
- `LocalRunner::cached_targets` probes which targets a scan would answer from cache;
  the probe never fails on unparseable targets.

## Stage 4 (agent · Jev · generative LLM)

Runs only when the app's settings configure it; unconfigured means scans run without
Stage-4 LLM calls. `build_pipeline` consults no environment variables — settings fully
own the stage, wiring three auditors with `BinaryScanConfig::default()`:

- **Agentic auditor (default Stage-4 method):** whenever `LlmSettings::is_configured()`
  is true (`enabled` + non-empty key or loopback endpoint), `build_pipeline` constructs
  an `AgentConfig` reusing `LlmSettings` (`base_url`, `api_key`, `model`,
  `timeout_secs.max(1)`), pins `temperature = 0.0` regardless of `LlmSettings.temperature`,
  and enforces fixed loop budgets of 16 rounds / 24 tool calls / 600 s. In this mode
  `pipeline.auditor_mode()` is `"agent"`, taking precedence over Jev.
- **Generative LLM auditor:** wired from `LlmSettings` with `max_slices = 6`, its
  configured `temperature`, and optional `max_tokens` / `reasoning_effort`.
- **Jev questioner (fallback when `LlmSettings` is unconfigured):** wired from
  `JevSettings` with its wire protocol (`systemone`, the calibrated native protocol,
  or `openai`, any OpenAI-compatible chat endpoint; loopback chat endpoints need no
  key), corroboration cuts (`0.45 / 0.45 / 0.4` defaults), chat-only `temperature`
  (default `0.0`; ignored by `systemone`), replay caching enabled, and `concurrency`,
  `max_slices`, `timeout_secs`, and `round_timeout_secs` clamped to `>= 1`.

**Prompt & question overrides (`prompts.rs`):** maps `PromptSettings` onto engine
`LlmPromptTexts`, shared `ContextTextOverrides` (`trust_models` and `project_types`),
`JevQuestionOverrides` (preserving `maps_to` for renamed built-ins), and
`JevQuestionArrangement` (`order` and `disabled`). Blank strings are trimmed and
dropped so cleared UI fields fall back to the engine's calibrated defaults.

**Connection probes (`test_auditors`):** always returns two `AuditorProbe` entries —
`"Jev"` (`pipeline.jev_auditor.audit_units`) and `"Generative LLM"`
(`pipeline.llm_auditor.audit_slices_detailed`) — returning `configured: false, ok: false`
for unconfigured channels and reporting live token spend and non-cached request counts
for configured ones. Note that `test_auditors` does **not** probe `pipeline.agent_auditor`
(even when agent mode is active), and `test_jev` uses `ContextTextOverrides::default()`
rather than custom context overrides.

## Detection skills

`EngineSettings::under_home` loads the catalog from `antibluff_ipc::antibluff_skills_dir()`
minus the config's disabled ids — the loader itself is engine-bound
(`antibluff-skills`). `build_pipeline` attaches it with
`ScanPipeline::with_skills(&catalog)`, the last builder call: the agentic auditor
gets its advisory catalog + `load_skill` tool, the Jev stage gets the skills'
`questions.json`/`context.json` payloads merged under the app's prompt settings,
and each skill's `rules/*.yar` loads into the static analyzer (skip + warn on a
parse failure). An empty catalog is a no-op that keeps prompts byte-identical;
the catalog digest reaches the agent replay epoch through the engine and the
report cache key through `cache_key`.

## Runner lifecycle

- `install_runner(settings)` (re)builds the process-wide runner; called at app
  startup and whenever settings, prompts, or skills change in the UI. A rebuild
  keeps the old `Arc<LocalRunner>` serving in-flight scans.
- `runner()` lazily builds from `~/.antibluff/config.json` (`AppPersistedConfig::load()`)
  and falls back to the crate-internal `LocalRunner::placeholder()` (`pub(crate)`) if
  `LocalRunner::new` fails.
- `LocalRunner::placeholder()` creates a 1-worker tokio runtime (`antibluff-engine-fallback`)
  and opens a small disk-backed fallback redb cache under `<temp_dir>/antibluff-engine-fallback`
  (capacity 64, degrading to memory only if `ResultCache::open` fails). Note that it
  still constructs `EngineSettings::under_home(...)` (so `FetchConfig` and `scan_job`'s
  `cache_share()` still reference `~/.antibluff/engine`, while `self.cache` backs
  `cached_targets`) and uses `.expect(...)` when creating the fallback runtime and
  pipeline.
- `ResultCache` shares one redb handle per path per process; a file locked
  elsewhere silently degrades to memory-only.

## Engine crates

Eight path dependencies into the sibling `../antibluff/crates/*` repo: `antibluff-core`
(`TargetSpec`, `ScanReport`, `ResultCache`, progress types), `antibluff-engine`
(`ScanPipeline`, `ENGINE_VERSION`), `antibluff-fetch`, `antibluff-cve`,
`antibluff-static`, `antibluff-binary`, `antibluff-llm`, and `antibluff-skills`.
Engine changes show up in the app on the next build.

## Storage

| Path | What |
|---|---|
| `~/.antibluff/engine/report-cache.redb` | result cache (4096 entries; placeholder fallback opens a temp cache with capacity 64) |
| `~/.antibluff/engine/artifacts/` | extracted artifacts via `FetchConfig` |
| `~/.antibluff/skills/` | user detection skills loaded by `EngineSettings::under_home` |
| `~/.antibluff/config.json` | read by `runner()` for default settings |
| temp: `antibluff-engine-fallback`, `antibluff-probe-artifact` | placeholder cache / connection-probe fixture |

Network: registry metadata lookups (`enable_registry_metadata = true`) and registry
fetches for spec targets; Stage-4 auditor endpoints (base URLs from settings) when
configured.
