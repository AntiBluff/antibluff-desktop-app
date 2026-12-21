# antibluff-ipc

The leaf crate all other workspace crates depend on: it owns every shared contract —
branding identifiers, well-known filesystem locations, the loopback wire protocol, the
persisted on-disk models, the model-price catalog, and safe marks — so `antibluff-app`,
`antibluff-local`, and `antibluff-shim` agree byte for byte on paths, JSON shapes, and
persistence formats. No code here performs network calls or scans; it defines what the
other crates exchange.

## Architecture diagram

```mermaid
flowchart LR
    subgraph IPC["antibluff-ipc (leaf shared contract crate)"]
        direction TB
        Brand["branding (APP_NAME, slug, legacy migration lists)"]
        Paths["paths (~/.antibluff, 127.0.0.1:47921, migration)"]
        Scan["scan (ScanOptionsDto, FindingDto, ScanReportDto, usage)"]
        Wire["ipc (IpcRequest / IpcResponseFrame JSON frames)"]
        Cfg["config (AppPersistedConfig, Jev / LLM / Prompt / Skill)"]
        Pers["persisted (PersistedRuntime, sessions, UI layout)"]
        Disc["discovered (DiscoveredItem, 13 DiscoveredKind variants)"]
        Marks["safe_marks (sha256 marks, verdict_allows, reconcile)"]
        Prices["prices (PriceSource precedence, catalog, live snapshot)"]
    end

    subgraph Consumers["Workspace Consumers"]
        App["antibluff-app"]
        Local["antibluff-local"]
        Shim["antibluff-shim"]
    end

    subgraph Disk["On-Disk Contract (~/.antibluff/)"]
        CfgFile["config.json"]
        StFile["state.json"]
        MarksFile["safe_marks.json"]
        Dirs["bin/ · quarantine/ · skills/"]
    end

    IPC --> App
    IPC --> Local
    IPC --> Shim
    Cfg -.-> CfgFile
    Pers -.-> StFile
    Marks -.-> MarksFile
    Paths -.-> Dirs
```

## Modules

