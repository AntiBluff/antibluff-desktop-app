# AntiBluff Architecture

The overall picture, assembled from the four crate-level documents
([`antibluff-app`](crates/antibluff-app.md) · [`antibluff-local`](crates/antibluff-local.md)
· [`antibluff-ipc`](crates/antibluff-ipc.md) · [`antibluff-shim`](crates/antibluff-shim.md)).

## The system in one diagram

```
 npm install lodash / second app launch   new browser extension appears
         │                                             │
         ▼                                             ▼
  antibluff-shim (or OpenWindow)          antibluff-app: ext_watcher
  (~/.antibluff/bin; stages a             (quarantines it pending its
   download-only copy)                     first scan)
         │ TCP 127.0.0.1:47921                         │
         ▼                                             ▼
┌────────────────────────────── antibluff-app ──────────────────────────────┐
│ ipc_server (fail-closed gate +             state hub (Arc<Mutex>)        │
│ single-instance focus)                            ▲                      │
│        │                                          │                      │
│        ▼                                          │                      │
│ scan_runtime ── sessions, queues,                 │                      │
│ cache probe, resume, verdict landing              │                      │
│        │                                          │                      │
│        ▼                                          │                      │
│ inventory.db / usage.db / state.json /            │                      │
│ prices-cache.json                                 │                      │
│                                                   │                      │
│ discovery ── read-only, capped walk (13 sources) ─┤                      │
│ views: Home · Inventory · Settings (AppShell) ────┤                      │
│ update_check (GitHub → daily poll, Unix swap) ────┤                      │
│ audit_schedule (OS job → daily audit) ────────────┘                      │
└───────────────────┬──────────────────────────────────────────────────────┘
                    ▼
        antibluff-local ── ScanPipeline on an in-process tokio
        runtime; redb report cache under ~/.antibluff/engine
                    ▼
        ../antibluff engine crates (fetch · static · binary ·
        CVE · Jev · agent + generative LLM · skills)
```

```mermaid
flowchart TB
    subgraph Triggers["Entry Triggers"]
        CLI["CLI install (npm / yarn / pnpm / pip / pip3 / uv / brew)"]
        Launch["Second app launch (OpenWindow)"]
        Browser["New browser extension (Create event)"]
        OSched["OS scheduler (--scheduled-audit)"]
    end

    Shim["antibluff-shim (~/.antibluff/bin)"]
    CLI --> Shim
    Launch -->|"TCP 127.0.0.1:47921"| IPC

    subgraph App["antibluff-app"]
        IPC["ipc_server (fail-closed gate & single-instance)"]
        ExtW["ext_watcher (quarantine guard)"]
        Audit["audit_schedule (PID lock + daily slot)"]
        ScanRT["scan_runtime (sessions, queues, cache probe)"]
        State["State Hub (Arc<Mutex<RuntimeAppState>>)"]
        Disc["discovery (13 ecosystems, capped walk)"]
        Views["views: Home · Inventory · Settings (AppShell)"]
        Update["update_check (GitHub Releases, Unix swap)"]
        Price["price_feed (24h snapshot)"]
        Stores[("inventory.db · usage.db · state.json · config.json · prices-cache.json · safe_marks.json")]
    end

    Shim -->|"TCP 127.0.0.1:47921"| IPC
    Browser --> ExtW
    OSched --> Audit
    IPC --> ScanRT
    ExtW --> ScanRT
    Audit --> ScanRT
    ScanRT --> State
    ScanRT --> Stores
    Disc --> State
    Views --> State
    Update --> State
    Price --> State

    subgraph Local["antibluff-local"]
        Runner["LocalRunner (2-worker tokio runtime)"]
        Pipeline["ScanPipeline + Detection Skills"]
        Cache[("report-cache.redb")]
    end

    subgraph Engine["../antibluff Engine Crates"]
        Eng["core · fetch · cve · static · binary · llm · skills · engine"]
    end

    ScanRT --> Runner
    Runner --> Cache
    Runner --> Pipeline
    Pipeline --> Eng

    IPCContract["antibluff-ipc (DTOs · config · paths · branding · safe marks · prices)"]
    App -.-> IPCContract
    Local -.-> IPCContract
    Shim -.-> IPCContract

    subgraph External["Optional External Endpoints"]
        Reg["Public Package Registries"]
        GH["GitHub Releases"]
        PPT["pricepertoken.com"]
        LLM["Stage-4 Auditor (Agent / Jev / LLM)"]
    end

    Eng -.-> Reg
    Eng -.-> LLM
    Update -.-> GH
    Price -.-> PPT
```

