# antibluff-app

The desktop app: a GPUI window (Home · Inventory · Settings), the discovery walk
that builds the installed-package inventory, the scan runtime that drives the
embedded engine over it, the IPC server that gates CLI installs, the browser
extension quarantine, the daily audit scheduler, the tray/Dock integration, and the
two SQLite stores. Depends on `antibluff-ipc`, `antibluff-local`, the engine's
`antibluff-llm` (whose prompt catalogs the Settings > Prompts page renders) and
`antibluff-skills` (whose folder loader the Settings > Skills page reads), `gpui-kit`,
and on Linux `gtk` (`0.18`) for the dedicated tray event loop.

## Startup (`main.rs`)

1. Run `antibluff_ipc::migrate_legacy_home_dir()` to move/backfill retired
   `~/.haltzero` and `~/.slayzero` data into `~/.antibluff`.
2. `--scheduled-audit` on argv -> headless audit run (`audit_schedule::run_scheduled_audit()`),
   exit with its status code, no window. (Note: runs before `tracing_subscriber`
   initialization, so `RUST_LOG` applies only to the GUI app path.)
3. Single-instance handoff: `ipc_server::try_focus_existing_instance()` sends
   `IpcRequest::OpenWindow` to `127.0.0.1:47921` (250 ms connect / 500 ms R/W timeout)
   and exits cleanly if a running instance replies `Pong`.
4. Initialize stderr `tracing_subscriber` from `RUST_LOG` (quiet if unset), boot GPUI
   with embedded assets/fonts and macOS `app.on_reopen` Dock reopen handler, and
   register app menus/shortcuts (`Cmd+Q/W/H` on macOS, `Ctrl+Q/W` elsewhere).
5. Build `RuntimeAppState` (seeding inventory from `inventory_db`, resuming persisted
   sessions, starting a background discovery walk) and install the embedded engine
   eagerly from persisted settings (broken config surfaces in the status banner at
   startup, not on first scan).
6. Spawn background startup tasks:
   - `audit_schedule::reconcile_installed_schedule` (re-writes/re-registers the OS
     job when `scheduled_audit_enabled` is `true`; returns early when `false`),
   - `state::refresh_skills_snapshot` (loads `~/.antibluff/skills` for Settings > Skills),
   - `update_check::spawn_startup_check` (retires a caught-up update record, polls
     GitHub at most once per day when `auto_update_enabled` is `true`, and auto-applies
     a newer release at open),
   - `price_feed::spawn_startup_refresh` (publishes cached prices and refreshes
     `pricepertoken.com` if older than 24 h).
7. Start the loopback IPC server (`127.0.0.1:47921`) and the browser-extension
   watcher + quarantine gate.
8. Init the OS tray icon (`AppShell` GPUI global keeps the tray alive after the window
   closes), start the app-level 250 ms foreground poll loop (`app_lifecycle.rs`), and
   open the main window at 75% of the primary display (1280×840 fallback, 960×640 min).

## Architecture diagram