| Module | Owns |
|---|---|
| `branding` | Single source of truth for product identifiers: `APP_NAME` (`"AntiBluff"`), `APP_NAME_SLUG` (`"antibluff"`), `app_wordmark()`, `home_dir_name()`, `skills_dir_name()`, `env_var(suffix)` (`ANTIBLUFF_<SUFFIX>`), `shim_binary_name()`, `update_repo_default()` (`"antibluff/antibluff"`), OS audit/shell-RC identifiers (`launchd_audit_label`, `systemd_audit_unit`, `windows_audit_task`, `rc_marker`), idle banners (`banner_shield_active`, `banner_signed_out`), and retired-brand lists used during migration (`~/.haltzero`, `~/.slayzero`, `slayzero/slayzero`). |
| `paths` | `~/.antibluff` (falling back to `<temp_dir>/.antibluff` when no home dir exists) and friends: `config.json` / `state.json` paths, best-effort directory creators (`bin`, `quarantine`, `skills`), `migrate_legacy_home_dir()`, the loopback address `DEFAULT_IPC_TCP_ADDR` (`127.0.0.1:47921`), and `compute_device_fingerprint` / `compute_device_name` (reading `HOSTNAME`/`COMPUTERNAME` and `USER`/`USERNAME`). |
| `scan` | Scan DTOs: `ScanOptionsDto` (pipeline toggles), `FindingDto` (with `is_known_cve` — excluding `malicious_advisory`/`MAL-*` — and `is_vulnerability`), `ItemLocation`, `ScanReportDto` (per target), `ScanJobResponseDto` (whole job), `ScanSseEventDto` (progress tick), and usage DTOs (`ScanUsageDto`, `ModelUsageDto`). |
| `ipc` | `IpcRequest` (`PreInstallScan`/`Ping`/`OpenWindow`, tagged `#[serde(tag = "type", rename_all = "snake_case")]`) and `IpcResponseFrame` (`Progress`/`Decision`/`Pong`, tagged `#[serde(tag = "frame", rename_all = "snake_case")]`) — newline-delimited JSON frames over loopback TCP. Both `Ping` and `OpenWindow` receive a `Pong` response frame. |
| `config` | `AppPersistedConfig` (`config.json`): watched folders, guard toggles, `ScanOptionsDto`, `JevSettings` (endpoint, wire protocol, corroboration cuts, chat sampling temperature, channel input/output USD prices per 1M tokens), `LlmSettings` (endpoint, temperature, limits, channel input/output USD prices per 1M tokens), `PromptSettings` (`LlmPromptSettings`, `PromptContextSettings`, `ProjectTypeSettings`, `JevQuestionSettings` incl. `maps_to`, `JevArrangementSettings`), `SkillSettings` (disabled skill IDs; the skills folder is the source of truth), scheduled-audit settings, and update settings/state (`auto_update_enabled`, `update_repo`, `available_update`, `last_update_check_day`). |
| `persisted` | `PersistedRuntime` (`state.json`): scan sessions to resume (`PersistedScanSession`, `PersistedQuarantine`, `PersistedScanProgress`), per-spec `PersistedItemRecord`, `InterceptionLogEntry`, `recent_scans`, `status_banner`, and `PersistedUi` layout. |
| `discovered` | `DiscoveredItem` / `DiscoveredKind` (13 ecosystems: `NpmPackage`, `PyPiPackage`, `BrowserExtension`, `HomebrewPackage`, `ObsidianPlugin`, `OhMyZshPlugin`, `InsomniaPlugin`, `FigmaPlugin`, `VscodeExtension`, `CursorPlugin`, `RaycastExtension`, `NeovimPlugin`, `ComfyUiPlugin`, with `ALL`, `badge_label`, `ecosystem_name`, `as_key`, `from_key`), merging installed copies into `locations`, plus `SCAN_FAILED_VERDICT`. |
| `safe_marks` | Local safe marks (`safe_marks_path()`, `load_safe_marks`, `load_safe_marks_from`, `upsert_safe_mark`, `merge_safe_marks`, `remove_safe_mark`, `safe_marks_contain`, `primary_finding`) keyed by the scanned artifact's sha256; `verdict_allows` (install-gate rule); `reconcile_with_safe_marks` rewrites matched verdicts to `MARKED_SAFE` (score `0`) without erasing findings; `verdict_from_findings` restores a severity band (`CRITICAL`/`HIGH` -> `SUSPICIOUS`/50, lower -> `LOW_RISK`/20, empty -> `CLEAN`/0) when undoing marks that predate stored `prior_verdict`/`prior_risk_score`. |
| `prices` | Model pricing (`PRICE_FEED_URL = "https://pricepertoken.com/endpoints-cache.json"`, `PriceSource`: `Yours`/`LiveFeed`/`Catalog`/`LocalFree`/`Unknown`, `is_local_endpoint` matching `localhost`/`127.0.0.1`/`::1`/`0.0.0.0`, repeated provider-prefix stripping, `effective_price`, `known_model_price`, and `effective_price_with_live`). Precedence: user price (`Yours`) -> loopback free (`LocalFree`) -> tracked `LivePrices` snapshot (`LiveFeed`: longest dash-boundary model-half match, first-party vendor row preferred, else cheapest complete row by `input + output`) -> built-in November-2026 catalog (`Catalog`: longest model-name prefix match, Sarvam INR converted ex-GST) -> `Unknown`. |

Everything public is re-exported from the crate root, so downstream crates use one
flat import surface (`antibluff_ipc::FindingDto`).

## Defaults & configuration rules

- **`AppPersistedConfig::default()`**: watches the user's home directory,
  `cli_shims_enabled: false`, `browser_ext_guard_enabled: true`,
  `scheduled_audit_enabled: false`, `scheduled_audit_minutes: 540` (09:00 local),
  `auto_update_enabled: true`, `update_repo: "antibluff/antibluff"`.
- **`ScanOptionsDto::default()`**: all five stages enabled (`enable_cve`, `enable_static`,
  `enable_binary`, `enable_ghidra`, `enable_llm`), `force_refresh: false`,
  `block_on_suspicious: true`.
- **`JevSettings::default()`**: disabled, `protocol: "systemone"`,
  `base_url: "https://api.sarvam.ai/v2/systemone"`, `model: "sarvam-prism"`,
  `temperature: 0.0`, `concurrency: 8`, `max_slices: 6`, `sweep_budget_chars: 600_000`,
  `timeout_secs: 90`, `round_timeout_secs: 300`, corroboration cuts `0.45 / 0.45 / 0.4`,
  prices `0.0`. `protocol_name()` coerces any unrecognized protocol string to `"systemone"`.
  `is_configured()` requires `enabled == true` and either a non-empty `api_key` or a
  loopback `base_url` under `protocol == "openai"` (never keyless under `"systemone"`).