Everything runs on this machine. There is no service to sign in to, no license to
activate, and local package source is never uploaded without a user-configured cloud
Stage-4 endpoint: installed packages are scanned where they sit; registry metadata
and registry-spec targets are fetched straight from public registries, and the app
optionally polls GitHub Releases (`auto_update_enabled`, on by default) and refreshes
the daily `pricepertoken.com` model-price snapshot (both degrade cleanly offline).

## Crate responsibilities

| Crate | Kind | Role | Depends on |
|---|---|---|---|
| `antibluff-ipc` | lib | Shared contract: branding & legacy migration, paths, wire DTOs, persisted models, price catalog, safe marks. | `serde`, `serde_json`, `chrono`, `uuid`, `dirs`, `sha2`, `hex`, `anyhow` — no network, engine, or UI crates |
| `antibluff-local` | lib | The detection pipeline embedded in-process; job runner + report cache + prompt/skill wiring + auditor probes. | `antibluff-ipc`, 8 `../antibluff` engine crates (`core`, `fetch`, `cve`, `static`, `binary`, `llm`, `skills`, `engine`) |
| `antibluff-shim` | bin | Pre-install gate for `npm`/`yarn`/`pnpm`/`pip`/`pip3`/`uv`/`brew`; stages downloads, asks the app, spawns the real tool. | `antibluff-ipc`, `anyhow`, `serde`, `serde_json` |
| `antibluff-app` | bin | The desktop app: discovery, scan runtime, views, shell/tray lifecycle, IPC server, extension guard, audits, updater, databases. | `antibluff-ipc`, `antibluff-local`, `antibluff-llm`, `antibluff-skills`, `gpui-kit`, `rusqlite`, `tray-icon`, `muda`, `notify`, `reqwest`, `tokio`, plus `gtk` on Linux |

## Runtime topology

- **Startup migration & single-instance handoff** — before handling
  `--scheduled-audit`, `main.rs` calls `antibluff_ipc::migrate_legacy_home_dir()` to
  move/backfill retired `~/.haltzero` and `~/.slayzero` directories into
  `~/.antibluff` (`AppPersistedConfig::load()` also rewrites retired default
  `update_repo` values via `with_current_brand()`, and `shim_installer` cleans legacy
  RC markers). On GUI launch, `ipc_server::try_focus_existing_instance()` sends
  `IpcRequest::OpenWindow` to `127.0.0.1:47921` (250 ms connect / 500 ms R/W timeout)
  and exits cleanly if a running instance replies `Pong`.
- **Main GPUI thread & `AppShell`** — `AppShell` (GPUI global) holds the tray icon,
  shared state, and main-window handle so closing the window keeps the app resident in
  the tray/menu bar (reopened via tray click, macOS Dock `on_reopen`, or IPC
  `OpenWindow`/`PreInstallScan`). Two separate 250 ms GPUI poll loops run on the main
  thread:
  1. `app_lifecycle::spawn_foreground_poll_loop` (app-level, stays alive when all
     windows are closed): drains `TrayCommand`s, handles IPC `bring_to_front_requested`,
     and mirrors scan progress to `update_os_dock_progress`.
  2. `AntiBluffMainWindow::spawn_poll_loop` (`views/poll.rs`, window-level, gated by
     `LiveUiStamp`): repaints only when painted fields moved, triggers coalesced
     `state.json` writes, updates `FooterPresence`, refreshes Inventory relative
     "Last scanned" labels once a minute, and persists finished pane drags.
  On macOS, Dock badge updates (`objc_msgSend`) happen strictly on the main thread
  (`update_os_dock_from_bg` is a no-op); on Linux, background scan threads may also
  emit Unity LauncherEntry progress directly via `gdbus`.
- **State hub** — one `Arc<Mutex<RuntimeAppState>>` shared by everything; views
  snapshot it, background flows mutate it, persistence is atomic or coalesced.
- **Discovery thread(s)** — generation-guarded disk walk across 13 ecosystems (npm,
  PyPI, Homebrew, VS Code, Cursor, Browser extensions, Figma, Insomnia, Obsidian,
  Oh My Zsh, Raycast, Neovim, ComfyUI, plus watched folders); per-source reloads abandon
  themselves if a full rescan started; progress throttled to 200 ms.
- **Scan session threads** — one runner per session (RAII `SessionClaim`), driving
  the embedded engine; multi-job sessions (`session.total > 1`) wait up to
  `INVENTORY_WAIT` (600 s) for `inventory_settled` before running; exactly one front
  session owns the activity card and banner.
