//! Local IPC client for requesting pre-install scan verdicts from the running desktop app.

use antibluff_ipc::{APP_NAME, DEFAULT_IPC_TCP_ADDR, IpcRequest, IpcResponseFrame};
use anyhow::{Context, Result};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const READ_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_DISPLAYED_FINDINGS: usize = 8;

/// Request a pre-install scan from the running `antibluff-app` desktop agent over local IPC.
/// Fails closed if the desktop app is unreachable or disconnects before returning a verdict.
pub(crate) fn request_pre_install_scan(
    package_manager: &str,
    raw_command: &[String],
    cwd: &str,
    targets: &[String],
) -> Result<bool> {
    let addr: SocketAddr = DEFAULT_IPC_TCP_ADDR
        .parse()
        .with_context(|| format!("Invalid IPC address: {DEFAULT_IPC_TCP_ADDR}"))?;
    let mut stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT).with_context(|| {
        format!(
            "Failed to connect to {APP_NAME} ({DEFAULT_IPC_TCP_ADDR}). \
             Make sure {APP_NAME} is running in your menu bar."
        )
    })?;

    let _ = stream.set_read_timeout(Some(READ_TIMEOUT));

    let req = IpcRequest::PreInstallScan {
        package_manager: package_manager.to_string(),
        raw_command: raw_command.to_vec(),
        cwd: cwd.to_string(),
        targets: targets.to_vec(),
    };

    let mut payload = serde_json::to_string(&req)?;
    payload.push('\n');
    stream.write_all(payload.as_bytes())?;
    stream.flush()?;

    read_scan_decision(BufReader::new(stream))
}

/// Stream NDJSON response frames until a final `Decision` arrives.
fn read_scan_decision(reader: BufReader<TcpStream>) -> Result<bool> {
    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(frame) = serde_json::from_str::<IpcResponseFrame>(trimmed) else {
            continue;
        };

        match frame {
            IpcResponseFrame::Progress {
                stage,
                progress_pct,
                message,
                current_item: _,
            } => {
                eprintln!(
                    "\x1b[33m[{APP_NAME} Scan {progress_pct:>3}%]\x1b[0m [{stage}] {message}"
                );
            }
            IpcResponseFrame::Decision {
                allow_installation,
                verdict,
                risk_score,
                summary,
                findings,
            } => {
                eprintln!(
                    "\x1b[1m[{APP_NAME} Verdict]\x1b[0m {verdict} (Risk Score: {risk_score}/100): {summary}"
                );
                for (i, finding) in findings.iter().take(MAX_DISPLAYED_FINDINGS).enumerate() {
                    eprintln!(
                        "  {}. [{}] {} ({}): {}",
                        i + 1,
                        finding.severity,
                        finding.rule_id,
                        finding.engine,
                        finding.title
                    );
                    if let Some(rem) = &finding.remediation {
                        eprintln!("     Remediation: {rem}");
                    }
                }
                return Ok(allow_installation);
            }
            IpcResponseFrame::Pong { .. } => {}
        }
    }

    anyhow::bail!("{APP_NAME} closed the connection before returning a scan decision")
}
