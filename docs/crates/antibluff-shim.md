# antibluff-shim

A single small binary — the pre-install gate. Installed into `~/.antibluff/bin`
under the names `npm`, `yarn`, `pnpm`, `pip`, `pip3`, `uv`, `brew`, it intercepts
install commands, stages artifacts for scanning where supported, and only then
lets the real install run. Its only internal workspace dependency is `antibluff-ipc`
(alongside external crates `anyhow`, `serde`, and `serde_json`).

## Modules & tests

Five source files (`main.rs`, `targets.rs`, `staging.rs`, `ipc_client.rs`, `exec.rs`)
with 4 unit tests (1 in `targets.rs`, 3 in `staging.rs`).

## Architecture diagram

```mermaid
flowchart TD
    Start["CLI invocation (npm / yarn / pnpm / pip / pip3 / uv / brew)"] --> Identify["main.rs: detect tool (ANTIBLUFF_SHIM_TOOL or argv0)"]
    Identify --> Bypass{"ANTIBLUFF_BYPASS=1 or non-install subcommand?"}
    Bypass -- Yes --> Real["exec.rs: spawn real tool on PATH (skip ~/.antibluff/bin)"]
    Bypass -- No --> Targets["targets.rs: extract & normalize specs (npm: / pypi: / brew:)"]
    Targets --> HasTargets{"Any targets extracted?"}
    HasTargets -- No --> Real
    HasTargets -- Yes --> Stage["staging.rs: download-only into temp dir (or brew cache)"]
    Stage -.->|"staging failure: fallback to raw spec"| IPC
    Stage --> IPC["ipc_client.rs: PreInstallScan over TCP 127.0.0.1:47921"]
    IPC --> App["antibluff-app: ipc_server"]
    App -->|"Progress frames -> stderr"| IPC
    App -->|"Decision frame"| Cleanup["Delete temp staging dir unconditionally"]
    Cleanup --> Decide{"allow_installation == true?"}
    Decide -- Yes --> Real
    Decide -- "No or connection error (fail-closed)" --> Deny["Print findings (up to 8) & exit 1"]
```

## Interception flow

1. **Identify the tool** from `ANTIBLUFF_SHIM_TOOL` or `argv0`'s basename (stripping
   a trailing `.exe`, defaulting to `"npm"` if unavailable). Non-install subcommands
   and `ANTIBLUFF_BYPASS=1` skip scanning and invoke the real binary directly.
2. **Extract targets** (`targets.rs`): install subcommands are recognized per tool
   and normalized to `npm:` / `pypi:` / `brew:` specs:
   - `npm` / `pnpm`: `install`, `i`, `add`, `ci` (explicit args, or `cwd/package.json`
     when no positional packages are given).
   - `yarn`: `add` (explicit args only), `install`, or bare `yarn` with no positional
     subcommand (reads `cwd/package.json`).
   - `pip` / `pip3`: `install` (explicit args, or `-r <path>` / `--requirement <path>`
     resolved against `cwd`; stops at the first matching flag, separate-token form
     only; does **not** fall back to `cwd/requirements.txt` automatically).
   - `uv`: `pip install` or `add` (positional arguments only — does **not** parse
     `-r`/`--requirement` files).
   - `brew`: `install` or `reinstall`.
   - Manifest caps: `package.json` reads `dependencies` and `devDependencies` (up to
     25 entries per section, stripping leading `^`/`~`); requirements files inspect
     the first 35 raw lines before filtering blanks, `#` comments, and `-` options.
   - If an install command yields zero targets (e.g., missing/invalid `package.json`,
     unreadable requirements file, or `pip install` / `yarn add` / `brew install` with
     no targets), the shim skips IPC scanning and passes straight through to the real
     tool.
   - Positional parsing filters out tokens starting with `-`, so argument values after
     space-separated flags (e.g., `--registry <url>`) remain in the positional list.
3. **Stage, download-only** (`staging.rs`): creates a temp directory
   (`<temp_dir>/antibluff-install-check-<pid>-<unix_millis>`) and downloads each target
   without extraction or lifecycle scripts:
   - `npm`, `yarn`, and `pnpm` all invoke `npm pack <spec>` into the temp dir (reading
     the last `.tgz` line on stdout).
   - `pip` invokes `pip download <spec> --no-deps -d <dir>`, `pip3` invokes
     `pip3 download <spec> --no-deps -d <dir>`, and `uv` invokes `pip3 download`
     falling back to `pip download`, each selecting the newest file landed in the
     temp dir.
   - `brew` invokes `brew fetch <formula>` and resolves the cached file via
     `brew --cache --bottle <formula>` then `brew --cache <formula>` (leaving the
     artifact in Homebrew's cache).
   - Staging subprocesses invoke `npm`/`pip3`/`pip`/`brew` via `PATH` without setting
     `ANTIBLUFF_BYPASS=1` (relying on `pack`/`download`/`fetch`/`--cache` not being
     intercepted as installs). If temp-dir creation or a per-target download fails,
     staging falls back to scanning the raw spec so the app fetches it itself.
4. **Ask the app** (`ipc_client.rs`): newline-delimited JSON over TCP
   `127.0.0.1:47921` (`IpcRequest::PreInstallScan`), streaming `Progress` frames to
   stderr (silently ignoring blank lines, malformed JSON, and `Pong` frames) until a
   final `Decision` frame arrives (displaying at most 8 findings on stderr). The temp
   staging directory is deleted unconditionally right after the IPC call, even on
   error.
5. **Gate** (`exec.rs`): deny -> exit `1` with the block message; allow ->
   `exec_real_tool` finds the genuine binary on `PATH` (excluding `~/.antibluff/bin`
   by path equality; on Windows appending `.exe` and checking `is_file()` only, not
   `.cmd` wrappers), spawns it as a child process with inherited stdio, waits for it,
   and returns its exit code (or `1` if terminated by a signal).

## Failure policy (fail-closed)

- 3 s connect timeout, 300 s read timeout.
- A closed connection or error before a `Decision` fails the install (exit `1`).
- The app's side is fail-closed too: an errored scan answers `SCAN_ERROR` with
  `allow_installation: false`.

## Notes

- For `npm`, `pip`/`pip3`, and `brew`, the real install can reuse the tool's own
  cache (`yarn`, `pnpm`, and `uv` stage via `npm pack` / `pip download`, so their
  native caches are not populated by staging).
- `pip` staging locates the downloaded artifact as the newest file in the private
  staging dir (assumes serial downloads).
- Coverage is capped: very large `package.json` (>25 per section) or requirements
  (>35 lines) installs are only partially pre-scanned.
- The server side lives in `crates/antibluff-app/src/ipc_server.rs`; the wire types
  live in `antibluff-ipc`.