- **IPC server** — thread-per-connection on loopback `127.0.0.1:47921`.
- **Extension watcher** — a `notify` thread over browser extension dirs (only
  `Create` events, guard-gated).
- **Tray & startup background threads** — tray event listener threads (`MenuEvent` +
  `TrayIconEvent`) plus Linux's dedicated GTK tray thread; startup threads for
  `price_feed::spawn_startup_refresh`, `state::refresh_skills_snapshot`, and
  `audit_schedule::reconcile_installed_schedule`.
- **Audit process** — a separate OS-scheduled process
  (`antibluff-app --scheduled-audit`) guarded by a PID lockfile; it loads disk state
  first so it never clobbers the open app's sessions.
- **Update threads** — a once-a-day GitHub poll at every open (guarded by
  `last_update_check_day`), a second poll inside the audit's headless run, and the
  download->verify->swap->restart pipeline triggered manually or automatically at
  open behind `auto_update_enabled` (on by default). On Unix (macOS/Linux), the swap
  renames the running binaries aside (`<name>.old`) and moves staged ones in
  (`antibluff-shim` is swapped only if both the zip carries it and a sibling
  `antibluff-shim` already exists beside the running app); Windows bails with an
  instruction to open the release page.

## Life of a scan

1. A trigger starts a **session**: a user button (`spawn_remote_scan`,
   `spawn_scan_queue`), the shim or an audit (`execute_remote_scan_blocking`),
   browser-extension quarantine (`PersistedScanSession` with `PersistedQuarantine`
   driven via `run_persisted_session_with`), or launch-time resume.
2. **Targets** are built from inventory items across the 13 ecosystems: the item's
   on-disk location with the ecosystem prefix that selects the right manifest rules
   (`npm:<path>`, `pypi:<path>`, `brew:<path>`, `raycast:<path>`, `nvim:<path>`, …).
   Manifest deps without an install location fall back to their registry spec.
3. The queue probes the **report cache** (automated paths only), groups cached
   targets into ≤50-target jobs, and splits registry bundles so downloads overlap
   4-wide; a failing group re-submits one target at a time.
4. `antibluff-local` runs each job on its tokio runtime and streams progress in
   the SSE-event shape the views consume.
5. The verdict lands everywhere it must: banner, inventory rows, activity log
   (capped 200), recent scans (capped 50), usage ledger, item records, SQLite
   (`inventory_db::upsert`), `state.json`.

**Cache rules.** The key is SHA-256 over the target + the six pipeline-option flags
(`enable_cve`, `enable_static`, `enable_binary`, `enable_ghidra`, `enable_llm`,
`block_on_suspicious`) + the detection-skills digest whenever skills are active
(empty skills keep the key unchanged). User-started scans set `force_refresh = true`,
which skips cache reads (newly computed reports are still written back into
`ResultCache`); only the automated paths (install checks, audits, quarantined
extensions) read cache hits. A hit is rescored with the current formula, emits no
events, clears `usage = None`, and only serves while `cached.engine_version` matches
`antibluff_engine::ENGINE_VERSION` — an engine upgrade or skill edit invalidates
stale findings.

## The three gates

- **CLI installs** — the shim stages artifacts download-only where supported
  (`npm`/`yarn`/`pnpm` via `npm pack`, `pip` via `pip download --no-deps`, `pip3`
  via `pip3 download --no-deps`, `uv` via `pip3 download --no-deps` falling back to
  `pip download`, `brew` via `brew fetch` into Homebrew's cache; staging failures
  fall back to scanning raw specs) and asks the IPC server.
  Fail-closed on both ends: an errored scan answers `SCAN_ERROR` (`allow_installation: false`),
  and a shim that loses the connection before a `Decision` denies.
  `ANTIBLUFF_BYPASS=1` skips the gate.
- **Browser extensions** — a newly created extension directory is moved into
  `~/.antibluff/quarantine` while a `PersistedScanSession` (carrying
  `PersistedQuarantine`) runs its first scan, restored on allow. Best-effort: if the
  first rename fails, the scan runs in place and the quarantine move is owed only on
  a deny.
- **Daily audits** — an OS job (launchd / systemd / schtasks) runs
  `--scheduled-audit` daily at the configured time; it fast-exits when the day's slot
  already ran or a session is in flight. The due model is day-granular: a slot missed
  overnight is still owed the next morning. The same headless run carries the day's
  update poll and price-feed refresh, so releases and pricing changes while the app
  was closed are ready for the next open.

## Verdicts and safe marks

