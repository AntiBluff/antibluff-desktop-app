//! The local IPC endpoint `antibluff-shim` talks to: a TCP server on
//! `127.0.0.1:47921` answering ping, open-window, and pre-install scan
//! requests, with the scan verdict gating the intercepted install.

use crate::state::{SharedAppState, collect_all_findings, execute_remote_scan_blocking};
use antibluff_ipc::{
    APP_NAME, DEFAULT_IPC_TCP_ADDR, IpcRequest, IpcResponseFrame, ScanJobResponseDto,
};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

/// If an instance of the app is already listening on the local IPC port, ask
/// it to reopen/focus its main window and return `true` so this duplicate
/// process can exit cleanly. Needed on Windows and Linux (where clicking the
/// taskbar/launcher icon spawns a new process) and for CLI launches on macOS.
pub fn try_focus_existing_instance() -> bool {
    try_focus_instance_at(DEFAULT_IPC_TCP_ADDR)
}

fn try_focus_instance_at(addr: &str) -> bool {
    let Ok(sock_addr) = addr.parse::<SocketAddr>() else {
        return false;
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&sock_addr, Duration::from_millis(250)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));

    let Ok(mut payload) = serde_json::to_string(&IpcRequest::OpenWindow) else {
        return false;
    };
    payload.push('\n');
    if stream.write_all(payload.as_bytes()).is_err() || stream.flush().is_err() {
        return false;
    }

    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return false;
    }
    matches!(
        serde_json::from_str::<IpcResponseFrame>(line.trim()),
        Ok(IpcResponseFrame::Pong { .. })
    )
}

/// Start the local IPC server (`127.0.0.1:47921`) that receives pre-install scan requests
/// from `antibluff-shim` (`npm`, `yarn`, `pnpm`, `pip`, `uv`, `brew`) and blocks installation
/// until the in-app engine completes the scan and returns a verdict.
pub fn start_ipc_server(state: SharedAppState) {
    std::thread::spawn(move || {
        let listener = match TcpListener::bind(DEFAULT_IPC_TCP_ADDR) {
            Ok(listener) => listener,
            Err(err) => {
                // Usually a second app instance: the first one already owns the port.
                // Shims then fail to connect and fail closed, by design.
                tracing::warn!("could not bind the IPC listener at {DEFAULT_IPC_TCP_ADDR}: {err}");
                return;
            }
        };
        for stream in listener.incoming().flatten() {
            let state_clone = state.clone();
            std::thread::spawn(move || {
                handle_ipc_client(stream, state_clone);
            });
        }
    });
}

/// Serve one shim connection: parse a single JSON request line and answer it
/// with a pong, streamed progress frames, and a final allow/block decision.
fn handle_ipc_client(mut stream: TcpStream, state: SharedAppState) {
    let Ok(reader_stream) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(reader_stream);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
        return;
    }

    let Ok(req) = serde_json::from_str::<IpcRequest>(line.trim()) else {
        return;
    };

    match req {
        IpcRequest::Ping => {
            // `licensed` once meant "a license is active"; with the engine inside the app it
            // simply reports that scanning is available, which it always is.
            let active_scan = state
                .lock()
                .ok()
                .and_then(|guard| guard.active_scan.as_ref().map(|s| s.target_summary.clone()));
            let _ = send_frame(
                &mut stream,
                &IpcResponseFrame::Pong {
                    licensed: true,
                    active_scan,
                },
            );
        }
        IpcRequest::OpenWindow => {
            if let Ok(mut guard) = state.lock() {
                guard.bring_to_front_requested = true;
            }
            let _ = send_frame(
                &mut stream,
                &IpcResponseFrame::Pong {
                    licensed: true,
                    active_scan: None,
                },
            );
        }
        IpcRequest::PreInstallScan {
            package_manager,
            raw_command: _,
            cwd: _,
            targets,
        } => {
            if let Ok(mut guard) = state.lock() {
                guard.bring_to_front_requested = true;
            }
            let trigger_source = format!("cli_intercept:{}", package_manager);

            let res = execute_remote_scan_blocking(&state, targets, &trigger_source, |ev| {
                let _ = send_frame(
                    &mut stream,
                    &IpcResponseFrame::Progress {
                        stage: ev.stage.clone(),
                        progress_pct: ev.progress_pct,
                        message: ev.message.clone(),
                        current_item: ev.current_item.clone(),
                    },
                );
            });

            let decision = decision_from_scan_result(res);
            let _ = send_frame(&mut stream, &decision);
        }
    }
}