```mermaid
flowchart TB
    Main["main.rs (migrate legacy dir, --scheduled-audit, single-instance handoff)"]
    Main --> Shell["app_lifecycle::AppShell (GPUI global, 250ms foreground poll)"]
    Main --> Engine["antibluff-local (install_runner)"]

    subgraph StateHub["State Hub"]
        State["SharedAppState (Arc<Mutex<RuntimeAppState>>)"]
    end

    Shell --> State

    subgraph UI["GPUI Views"]
        Win["AntiBluffMainWindow (250ms stamp-gated poll)"]
        Home["Home (posture dashboard)"]
        Inv["Inventory (13 ecosystems, paged table)"]
        Set["Settings (Usage · Protection · Models · Prompts · Skills)"]
        Find["finding_window (excerpt, editor, safe mark)"]
        Tray["tray_and_dock (macOS objc / Linux GTK / Windows tray)"]
    end

    Shell --> Win
    Shell --> Tray
    Win --> Home
    Win --> Inv
    Win --> Set
    Inv --> Find
    Win --> State

    subgraph Services["Background Services"]
        Disc["discovery (13 sources, generation-guarded)"]
        Scan["scan_runtime (SessionClaim, queue, resume)"]
        IPC["ipc_server (127.0.0.1:47921)"]
        Ext["ext_watcher (notify Create + quarantine)"]
        Audit["audit_schedule (launchd / systemd / schtasks)"]
        Upd["update_check (GitHub poll + Unix swap)"]
        Price["price_feed (24h model prices)"]
        ShimInst["shim_installer (~/.antibluff/bin + RC PATH)"]
        OpenF["open_finding (resolve + editor launch)"]
    end

    Main --> IPC
    Main --> Ext
    Main --> Audit
    Main --> Upd
    Main --> Price
    Disc --> State
    Scan --> State
    Scan --> Engine
    IPC --> Scan
    Ext --> Scan
    Audit --> Scan
    Upd --> State
    Price --> State
    Set --> ShimInst
    Find --> OpenF

    subgraph Disk["Persistence (~/.antibluff/)"]
        Cfg["config.json"]
        St["state.json (atomic tmp+rename)"]
        InvDB[("inventory.db (SQLite WAL)")]
        UseDB[("usage.db (SQLite WAL)")]
        Prices["prices-cache.json"]
        Marks["safe_marks.json"]
        Quar["quarantine/"]
    end

    State --> Cfg
    State --> St
    State --> InvDB
    Scan --> UseDB
    Price --> Prices
    State --> Marks
    Ext --> Quar
```

## Module map

| Group | Modules | Responsibility |
|---|---|---|
| Shell lifecycle | `app_lifecycle.rs` | `AppShell` global (tray handle, state, main-window handle), window open/reopen/focus, keyboard/menu registration, `quit_app`, and the 250 ms app-level foreground poll loop (tray commands, Dock progress, IPC focus). |
| State hub | `state/` | `RuntimeAppState` behind one `Arc<Mutex>`: config, inventory rows, sessions, records, runtime snapshots (`types.rs`), legacy banner migration (`branding.rs`), discovery merge, safe marks, and atomic `state.json` persistence (sync or coalesced). |
| Discovery | `discovery/` | Read-only walk across 13 ecosystems -> `DiscoveredItem`s; generation-guarded background walk with 200 ms progress throttle and a mid-walk checkpoint. |
| Scan runtime | `scan_runtime/` | Session queues driven through `antibluff-local` (`api.rs`, `queue.rs`, `adopt.rs`, `claim.rs`, `engine/`, `progress.rs`, `records.rs`, `targets.rs`, `plumbing.rs`). |
| Scheduled audits | `audit_schedule/` | OS job (launchd / systemd / schtasks) running `--scheduled-audit` daily; day-granular due model, PID lock. |
| Update mechanism | `update_check/` | GitHub release poll (once a day + at every open), release asset matching, SHA-256 verification, and Unix rename-aside swap + restart. |
| Price feed | `price_feed.rs` | Tracks model list prices from `pricepertoken.com` (24 h freshness guard at open and daily audit): fetch, `~/.antibluff/prices-cache.json` (atomic), publish into state. |
| Views | `views/` | Main window shell (`mod.rs`, `init.rs`, `poll.rs`, `stamp.rs`, `navigation.rs`, `chrome.rs`, `render.rs`, `startup.rs`, `footer/`), Home, Inventory, Settings (`shield/`, `settings/`, `usage/`, `prompts/`, `skills/`), `finding_window/`, theme/palette (`colors.rs`, `theme.rs`, `button/`), and `ui/` kit. |
| IPC server | `ipc_server.rs` | Thread-per-connection loopback TCP (`127.0.0.1:47921`) answering shims and single-instance handoff; fail-closed. |
| Extension guard | `ext_watcher.rs` | Watches browser extension dirs (`Create` events); quarantines new extensions pending their first scan. |
| Shim installer | `shim_installer.rs` | `~/.antibluff/bin` shims (7 tools: symlinks on Unix, `.exe` copies on Windows) + marker-tagged PATH lines in `.zshrc`/`.bashrc`. |
| Tray & dock | `tray_and_dock/` | Menu-bar / system tray icon (`mod.rs`, `macos.rs`), `TrayCommand` channel, macOS Dock badge/icon via `objc_msgSend`, Linux dedicated GTK tray thread + `gdbus` Unity LauncherEntry progress. |
| Databases | `inventory_db.rs`, `usage_db/` | SQLite (WAL): inventory snapshot (`inventory.db`) and per-package usage ledger (`usage.db`). |
| Finding opening | `open_finding/` | Resolves a finding's file on disk (`resolve.rs`), reads a capped excerpt (`excerpt.rs`), and opens it at the line (`editor.rs`) in Cursor/VS Code/Zed/Sublime or OS default. |
| Assets | `assets.rs` | Embedded Lucide icons, wolf/brand/editor marks, and IBM Plex Sans + IBM Plex Mono fonts for GPUI. |