`MALICIOUS_OR_CRITICAL > SUSPICIOUS > LOW_RISK > CLEAN`; a job's verdict is the
worst of its reports. `verdict_allows` drives the gate (`allow_installation` in
`antibluff-local` is `succeeded && verdict_allows(...)`): `MALICIOUS_OR_CRITICAL`
always denies, `SUSPICIOUS` denies when `block_on_suspicious` is set, and failed
jobs deny. A local safe mark (sha256-keyed, persisted in `safe_marks.json`) rewrites
a verdict to `MARKED_SAFE` (score `0`) without erasing findings, and remembers the
verdict it overrode so an undo (`unmark_item_safe`, exposed as the finding window's
"Undo safe mark" button) can restore it; marks written before undo existed restore a
findings-derived band instead. `SCAN_FAILED_VERDICT` is a pseudo-verdict for progress
accounting only — a failed scan never erases an item's earlier good verdict.

## State and persistence model

| Store | Write style | Crash behavior |
|---|---|---|
| `~/.antibluff/config.json` | direct pretty-printed write | defaults on any read/parse failure |
| `~/.antibluff/state.json` | atomic `.json.tmp` write+rename; sync or coalesced (≤1 queued write, serialized) | snapshot survives |
| `~/.antibluff/inventory.db` | SQLite WAL; `upsert` on mid-walk checkpoints, completed jobs, and safe-mark changes; `replace_all` only after a settled walk | a quit mid-rescan keeps the previous snapshot (plus any upserted checkpoints) |
| `~/.antibluff/usage.db` | SQLite WAL; insert-only, one row per scanned package | rows survive any quit |
| `~/.antibluff/prices-cache.json` | atomic `.json.tmp` write+rename (24 h freshness guard) | corrupt/missing reads as `None`, falling back to built-in catalog |
| `~/.antibluff/engine/report-cache.redb` | redb; degrades to memory if locked elsewhere | cache hits lose nothing |
| `~/.antibluff/safe_marks.json` | pretty-printed | marks survive re-scans |

Auxiliary runtime paths under `~/.antibluff/`: `engine/artifacts/` (extracted
artifacts), `skills/` (user detection skills), `quarantine/` (held browser
extensions), `update/` (staged self-update payloads), `bin/` (CLI shims),
`audit.lock` / `audit.log`, and on Windows `antibluff-audit-task.xml`.

Backwards compatibility is pinned by tests: every newly added persisted field carries
a serde default, so older files load unchanged.

## Stage 4 (agent · Jev + generative LLM)

Optional and fully owned by the app's settings — no environment variables are
consulted, and unconfigured means scans run without Stage-4 LLM calls. Whenever
`LlmSettings::is_configured()` is true (`enabled: true` plus either a non-empty API
key or a loopback endpoint such as `localhost` / `127.0.0.1` / `::1` / `0.0.0.0`),
the app's default Stage-4 method is the **agentic auditor**: `build_pipeline` wires
`AgentConfig` reusing `LlmSettings` (`base_url`, `api_key`, `model`,
`timeout_secs.max(1)`) with `temperature` pinned to `0.0` and budgets of 16 rounds /
24 tool calls / 600 s. Any package with even one non-CVE finding is referred to the
tool-calling model (read/search/decode/YARA/binary triage/Ghidra) for a structured
`finish` verdict under the engine's merge rules (calibration caps, hard-invariant
exception, fail-uncertain).

When `LlmSettings` is unconfigured, Stage 4 falls back to the **Jev questioner**: it
speaks either wire protocol — Sarvam TypeSafe System One (`systemone`, the calibrated
default, sending no sampling parameters) or any OpenAI-compatible chat endpoint
(`openai`, carrying `JevSettings.temperature`, default `0.0`, and accepting keyless
loopback URLs) — with per-connection corroboration cuts (defaults `0.45 / 0.45 / 0.4`).
Any OpenAI-compatible endpoint can also serve as the generative auditor.

Cost is never stored: the ledger records tokens and recomputes dollars at read time
(`effective_price_with_live` precedence: user price > localhost/loopback free >
tracked `pricepertoken.com` snapshot ≈ > built-in catalog list price ≈ > unpriced
lower bound). The feed snapshot refreshes at most once every 24 h — at open and
inside the daily audit — and lives in `~/.antibluff/prices-cache.json`.

The Settings "Test connection" button (`LocalRunner::test_auditors`) probes the
`"Jev"` and `"Generative LLM"` channels with one tiny real request each and bills
their spend into `usage_db` (note: it does not probe `pipeline.agent_auditor`, and
`test_jev` sends `ContextTextOverrides::default()`).

## Detection skills (`~/.antibluff/skills`)

