//! Local IPC client for requesting pre-install scan verdicts from the running desktop app.

use antibluff_ipc::{
    APP_NAME, CachedDecision, DEFAULT_IPC_TCP_ADDR, FindingDto, IpcRequest, IpcResponseFrame,
};
use anyhow::{Context, Result};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const CACHE_CHECK_READ_TIMEOUT: Duration = Duration::from_secs(5);
const READ_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_DISPLAYED_FINDINGS: usize = 8;

/// Outcome of the pre-staging warm-cache check against the running desktop app.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CacheCheckOutcome {
    /// Warm cache answered the entire request (either all targets clean/allowed, or a
    /// cached target already failed policy and blocked immediately).
    Decided(bool),
    /// These targets missed the warm cache (or are unpinned) and still need staging + scanning.
    NeedsScan(Vec<String>),
}

/// Fast-path warm-cache check before staging tarballs.
///
/// Fails closed if the desktop app is unreachable; falls back to scanning all targets if
/// an older app instance does not understand `CheckCachedVerdicts`.
pub(crate) fn check_cached_verdicts(
    package_manager: &str,
    targets: &[String],
) -> Result<CacheCheckOutcome> {
    check_cached_verdicts_at(DEFAULT_IPC_TCP_ADDR, package_manager, targets)
}

pub(crate) fn check_cached_verdicts_at(
    ipc_addr: &str,
    package_manager: &str,
    targets: &[String],
) -> Result<CacheCheckOutcome> {
    let mut stream = connect_ipc(ipc_addr, CACHE_CHECK_READ_TIMEOUT)?;
    let req = IpcRequest::CheckCachedVerdicts {
        package_manager: package_manager.to_string(),
        targets: targets.to_vec(),
    };
    send_request(&mut stream, &req)?;

    let reader = BufReader::new(stream);
    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(frame) = serde_json::from_str::<IpcResponseFrame>(trimmed) else {
            continue;
        };
        if let IpcResponseFrame::CacheStatus {
            missing_targets,
            decision,
        } = frame
        {
            if let Some(CachedDecision {
                allow_installation,
                verdict,
                risk_score,
                summary,
                findings,
            }) = decision
            {
                print_verdict(&verdict, risk_score, &summary, &findings);
                return Ok(CacheCheckOutcome::Decided(allow_installation));
            }
            return Ok(CacheCheckOutcome::NeedsScan(missing_targets));
        }
    }

    // Older desktop app instances close the socket on unknown request variants; fall back
    // to staging and scanning every target.
    Ok(CacheCheckOutcome::NeedsScan(targets.to_vec()))
}

/// Request a pre-install scan from the running `antibluff-app` desktop agent over local IPC.
/// Fails closed if the desktop app is unreachable or disconnects before returning a verdict.
pub(crate) fn request_pre_install_scan(
    package_manager: &str,
    raw_command: &[String],
    cwd: &str,
    targets: &[String],
    source_specs: &[String],
) -> Result<bool> {
    request_pre_install_scan_at(
        DEFAULT_IPC_TCP_ADDR,
        package_manager,
        raw_command,
        cwd,
        targets,
        source_specs,
    )
}

pub(crate) fn request_pre_install_scan_at(
    ipc_addr: &str,
    package_manager: &str,
    raw_command: &[String],
    cwd: &str,
    targets: &[String],
    source_specs: &[String],
) -> Result<bool> {
    let mut stream = connect_ipc(ipc_addr, READ_TIMEOUT)?;

    let req = IpcRequest::PreInstallScan {
        package_manager: package_manager.to_string(),
        raw_command: raw_command.to_vec(),
        cwd: cwd.to_string(),
        targets: targets.to_vec(),
        source_specs: source_specs.to_vec(),
    };

    send_request(&mut stream, &req)?;
    read_scan_decision(BufReader::new(stream))
}

fn connect_ipc(ipc_addr: &str, read_timeout: Duration) -> Result<TcpStream> {
    let addr: SocketAddr = ipc_addr
        .parse()
        .with_context(|| format!("Invalid IPC address: {ipc_addr}"))?;
    let stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT).with_context(|| {
        format!(
            "Failed to connect to {APP_NAME} ({ipc_addr}). \
             Make sure {APP_NAME} is running in your menu bar."
        )
    })?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(read_timeout));
    Ok(stream)
}

fn send_request(stream: &mut TcpStream, req: &IpcRequest) -> Result<()> {
    let mut payload = serde_json::to_string(req)?;
    payload.push('\n');
    stream.write_all(payload.as_bytes())?;
    stream.flush()?;
    Ok(())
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
                print_verdict(&verdict, risk_score, &summary, &findings);
                return Ok(allow_installation);
            }
            IpcResponseFrame::CacheStatus { .. } | IpcResponseFrame::Pong { .. } => {}
        }
    }

    anyhow::bail!("{APP_NAME} closed the connection before returning a scan decision")
}

fn print_verdict(verdict: &str, risk_score: u32, summary: &str, findings: &[FindingDto]) {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn check_cached_verdicts_returns_immediate_decision_on_warm_hit() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("loopback listener");
        let addr = listener.local_addr().unwrap().to_string();

        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let req: IpcRequest = serde_json::from_str(line.trim()).unwrap();
            assert!(matches!(req, IpcRequest::CheckCachedVerdicts { .. }));

            let frame = IpcResponseFrame::CacheStatus {
                missing_targets: Vec::new(),
                decision: Some(CachedDecision {
                    allow_installation: true,
                    verdict: "CLEAN".to_string(),
                    risk_score: 0,
                    summary: "cached clean".to_string(),
                    findings: Vec::new(),
                }),
            };
            let mut out = serde_json::to_string(&frame).unwrap();
            out.push('\n');
            stream.write_all(out.as_bytes()).unwrap();
            stream.flush().unwrap();
        });

        let outcome = check_cached_verdicts_at(&addr, "npm", &["npm:ms@2.1.3".to_string()])
            .expect("cache check succeeds");
        assert_eq!(outcome, CacheCheckOutcome::Decided(true));
        server.join().unwrap();
    }

    #[test]
    fn check_cached_verdicts_returns_only_missing_targets_on_partial_hit() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("loopback listener");
        let addr = listener.local_addr().unwrap().to_string();

        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();

            let frame = IpcResponseFrame::CacheStatus {
                missing_targets: vec!["npm:chalk@5.3.0".to_string()],
                decision: None,
            };
            let mut out = serde_json::to_string(&frame).unwrap();
            out.push('\n');
            stream.write_all(out.as_bytes()).unwrap();
            stream.flush().unwrap();
        });

        let outcome = check_cached_verdicts_at(
            &addr,
            "npm",
            &["npm:ms@2.1.3".to_string(), "npm:chalk@5.3.0".to_string()],
        )
        .expect("cache check succeeds");
        assert_eq!(
            outcome,
            CacheCheckOutcome::NeedsScan(vec!["npm:chalk@5.3.0".to_string()])
        );
        server.join().unwrap();
    }
}