## State (`state/`)

- One lock, `SharedAppState`; everything reads/writes through it. Views snapshot
  under the lock; background threads mutate it.
- `runtime.rs` seeds the inventory from `inventory_db` at launch, starts a background
  discovery walk, and resumes persisted scan sessions.
- `discovery_flow.rs` / `discovery_merge.rs` run the full walk generation-guarded:
  progress throttled to 200 ms, a mid-walk checkpoint publishes fast fixed sources
  early via `inventory_db::upsert`, and the settled snapshot merges prior
  verdicts/findings/safe marks, folds persisted records back in, and replaces the
  table via `inventory_db::replace_all`.
- `remote.rs` — `mark_item_safe`: local safe mark keyed by the package's content
  hash, persisted to `safe_marks.json` with the verdict it overrode remembered on
  the mark; `unmark_item_safe` removes the mark and restores that verdict (or a
  findings-derived band for marks older than the undo), backing the finding
  window's "Undo safe mark" button; `toggle_cli_shims` installs/removes shims and
  updates `config.json`.
- `persist.rs` — `persist_runtime` (synchronous) vs `persist_runtime_async`
  (coalesced: at most one queued write; the write itself serialized).
- `types.rs` holds live runtime snapshots (`ActiveScanProgress`, `DiscoveryProgress`,
  `ModelCatalog`, `SkillsSnapshot`, `SkillsSnapshotEntry`).

## Discovery (`discovery/`)

Read-only walk across 13 `INVENTORY_SOURCES`. Generally one inventory row per spec
(`registry.rs` dedup appends repeat locations rather than adding a row; browser
extensions dedup on `ext:<id>:<version>` while storing `scan_spec` as `ext:<id>`, so
two versions of the same extension get separate rows). Every walk is capped (8192 per
`node_modules`, 40 per browser root, 35 system / 25 venv PyPI, 25 Homebrew, 300 Raycast,
300 per Neovim root, 300 per ComfyUI `custom_nodes` root). Only exact-pinned manifest deps become scan targets, and npm
manifests are read only when a sibling `node_modules` directory is absent.

