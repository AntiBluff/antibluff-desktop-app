//! Wire frames for the local IPC link: newline-delimited JSON over a loopback TCP
//! socket, where `antibluff-shim` asks and the desktop app answers.

use serde::{Deserialize, Serialize};

use crate::scan::FindingDto;

/// Request sent over local IPC from `antibluff-shim` to `antibluff-app` before package installation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum IpcRequest {
    /// Scan these targets before letting the package manager run; the app answers with
    /// [`IpcResponseFrame::Progress`] frames and a final [`IpcResponseFrame::Decision`].
    PreInstallScan {
        /// Which package manager invoked the shim ("npm", "pip", "brew", …).
        package_manager: String,
        /// The full command the user typed, kept for context.
        raw_command: Vec<String>,
        /// Directory the install was launched from.
        cwd: String,
        /// Target specs to scan, e.g. `npm:left-pad@1.3.0`.
        targets: Vec<String>,
    },
    /// Bring the app's window to the front; no scan, answered with a [`IpcResponseFrame::Pong`].
    OpenWindow,
    /// Liveness probe, answered with a [`IpcResponseFrame::Pong`].
    Ping,
}

/// Newline-delimited JSON response frames streamed from `antibluff-app` back to `antibluff-shim`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "frame", rename_all = "snake_case")]
pub enum IpcResponseFrame {
    /// One progress tick while a pre-install scan runs.
    Progress {
        /// Short machine stage name, e.g. `downloading`.
        stage: String,
        /// 0–100 completion estimate for the whole scan.
        progress_pct: u8,
        /// Human-readable line for the shim to print.
        message: String,
        /// The target currently being scanned, when the stage works on one at a time.
        current_item: Option<String>,
    },
    /// The final answer to a [`IpcRequest::PreInstallScan`]: whether the shim may let
    /// the install proceed, and why.
    Decision {
        /// Fail-closed gate result: `true` only when every target scanned clean or low-risk.
        allow_installation: bool,
        /// Worst verdict across all targets, e.g. `MALICIOUS_OR_CRITICAL`.
        verdict: String,
        /// The engine's numeric risk score for the worst report.
        risk_score: u32,
        /// One-paragraph justification for the decision.
        summary: String,
        /// The findings backing the verdict, most severe first.
        findings: Vec<FindingDto>,
    },
    /// Reply to [`IpcRequest::Ping`] and [`IpcRequest::OpenWindow`].
    Pong {
        /// Legacy field: always true now that the scan engine lives inside the app.
        licensed: bool,
        /// Summary of the scan currently running, when one is.
        active_scan: Option<String>,
    },
}
