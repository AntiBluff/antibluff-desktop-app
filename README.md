<p align="center">
  <img src="assets/logo.svg" alt="AntiBluff Logo" width="120" />
</p>

<h1 align="center">AntiBluff Desktop App</h1>

<p align="center">
  <strong>Native GPU-accelerated Rust workstation supply-chain firewall &amp; threat monitor powered by <a href="https://github.com/AntiBluff/antibluff-engine">AntiBluff Engine</a>.</strong>
</p>

<p align="center">
  <a href="https://github.com/AntiBluff/antibluff-desktop-app/actions/workflows/ci.yml"><img src="https://github.com/AntiBluff/antibluff-desktop-app/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/AntiBluff/antibluff-desktop-app/releases/latest"><img src="https://img.shields.io/github/v/release/AntiBluff/antibluff-desktop-app?color=00c853&label=release" alt="Latest Release" /></a>
  <a href="https://github.com/AntiBluff/antibluff-engine"><img src="https://img.shields.io/badge/Engine-antibluff--engine-0f766e" alt="AntiBluff Engine" /></a>
  <a href="https://github.com/AntiBluff/antibluff-benchmarks"><img src="https://img.shields.io/badge/Benchmarks-99.19%25%20Recall%20%7C%200.20%25%20FPR-16a34a" alt="Verified Benchmarks" /></a>
  <img src="https://img.shields.io/badge/platforms-macOS%20%7C%20Linux%20%7C%20Windows-lightgrey" alt="Platforms" />
  <img src="https://img.shields.io/badge/license-MIT-blue" alt="License" />
</p>

---