| Source | Reads | Yields |
|---|---|---|
| npm | global roots (Homebrew, `~/.npm-global`, nvm/volta/asdf/fnm/`n`, yarn/pnpm/bun, Windows global roots, `~/.npmrc` prefix), watched folders' `node_modules` (depth 5), exact-pinned manifest deps | `npm:<name>@<version>` |
| PyPI | system/user `site-packages`, venvs in watched folders | `pypi:<name>==<version>` |
| Homebrew | `/opt/homebrew/Cellar`, `/usr/local/Cellar` | `brew:<formula>` |
| VS Code / Cursor / Insiders | `~/.vscode*/extensions`, `~/.cursor/extensions` | `vscode:<publisher>.<name>@<version>` |
| Cursor agent plugins | `~/.cursor/plugins` (local + marketplace cache) | local folder spec |
| Browser extensions | Chrome/Brave/Edge (and Chromium on Linux) `Extensions/` roots | `ext:<id>` |
| Figma | desktop `settings.json` `localFileExtensions` | local folder spec |
| Insomnia | `Insomnia/plugins` | `insomnia:<name>@<version>` |
| Obsidian | `obsidian.json` vaults -> each vault's `.obsidian/plugins` | `obsidian:<id>@<version>` |
| Oh My Zsh | `~/.zshrc` -> `$ZSH`: built-ins, theme, custom plugins/themes | `omz:` specs / local paths |
| Raycast | `~/.config/raycast/extensions`, `~/Library/Application Support/com.raycast.macos/extensions` | `raycast:<name>` / local path |
| Neovim | `$XDG_DATA_HOME/nvim` or `~/.local/share/nvim` (`lazy/`, `plugged/`, `site/pack/<mgr>/{start,opt}/`) | `nvim:<owner>/<repo>` / local path |
| ComfyUI | `COMFYUI_PATH`/`COMFYUI_HOME`, Desktop `config.json` `basePath`, `~/ComfyUI`, `~/Documents/ComfyUI`, watched folders (`custom_nodes/`) | `comfyui:<owner>/<repo>` / local path |
| Watched folders | user-configured roots, walked for `node_modules` and venvs | rows of packages found inside them — never a row for the folder |

## Scan runtime (`scan_runtime/`)

- **Entry points** (`api.rs`): `spawn_remote_scan` (user-started single-job session
  taking `targets: Vec<String>`, forced fresh), `spawn_scan_queue` (deduped
  multi-target queue), `execute_remote_scan_blocking` (audits, shim checks — may hit
  the result cache), `resume_all` (launch-time).
- **Cache rule**: anything user-started sets `force_refresh = true` — cached report
  reads serve only the automated blocking/quarantine paths.
- **Session coordination & queue algebra** (`queue.rs`, `claim.rs`, `adopt.rs`,
  `engine/driver.rs`): RAII `SessionClaim` prevents reentrant runs of the same
  `local_id`; manual sessions prepend at index 0 and drop head-target duplicates;
  multi-job sessions (`session.total > 1`, such as `spawn_scan_queue`) wait up to
  `INVENTORY_WAIT` (600 s) for `inventory_settled` before driving jobs (single-job
  sessions such as pre-install checks or tray quick scans run immediately); cached
  targets group into ≤50-target jobs (`CACHED_GROUP_SIZE`);
  registry bundles split so downloads overlap 4-wide (`FETCH_PARALLEL = 4`); a failing
  group re-submits one target at a time so one bad target doesn't sink its neighbors.
- **Sessions** persist in `state.json` (progress writes throttled to 1/s via
  `persist_progress_soon`); a quit mid-queue survives — resume clears stale
  `in_flight_job_id` markers and re-runs the head job. `engine/driver.rs` also settles
  `PersistedQuarantine` at session end.
- **Verdict landing** (`engine/reporting.rs` `note_completed_job`): banner, inventory
  rows, activity log (capped 200), `recent_scans` (capped 50), usage ledger, item
  records, SQLite (`inventory_db::upsert`).
- **Front-session & row-mark invariants** (`progress.rs`): exactly one activity card;
  only the front session touches the banner/Dock; `ScanPhaseIndex` / `ScanTargetPhase`
  tracks per-target `Idle`/`Queued`/`Scanning` phases (including the 4 parallel head
  slots) for live inventory row spinners.
- **Failure marking**: a failed scan sets `SCAN_FAILED_VERDICT` only on items with
  no prior verdict — a transient error never erases an earlier good verdict.
- **Targets** (`targets.rs`): `on_device_target` builds ecosystem-prefixed on-disk
  targets (`npm:<path>`, `pypi:<path>`, `raycast:<path>`, `nvim:<path>`, …) with
  registry-spec fallback, and `targets_under_folder` selects targets for per-folder
  scans.