/// Turn an aggregated scan session outcome into a fail-closed IPC `Decision` frame.
fn decision_from_scan_result(res: anyhow::Result<ScanJobResponseDto>) -> IpcResponseFrame {
    match res {
        Ok(job) if job.status != "failed" => {
            let verdict = job
                .overall_verdict
                .clone()
                .unwrap_or_else(|| "CLEAN".to_string());
            let findings = collect_all_findings(&job);
            let summary = format!(
                "{APP_NAME} scanned {} package(s) -> Verdict: {} (Risk Score: {}/100, {} findings)",
                job.reports.len(),
                verdict,
                job.max_risk_score,
                findings.len()
            );
            IpcResponseFrame::Decision {
                allow_installation: job.allow_installation,
                verdict,
                risk_score: job.max_risk_score,
                summary,
                findings,
            }
        }
        Ok(job) => IpcResponseFrame::Decision {
            allow_installation: false,
            verdict: "SCAN_ERROR".to_string(),
            risk_score: job.max_risk_score.max(100),
            summary: job
                .error_message
                .clone()
                .unwrap_or_else(|| format!("{APP_NAME} pre-install scan failed (fail-closed)")),
            findings: collect_all_findings(&job),
        },
        Err(e) => IpcResponseFrame::Decision {
            allow_installation: false,
            verdict: "SCAN_ERROR".to_string(),
            risk_score: 100,
            summary: format!(
                "{APP_NAME} pre-install scan did not complete (fail-closed): {}",
                e
            ),
            findings: Vec::new(),
        },
    }
}

/// Write one response frame as a newline-terminated JSON line and flush it. A frame that
/// cannot be serialized (practically impossible for these DTOs) is reported as an error so
/// the caller can drop the connection instead of assuming the shim was answered.
fn send_frame(stream: &mut TcpStream, frame: &IpcResponseFrame) -> std::io::Result<()> {
    let mut json_line = serde_json::to_string(frame).map_err(std::io::Error::other)?;
    json_line.push('\n');
    stream.write_all(json_line.as_bytes())?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::RuntimeAppState;
    use antibluff_ipc::AppPersistedConfig;

    #[test]
    fn focus_handoff_wakes_existing_instance_and_sets_flag() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("ephemeral loopback listener");
        let addr = listener.local_addr().expect("listener addr").to_string();
        let state = RuntimeAppState::scheduled_audit_state(AppPersistedConfig::default(), vec![]);
        let server_state = state.clone();

        let server = std::thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                handle_ipc_client(stream, server_state);
            }
        });

        assert!(try_focus_instance_at(&addr));
        server.join().expect("server thread finished");
        assert!(state.lock().expect("state lock").bring_to_front_requested);
    }

    #[test]
    fn focus_handoff_returns_false_when_nothing_is_listening() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("ephemeral loopback listener");
        let addr = listener.local_addr().expect("listener addr").to_string();
        drop(listener);

        assert!(!try_focus_instance_at(&addr));
    }

    #[test]
    fn decision_from_failed_multi_target_job_fails_closed_and_keeps_findings() {
        let mut job = antibluff_ipc::ScanJobResponseDto {
            id: uuid::Uuid::new_v4(),
            trigger_source: "cli_intercept:npm".to_string(),
            targets: vec!["npm:bad@1.0.0".to_string(), "npm:missing@1.0.0".to_string()],
            options: antibluff_ipc::ScanOptionsDto::default(),
            status: "failed".to_string(),
            current_stage: "complete".to_string(),
            progress_pct: 100,
            current_item: None,
            overall_verdict: Some("MALICIOUS_OR_CRITICAL".to_string()),
            max_risk_score: 92,
            allow_installation: false,
            reports: vec![antibluff_ipc::ScanReportDto {
                scanned_at: chrono::Utc::now(),
                resolved_name: "bad".to_string(),
                resolved_version: "1.0.0".to_string(),
                archive_sha256: "aa".repeat(32),
                files_scanned: 1,
                risk_score: 92,
                verdict: "MALICIOUS_OR_CRITICAL".to_string(),
                findings: vec![antibluff_ipc::FindingDto {
                    rule_id: "AST-TAINT-RCE-001".to_string(),
                    title: "Remote code execution".to_string(),
                    description: String::new(),
                    severity: "CRITICAL".to_string(),
                    confidence: "High".to_string(),
                    category: "rce".to_string(),
                    engine: "static".to_string(),
                    file_path: Some("install.js".to_string()),
                    start_line: Some(1),
                    end_line: None,
                    evidence_snippet: None,
                    cve_ids: Vec::new(),
                    remediation: None,
                }],
                engine_version: "test".to_string(),
                cache_hit: false,
                usage: None,
            }],
            error_message: Some("package not found".to_string()),
            created_at: chrono::Utc::now(),
            completed_at: Some(chrono::Utc::now()),
        };

        let frame = decision_from_scan_result(Ok(job.clone()));
        match frame {
            IpcResponseFrame::Decision {
                allow_installation,
                verdict,
                risk_score,
                summary,
                findings,
            } => {
                assert!(!allow_installation);
                assert_eq!(verdict, "SCAN_ERROR");
                assert_eq!(risk_score, 100);
                assert_eq!(summary, "package not found");
                assert_eq!(findings.len(), 1);
            }
            other => panic!("expected Decision frame, got {other:?}"),
        }

        // Completed aggregated job reports worst verdict and blocks installation.
        job.status = "completed".to_string();
        job.error_message = None;
        let frame = decision_from_scan_result(Ok(job));
        match frame {
            IpcResponseFrame::Decision {
                allow_installation,
                verdict,
                risk_score,
                findings,
                ..
            } => {
                assert!(!allow_installation);
                assert_eq!(verdict, "MALICIOUS_OR_CRITICAL");
                assert_eq!(risk_score, 92);
                assert_eq!(findings.len(), 1);
            }
            other => panic!("expected Decision frame, got {other:?}"),
        }
    }
}