User-authored, engine-bound, advisory. Each folder under the skills directory
(name from `branding`, never a hardcoded literal — rename the app and it follows) is
one skill: a `SKILL.md` the agentic auditor consults through its `load_skill` tool
while investigating a referred package, plus optional `questions.json` (custom Jev
questions), `context.json` (trust-model / project-type prose), and `rules/*.yar`
(rule ids prefixed `SKILL-<id>-`). The loader, catalog, payload merge, and rule
loading all live in the engine (`antibluff-skills`); the app only picks the directory
(`antibluff_skills_dir()`) and records the Settings card's per-skill opt-outs in
`config.skill_settings.disabled` — a skill dropped into the folder is live with no
config edit.

The catalog digest joins the agent replay epoch and the report cache key (automated
paths only, and only when skills are active — an empty catalog keeps every existing
key), so editing a skill invalidates what caches would otherwise keep serving. The
Settings > Skills card lists what the engine sees — rows with payload badges and
toggles, loader warnings verbatim, the folder path, and a one-click documented
example; every action rebuilds the engine on a background thread so a change is live
for the next scan without a restart. Nothing a skill carries can override the verdict
caps, the hard-invariant exception, or the fail-closed gates; the authoring guide is
the engine's `docs/07-detection-skills.md`.

## Failure and reliability model

- **Fail-closed gates**: errored scans deny installs; lost IPC connections deny.
- **Degrade, never crash**: both SQLite stores swallow write errors (empty reads);
  at startup `main.rs` calls `install_runner` and surfaces a broken engine config in
  the status banner rather than crashing, while lazy `runner()` falls back to the
  crate-internal `LocalRunner::placeholder()` (1-worker runtime + temp fallback cache
  for `cached_targets`) if `LocalRunner::new` fails.
- **Resume**: sessions persist in `state.json`; a launch clears stale in-flight
  markers and re-runs each session's head job.
- **Concurrency discipline**: one runner per session (RAII `SessionClaim`), one
  activity card (front session), one queued `state.json` write, generation-guarded
  discovery, stamp-gated window repaint.
- **PID lock + stale reclaim** keeps two audit processes from overlapping; macOS
  (`RunAtLoad=true`) and Windows (`<LogonTrigger>` + `StartWhenAvailable`) also fire
  at login, while Linux uses systemd's `Persistent=true` to replay missed fires — all
  safe because the day-granular due-check fast-exits.
- **Update safety**: the mechanism is one preference, on by default — off, it never
  phones home and never installs on its own. A poll that fails is retried at the next
  open (the day is only recorded on a completed poll); a malformed release tag is
  never "newer", so a bad release cannot loop; a published-but-unfetchable checksum
  fails the update rather than installing unverified; the Unix binary swap rolls
  itself back when the second rename fails, and a caught-up build clears the record
  at the next open. The download URL is never stored — every install re-polls GitHub.

## Platform notes

- **macOS (primary target):** menu-bar tray icon (64×64 RGBA wolf), 512×512 PNG
  Dock/Cmd+Tab icon and Dock progress badge via `objc_msgSend` (main thread),
  `app.on_reopen` Dock reopen handler, `launchd` daily audit agent, symlink CLI shims
  + `.zshrc`/`.bashrc` `PATH` wiring, and rename-aside self-updates.
- **Linux:** dedicated GTK tray event-loop thread (`gtk = "0.18"`), Unity
  LauncherEntry progress via `gdbus`, `systemd` user service/timer (`Persistent=true`)
  + linger, symlink CLI shims + `.zshrc`/`.bashrc` `PATH` wiring, and rename-aside
  self-updates.
- **Windows:** system tray (left-click reopen, right-click menu; Dock progress is a
  no-op), `schtasks` XML audit job + `tasklist` PID liveness check, and `.exe` shim
  copies in `~/.antibluff/bin`. Caveats: shell RC `PATH` wiring only edits
  `.zshrc`/`.bashrc` (Windows `PATH` must be configured manually), `antibluff-shim`
  only resolves `.exe` targets on `PATH` (not `.cmd` wrappers), and self-update
  binary swap is Unix-only (Windows prompts to open the GitHub release page).

## Testing

`cargo test --workspace` runs 211 unit tests — 160 `antibluff-app`, 35
`antibluff-ipc`, 12 `antibluff-local`, 4 `antibluff-shim` — covering the scan job
lifecycle, cache keys, shim target extraction and staging fallbacks, verdict
ordering, safe-mark reconciliation, config/state backwards compatibility, discovery
fixtures, pricing precedence, WCAG contrast checks, and view-model logic (filters,
sorting, summaries, paging).