## Scheduled audits (`audit_schedule/`)

- `install.rs` registers a per-OS job from `templates.rs`: launchd plist + bootstrap
  with `RunAtLoad=true` (macOS), systemd user service/timer with `Persistent=true` +
  linger (Linux), schtasks XML with `<LogonTrigger>` + `StartWhenAvailable` (Windows).
  `spawn_scheduled_audit()` triggers an on-demand run from the app.
- `runner.rs` — `run_scheduled_audit`: PID lockfile (`~/.antibluff/audit.lock`,
  stale-file reclaim), runs `update_check::refresh_for_scheduled_audit` and
  `price_feed::refresh_for_scheduled_audit`, skips if today's slot ran or a session
  is in flight, re-discovers only when the inventory is empty, maps every inventory
  item through `on_device_target` (on-disk path when present, else `scan_spec`) for a
  blocking scan, and records the slot date.
- `time.rs` implements the day-granular due model (and the caret-aware time field the
  Settings page uses): the slot date is `YYYY-MM-DD`; a 23:00 slot missed
  overnight is still owed at 01:00. Two runs never fire for one day.
- The headless process loads disk state first (`scheduled_audit_state`) so it never
  clobbers the open app's sessions.

## Application updates (`update_check/`)

- The cadence mirrors the audit's day model: a poll runs at most once per local
  day, guarded by `last_update_check_day` in `config.json` — at every open
  (`spawn_startup_check`, which also runs `retire_caught_up_release`), and again
  inside the daily audit's headless run (`refresh_for_scheduled_audit`), so a release
  published while the app was closed is already recorded when the window next opens.
  A failed poll leaves the day unset, so the next open retries.