**AntiBluff Desktop App** brings continuous, real-time supply-chain security to developer workstations with a native GPUI desktop interface, embedded [AntiBluff Engine](https://github.com/AntiBluff/antibluff-engine), pre-install CLI shims, browser extension guard, and automatic GitHub release updates.

<p align="center">
  <a href="assets/demo.mp4">
    <img src="assets/demo.gif" alt="AntiBluff Desktop App Demo" width="100%" />
  </a>
  <br />
  <sub><em>Click the preview above to view the full-resolution demo (<a href="assets/demo.mp4">assets/demo.mp4</a>).</em></sub>
</p>

## Verified Benchmark Results (100% Local AI)

AntiBluff's embedded engine and 100% on-device local AI verification stack (`tev1` via Ollama + `Qwen4-35B-A3B-Q8_0` via `llama-server`, zero cloud API calls, zero code leaving the workstation) were evaluated across **3,251 real-world packages**. Full dataset manifests, SHA-256 digests, sanitized per-package verdicts, and step-by-step replication scripts are available in [`AntiBluff/antibluff-benchmarks`](https://github.com/AntiBluff/antibluff-benchmarks):

| Metric | Result | Benchmark Cohort & Policy |
|---|---:|---|
| **Blind Malicious Recall** | **99.19%** (`1,230 / 1,240`) | `1,251` clustered DataDog malicious samples evaluated **blind** (`--no-osv --no-registry-metadata`; `11` zero-file dataset ZIPs excluded per DataDog GuardDog methodology) |
| **Compromised Library Recall (`compromised_lib`)** | **99.78%** (`453 / 454`) | Backdoored / trojanized upstream package releases |
| **Benign False-Positive Rate** | **0.20%** (`4 / 1,999`) | Top `2,000` `npm` and `PyPI` packages by download volume (**0.00%** FPR across top `1,000` `npm` packages) |
| **Specificity / Precision / F1 / MCC** | **99.80%** / **99.68%** / **99.43%** / **0.9909** | `2,588` packages audited locally (`24,513` `tev1` requests, `421` `Qwen4-35B-A3B` escalations, `0` cloud calls) |

## Key Capabilities

- **13-Ecosystem Workstation Discovery:** Automatically inventories `npm`, `PyPI`, `Homebrew`, `VS Code`, `Cursor`, `Browser Extensions`, `Obsidian`, `Oh My Zsh`, `ComfyUI`, `Figma`, `Insomnia`, `Neovim`, and `Raycast`.
- **Pre-Install CLI Gate (`antibluff-shim`):** Intercepts `npm`, `yarn`, `pnpm`, `pip`, `uv`, and `brew` installs over local IPC and blocks malicious or suspicious packages before execution.
- **Browser Extension Quarantine Guard:** Watches Chrome, Brave, Edge, and Arc extension folders in real time.
- **Scheduled Daily Audits:** Native OS scheduler integration (`launchd`, `systemd`, Windows Task Scheduler).
- **Usage, Cost & Audit Analytics:** SQLite WAL stores (`inventory.db`, `usage.db`) with daily activity charts, token/CPU tracking, and spend estimation.
- **Automatic Self-Updates:** Polls [`AntiBluff/antibluff-desktop-app`](https://github.com/AntiBluff/antibluff-desktop-app) GitHub Releases, verifies `.sha256` sidecar checksums, extracts `antibluff-app` and `antibluff-shim`, and applies updates automatically.

## Architecture

```mermaid
flowchart TD
    CLI["CLI Installs (npm / yarn / pnpm / pip / pip3 / uv / brew)"]
    Browser["Browser Extension Folders (Chrome / Brave / Edge / Arc)"]
    OSched["OS Scheduler (launchd / systemd / schtasks)"]

    CLI --> Shim["antibluff-shim (~/.antibluff/bin)"]
    Shim -->|"IPC TCP 127.0.0.1:47921"| App

    subgraph App["antibluff-app (GPUI Desktop App)"]
        IPC["ipc_server (fail-closed gate)"]
        ExtGuard["ext_watcher (quarantine guard)"]
        Sched["audit_schedule (--scheduled-audit)"]
        Disc["13-Ecosystem Discovery"]
        Scan["scan_runtime"]
        UI["Views & Tray Icon"]
        Updater["Auto-Updater (GitHub Releases)"]
        DB[("SQLite WAL: inventory.db / usage.db")]
    end

    Browser --> ExtGuard
    OSched --> Sched
    IPC --> Scan
    ExtGuard --> Scan
    Sched --> Scan
    Disc --> DB
    Scan --> DB
    UI --> Scan

    Scan --> Local["antibluff-local (in-process runner & redb cache)"]
    Local --> Engine["antibluff-engine"]
    App -.-> Shared["antibluff-ipc (shared DTOs, config & paths)"]
    Local -.-> Shared
    Shim -.-> Shared
```

## Workspace Crates

| Crate | Purpose |
|---|---|
| `antibluff-app` | Native GPUI desktop application, tray icon, discovery walkers, and auto-updater |
| `antibluff-local` | Embedded `antibluff-engine` scan runner, progress events, and result cache |
| `antibluff-shim` | Lightweight pre-install CLI interceptor binary |
| `antibluff-ipc` | Shared IPC protocol, persisted config, and branding definitions |

## Building from Source

Clone both repositories as siblings (`antibluff` and `antibluff_app`):

```bash
git clone https://github.com/AntiBluff/antibluff-engine.git antibluff
git clone https://github.com/AntiBluff/antibluff-desktop-app.git antibluff_app
cd antibluff_app

# Run workspace tests
cargo test --workspace

# Build optimized release binaries (antibluff-app + antibluff-shim)
cargo build --release

# macOS: package AntiBluff.app with native icon
bash packaging/macos/bundle_app.sh
```

## Automated Cross-Platform Releases

Every push to `main` (or `engine-updated` dispatch from `AntiBluff/antibluff-engine`) automatically increments the semantic version tag (`vX.Y.Z`) and publishes signed cross-platform archives:

- **macOS (Apple Silicon):** `antibluff-app-<ver>-aarch64-apple-darwin.zip` (Developer ID signed, Apple notarized, stapled `AntiBluff.app` with native icon)
- **Linux (x86_64):** `antibluff-app-<ver>-x86_64-unknown-linux-gnu.zip` (`antibluff-app`, `antibluff-shim`, icon, and `.desktop` entry)
- **Windows (x86_64):** `antibluff-app-<ver>-x86_64-pc-windows-msvc.zip` (`antibluff-app.exe`, `antibluff-shim.exe`, and `AppIcon.ico`)

All release archives include individual `.sha256` sidecars (used by the built-in auto-updater) plus a combined `SHA256SUMS.txt`.

## License

MIT