- **`LlmSettings::default()`**: disabled, `base_url: "https://api.sarvam.ai/v2"`,
  `model: "deepseekv4.1-flash-1017"`, `temperature: 0.0`, `timeout_secs: 120`,
  `max_tokens: None`, `reasoning_effort: None`, prices `0.0`. `is_configured()` requires
  `enabled == true` and either a non-empty `api_key` or a loopback `base_url`.

## On disk

| File | Write style | Notes |
|---|---|---|
| `~/.antibluff/config.json` | direct pretty-printed write | settings only; falls back to defaults on any read/parse failure (`AppPersistedConfig::load()` also rewrites retired default `update_repo` values via `with_current_brand()`, leaving custom repos untouched) |
| `~/.antibluff/state.json` | atomic `.json.tmp` write-then-rename | crash-safe runtime snapshot |
| `~/.antibluff/safe_marks.json` | pretty-printed (`safe_marks/store.rs`) | sha256-keyed mark list (validated 64-hex, lower-cased; label bounds `name` ≤ 256, `version` ≤ 128, `ecosystem` ≤ 64, no control chars) |

Directory creators as a side effect: `~/.antibluff`, `~/.antibluff/bin` (shims),
`~/.antibluff/quarantine` (extension guard), `~/.antibluff/skills` (detection
skills — `skills_dir_name()` in `branding`, so a rename follows).

`migrate_legacy_home_dir()` moves retired `~/.haltzero` and `~/.slayzero` data into
`~/.antibluff`: an atomic rename when the destination does not exist yet, or a
non-clobbering per-entry backfill when it does (removing the legacy directory only
once emptied).

## Consumers

- **antibluff-app** — nearly everything: branding, migration, config/state at startup,
  DTOs in views and `scan_runtime`, inventory filters via `DiscoveredKind`, prices for
  the Usage card, `verdict_allows` and safe marks for the install gate and finding window.
- **antibluff-shim** — `IpcRequest`/`IpcResponseFrame`, `DEFAULT_IPC_TCP_ADDR`,
  `antibluff_shims_dir`, plus branding helpers (`APP_NAME`, `APP_NAME_SLUG`, `env_var`).
- **antibluff-local** — `AppPersistedConfig`, `JevSettings`/`LlmSettings`,
  `PromptSettings`/`PromptContextSettings`, `SkillSettings`, `ScanOptionsDto`,
  job/report/progress/usage DTOs, `verdict_allows`, `antibluff_home_dir`,
  `antibluff_skills_dir`, `APP_NAME_SLUG`.

## Invariants

- Backwards compatibility is pinned: newly added persisted fields carry
  `#[serde(default)]` so older files load unchanged; round-trip tests enforce it.
  (The four original top-level fields of `AppPersistedConfig` — `watched_folders`,
  `cli_shims_enabled`, `browser_ext_guard_enabled`, `scan_options` — and the seven
  fields of `ScanOptionsDto` are required; omitting them causes `load()` to fall back
  to full defaults.)
- Retired `"custom_folder"` `DiscoveredKind` rows intentionally fail deserialization
  and are dropped on load.
- Config and state are separate files so one crash mid-write cannot wipe both.
- `Pong.licensed` is legacy — always sent as `true` now that the engine is embedded.
- `SCAN_FAILED_VERDICT` (`"SCAN_FAILED"`) is a terminal pseudo-verdict for progress
  accounting only, never a security verdict.
- Safe marks survive re-scans: findings are kept so the UI can still explain the
  original decision. The gate rule itself is unconditional — `verdict_allows` denies
  `MALICIOUS_OR_CRITICAL` outright, and `SUSPICIOUS` when `block_on_suspicious` is set —
  but a safe mark works by rewriting the report's verdict (even a malicious one) to
  `MARKED_SAFE`, which then allows.
- `compute_device_fingerprint`/`compute_device_name` are exported contract surface
  not currently called by any binary.
- The built-in price catalog is a November-2026 snapshot (Sarvam INR converted, ex-GST);
  the tracked `LivePrices` snapshot is fetched by `antibluff-app` (never here —
  this crate makes no network calls) and supersedes it per model. Both are
  approximate by design — user-entered prices win, loopback endpoints estimate free,
  and anything not the user's own price is marked ≈.

## Testing

35 unit tests across 8 test modules (`config/tests.rs`: 7, `config/prompt_tests.rs`: 2,
`discovered.rs`: 2, `paths/tests.rs`: 4, `persisted/tests.rs`: 1, `prices/tests.rs`: 13,
`safe_marks/tests.rs`: 5, `scan/tests.rs`: 1).