- The whole automatic side is one preference, `auto_update_enabled` — on by
  default. Off: no automatic polls and no automatic installs; the Settings
  card's "Check now" and "Update & restart" stay as the manual path. On: a
  recorded release newer than the running build is installed at the next open
  (whether that open's poll or the headless audit found it), through the same
  download->verify->swap->restart pipeline as the button.
- `github.rs` / `release_assets.rs` poll `/repos/{repo}/releases/latest` for
  `config.json`'s `update_repo` (default `antibluff/antibluff`). Drafts, prereleases,
  and releases without a matching platform zip are treated as no release. Asset names
  must carry the OS token + arch (or `universal` on Apple); the zip holds
  `antibluff-app` and optionally `antibluff-shim`.
- A found release is recorded in `available_update` (`version`, `url`, `notes` —
  populated from the release title or `"Release <tag>"`) and shown on the Settings >
  Protection "Application updates" card (toggle, running version, "Check now", and
  when available, "Update & restart" + "View release"); the banner posts once when
  it first appears.
- `apply.rs` runs the install, manual or automatic: re-poll (never trust a stored
  download URL), download to `~/.antibluff/update/` with banner progress, verify the
  published `.sha256` or `.sha256sum` checksum (failing if a published checksum
  cannot be fetched), extract, then swap `antibluff-app` (and `antibluff-shim` only
  when both the zip carries one and a sibling `antibluff-shim` already exists beside
  the running app) using a rename-aside (`<name>.old`) that rolls back on failure.
  The restart spawns the new binary detached and exits; `.old` files are cleaned on
  next start. The swap is Unix-only (`#[cfg(unix)]`, macOS/Linux); Windows is told to
  open the release page instead.
- `version.rs` compares `v?MAJOR.MINOR.PATCH` tags numerically; a malformed tag is
  never newer, preventing update loops.

## Views (`views/`)

- **Shell** (`mod.rs`, `init.rs`, `init_inputs.rs`, `poll.rs`, `stamp.rs`,
  `navigation.rs`, `chrome.rs`, `render.rs`, `tab.rs`, `startup.rs`, `footer/`):
  `AntiBluffMainWindow` — resizable sidebar (Home, Inventory, Settings), page body,
  900 ms opening splash animation (`startup.rs`, played only on first open and skipped
  on reopen or `reduce_motion`), and spring-animated sidebar activity card. The
  window-level 250 ms poll (`views/poll.rs`) diffs `LiveUiStamp` (folding verdict,
  `last_scanned_at`, queue, model catalog, update, live-price, skills, and source
  digests) to repaint only on change, triggers coalesced `state.json` persistence,
  updates `FooterPresence`, refreshes Inventory relative "Last scanned" labels every
  minute, and persists finished pane drags. Tray command draining, OS Dock progress,
  and IPC focus requests run in `app_lifecycle::spawn_foreground_poll_loop` so they
  stay active when all windows are closed.
- **Home** (`home/`): posture dashboard — hero ring (share of the full inventory with
  a verdict) beside the scan-activity bar chart (pinned to Month), stat cards (Needs
  attention split Blocked/Suspicious/Clean, Estimated spend from the usage ledger —
  real even before inventory settles — and Unscanned), and the "Needs attention" list
  (Blocked + Suspicious, ≤8 rows). Inventory figures are placeholders ("—") until the
  first full walk settles.
- **Inventory** (`inventory/`): resizable 13-ecosystem source rail sorted
  alphabetically (default `BrowserExtension` / "Extensions", showing loaded/loading/
  unloaded counts and lazily loading a source on pick via `state::spawn_load_source`),
  virtualized 40-row paged 5-column responsive table (`PACKAGE`, `LOCATION`, `STATUS`
  with Known CVE chip when wide enough, `LAST SCANNED` with 1-minute relative timestamps
  and exact local hover tooltips — hidden below 620 px — and per-row scan action),
  sortable `PACKAGE` and `LAST SCANNED` headers (unscanned always last), header status
  filter menu (overlapping counts by design), searchable Location popover + Clear
  filters button, per-row live scan spinners crossfading the ecosystem mark via
  `ScanPhaseIndex`, and toolbar "Find libraries" + confirm-gated filtered batch scan.
  Rows with findings open the finding window.
- **Settings** (`shield/` + `settings/` + `usage/` + `prompts/` + `skills/`):
  resizable 5-section rail (`Pane::SettingsRail`) with trailing live badges —
  **Usage** (default, audit count), **Protection** (`ON`/`OFF`), **Model settings**
  (`ON`/`OFF`), **Prompts** (customized count), **Skills** (active count):
  - **Usage** (`usage/`): responsive 4-tile summary strip (Audits, Model tokens,
    Engine CPU, Estimated cost — recomputed at read time, never stored), 3 per-day
    bar charts (Audits, Engine CPU beside Verdicts split, Model tokens beside
    Jev/LLM split), and Last audit row.
  - **Protection** (`shield/`): CLI-shim and browser-extension guard switches,
    daily-audit switch + caret-aware arrow-key time field, Application updates card,
    and 40-row paged watched-folder CRUD with confirm-gated per-folder scan.
  - **Model settings** (`settings/`): Stage-4 Jev/LLM endpoints, Jev protocol
    segmented toggle (`SystemOne` vs `OpenAI-compatible`, auto-retargeting default
    base URLs), Temperature inputs (`[0.0, 2.0]`, default `0.0`, always shown for
    Generative LLM and conditionally for Jev under `OpenAI-compatible`), masked API
    key fields with eye toggle, provider-agnostic Models dropdown fetched on a
    background thread once a key is present (localhost needs none; `/systemone` tries
    `{parent}/models` before `{base}/models`), per-1M-token USD prices, and Test
    connection (real probe billed into `usage_db`).
  - **Prompts** (`prompts/`): three collapsible groups (Generative LLM prompt pair +
    request templates, shared context prose, Jev question set), word-level LCS diffs
    against calibrated engine defaults, managed Jev question set (reorder / disable /
    remove / rename preserving built-in `maps_to` / add custom / "Restore removed (N)"
    / broad-question-off warning / OpenAI-protocol calibration warning), confirm-gated
    "Reset all", and draft-until-"Save & apply" engine rebuild.
  - **Skills** (`skills/`): one row per skill (name, id, description, ecosystem +
    payload badges, per-skill opt-out switch, click identity to open that skill's
    folder), verbatim loader warnings, `~`-shortened folder path with 8-char digest
    epoch, "Open folder", "Create example" (`example-typosquat-beacons` with `SKILL-*`
    YARA rule), "Reload", and a pinned calibration footnote. Every action rebuilds the
    engine on a background thread and updates via `state::refresh_skills_snapshot`.
- **Finding window** (`finding_window/`): floating 980×680 detail window (800×520 min)
  for one package — conditional 280 px issue sidebar when >1 finding, automatic lead
  finding selection on open, Up/Down arrow navigation, finding kind chips (Known CVE /
  Vulnerability / Behavioural) + confidence %, multi-install `"N installs"` popover,
  remediation box, background-loaded evidence excerpt with highlighted lines (fallback
  to embedded snippet), "Open in editor", and "Mark safe" / "Undo safe mark" (requires
  content hash; patches window and inventory state locally).
- **Theme & UI kit** (`colors.rs`, `theme.rs`, `button/`, `ui/`): dark palette
  (Terminal Pitch `#0B0A09`, Warm Phosphor `#EFE9DF`, Safety Orange `#FF7B00`, Alert
  Vermilion `#FF5A2E`, Green `#28C840`, verified by WCAG contrast tests), IBM Plex
  Sans / Mono typography, rounded hardware-tooled radii (`CARD_RADIUS = 12`,
  `CTRL_RADIUS = 8`, `ROW_RADIUS = 6`, `CHIP_RADIUS = 6`), shared 32 px `Button` and
  `Switch` controls, status/verdict/severity chips (color lives in the dot only),
  `ui/vocab/` as the single wording source, resizable panes (`Sidebar`, `InventoryRail`,
  `SettingsRail`), canvas ring gauge, confirm dialog, and 40-row paging.
- Rendering is cache-snapshot based: `HomeViewCache` `(stamp_seq, period)`,
  `InventoryPageCache` `(stamp_seq, minute_bucket, filter, status, location, sort, page)`,
  and `ShieldViewCache` `(stamp_seq, folder_page)` rebuild only when their keys change.

## Root services

- **`ipc_server.rs`** — `Ping`/`OpenWindow`/`PreInstallScan`; `OpenWindow` and
  `PreInstallScan` set `bring_to_front_requested`; a pre-install scan runs
  `execute_remote_scan_blocking` and streams `Progress` frames back over the socket;
  an errored scan answers `SCAN_ERROR` (risk ≥ 100, allow false).
- **`ext_watcher.rs`** — watches `candidate_browser_extension_dirs()` (`Create`
  events only, guard-gated, with lifetime `recently_handled` dedup), moves a new
  extension into `~/.antibluff/quarantine`, enqueues a `PersistedScanSession` carrying
  `PersistedQuarantine`, and restores on allow. Best-effort: if the first rename fails,
  the scan runs in place and the quarantine move is owed on a deny.
- **`shim_installer.rs`** — creates/removes `~/.antibluff/bin` shims for the 7 tools
  (`npm`, `yarn`, `pnpm`, `pip`, `pip3`, `uv`, `brew`; symlinks on Unix, `.exe` copies
  on Windows) and one marker-tagged `PATH` export in `.zshrc`/`.bashrc` (legacy
  markers cleaned). Refuses to point shims at the GUI binary.
- **`tray_and_dock/`** — 64×64 RGBA wolf tray icon (`tray-icon.rgba`) + 4 tray
  commands (`OpenWindow`, `RunQuickScan` over first 5 discovered items,
  `ToggleCliShield`, `Quit`); macOS sets the 512×512 PNG wolf Dock/Cmd+Tab icon and
  Dock progress badge via `objc_msgSend` on the main thread; Linux runs the tray on a
  dedicated GTK thread and emits Unity LauncherEntry progress via `gdbus`; Windows
  uses left-click reopen / right-click context menu (Dock progress no-op).
- **`inventory_db.rs`** — `~/.antibluff/inventory.db`: one `inventory_item` table
  keyed by `scan_spec`, JSON bodies; uses `upsert` for mid-walk checkpoints and
  completed scan/safe-mark updates, and `replace_all` only after a settled walk so a
  quit mid-rescan preserves the previous snapshot.
- **`usage_db/`** — `~/.antibluff/usage.db`: one ledger row per scanned package
  (tokens in/out per model, CPU ms, wall ms, verdict, cache hits). Cost is never
  stored — dollars are recomputed at read time from current prices (`Yours` >
  `LocalFree` > `LiveFeed` ≈ > `Catalog` ≈ > unpriced lower bound).
- **`price_feed.rs`** — `~/.antibluff/prices-cache.json`: the tracked
  `pricepertoken.com` snapshot beside its fetch time, refreshed if older than 24 h
  (at open and inside the daily audit's headless run). A failed fetch keeps the cached
  snapshot; nothing here can fail a scan.
- **`open_finding/`** — anchor + `.dist-info`/`.egg-info` + suffix match with a
  capped walk (depth 5, 4000 entries) to resolve the file, an 80-line excerpt cap, and
  editor launch order Cursor -> VS Code -> Zed -> Sublime -> macOS `open -a` -> OS
  default.

## On-disk footprint

| Path | What |
|---|---|
| `~/.antibluff/config.json` | settings (watched folders, guards, scan options, Jev/LLM, prompts, skill opt-outs, audit/update prefs) |
| `~/.antibluff/state.json` | sessions, item records, interception log, recent scans, UI state (atomic writes) |
| `~/.antibluff/inventory.db` | discovered-inventory snapshot (SQLite WAL) |
| `~/.antibluff/usage.db` | usage ledger (SQLite WAL) |
| `~/.antibluff/prices-cache.json` | tracked `pricepertoken.com` snapshot + fetch time (atomic writes) |
| `~/.antibluff/skills/` | user detection skills (`SKILL.md`, optional `questions.json`/`context.json`/`rules/*.yar`) |
| `~/.antibluff/engine/` | embedded engine caches (`report-cache.redb`, `artifacts/`, owned by `antibluff-local`) |
| `~/.antibluff/quarantine/` | browser extensions held while their first scan runs |
| `~/.antibluff/update/` | staged release zip and binaries of a self-update |
| `~/.antibluff/bin/` | package-manager shims |
| `~/.antibluff/safe_marks.json` | local safe marks (sha256-keyed) |
| `~/.antibluff/audit.lock`, `audit.log` | audit PID lock + launchd stdout/stderr |
| `~/Library/LaunchAgents/com.antibluff.audit.plist` (Linux systemd user units, Windows `~/.antibluff/antibluff-audit-task.xml` + Task Scheduler) | scheduled-audit job |

## Invariants worth knowing

- Both SQLite stores hard-disable the real file under `cfg!(test)` unless overridden;
  write paths swallow errors so a broken DB degrades to empty reads, never crashes.
- IPC is fail-closed end to end: errored scans deny, and a shim that loses the
  connection before a `Decision` denies.
- Repaint is stamp-gated; an idle inventory must not rebuild several times a second.
- Notices hold ~4 s; a dismissed banner stays closed until a *different* banner
  arrives.
- Failed scans count as unscanned; marked-safe items carry no open findings;
  findings never promote a package past the engine's verdict.
- Per-row scans may run while another scan is in progress; whole-inventory scans
  are refused while one runs.

## Testing

160 unit tests across `crates/antibluff-app/src/` (covering discovery fixtures, scan
runtime queues/progress/reporting/row marks, usage ledger & pricing, finding resolution,
views/filters/sorting/paging, prompt diffs, settings, and WCAG contrast checks).
