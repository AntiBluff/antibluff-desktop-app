//! Multi-job session verdict aggregation.
//!
//! A single pre-install check or multi-target session runs one engine job per
//! target (sequentially or in parallel batches). This accumulator merges every
//! job's reports, findings, worst verdict, highest risk score, and failure
//! status so a clean trailing target can never mask an earlier block or error.

use antibluff_ipc::{ScanJobResponseDto, verdict_rank};

/// Aggregates all jobs executed during a persisted scan session into one
/// combined [`ScanJobResponseDto`] for callers that act on the whole session
/// (pre-install IPC decisions and quarantine settlement).
#[derive(Debug, Default)]
pub(in crate::scan_runtime) struct SessionAccumulator {
    aggregated: Option<ScanJobResponseDto>,
    failures: Vec<String>,
}

impl SessionAccumulator {
    pub(in crate::scan_runtime) fn new() -> Self {
        Self::default()
    }

    /// Merge one completed (or engine-failed) job into the session outcome.
    pub(in crate::scan_runtime) fn record_job(&mut self, job: ScanJobResponseDto) {
        let job_failed = job.status == "failed";
        if job_failed {
            self.failures.push(
                job.error_message
                    .clone()
                    .unwrap_or_else(|| "scan job failed".to_string()),
            );
        }

        let job_verdict = effective_job_verdict(&job);
        let job_allows = !job_failed && job.status == "completed" && job.allow_installation;

        match self.aggregated.as_mut() {
            None => {
                let mut acc = job;
                acc.overall_verdict = job_verdict;
                acc.allow_installation = job_allows;
                if job_failed {
                    acc.status = "failed".to_string();
                }
                self.aggregated = Some(acc);
            }
            Some(acc) => {
                acc.targets.extend(job.targets);
                acc.reports.extend(job.reports);
                acc.max_risk_score = acc.max_risk_score.max(job.max_risk_score);
                acc.options.block_on_suspicious |= job.options.block_on_suspicious;
                acc.overall_verdict =
                    pick_worst_verdict(acc.overall_verdict.as_deref(), job_verdict.as_deref());
                acc.allow_installation &= job_allows;
                if job_failed || acc.status == "failed" {
                    acc.status = "failed".to_string();
                    acc.allow_installation = false;
                }
                acc.completed_at = job.completed_at.or(acc.completed_at);
                acc.progress_pct = 100;
            }
        }
    }

    /// Record a transport or runner failure for a job that produced no DTO.
    pub(in crate::scan_runtime) fn record_failure(&mut self, message: String) {
        self.failures.push(message);
    }

    /// Fail-closed gate check across every job seen so far.
    pub(in crate::scan_runtime) fn allows_installation(&self) -> bool {
        if !self.failures.is_empty() {
            return false;
        }
        self.aggregated
            .as_ref()
            .is_some_and(|job| job.status == "completed" && job.allow_installation)
    }

    /// Finalize the session into one combined job response or an error when no
    /// job produced a response.
    pub(in crate::scan_runtime) fn finish(self) -> anyhow::Result<ScanJobResponseDto> {
        let Some(mut acc) = self.aggregated else {
            return Err(anyhow::anyhow!(
                self.failures
                    .last()
                    .cloned()
                    .unwrap_or_else(|| "Scan produced no result".to_string())
            ));
        };
        if !self.failures.is_empty() {
            acc.status = "failed".to_string();
            acc.allow_installation = false;
            acc.error_message = Some(format_failures(&self.failures));
        } else if acc.status != "completed" {
            acc.allow_installation = false;
        }
        Ok(acc)
    }
}

fn effective_job_verdict(job: &ScanJobResponseDto) -> Option<String> {
    let mut worst = job.overall_verdict.clone();
    for report in &job.reports {
        worst = pick_worst_verdict(worst.as_deref(), Some(report.verdict.as_str()));
    }
    worst
}

fn pick_worst_verdict(a: Option<&str>, b: Option<&str>) -> Option<String> {
    match (a, b) {
        (None, None) => None,
        (Some(v), None) | (None, Some(v)) => Some(v.to_string()),
        (Some(left), Some(right)) => {
            let left_rank = verdict_rank(left);
            let right_rank = verdict_rank(right);
            if right_rank > left_rank {
                Some(right.to_string())
            } else if left_rank > right_rank {
                Some(left.to_string())
            } else if left_rank == 0 && (left == "MARKED_SAFE" || right == "MARKED_SAFE") {
                Some("MARKED_SAFE".to_string())
            } else {
                Some(left.to_string())
            }
        }
    }
}

fn format_failures(failures: &[String]) -> String {
    match failures {
        [] => "Scan failed".to_string(),
        [only] => only.clone(),
        [first, rest @ ..] => format!("{first} (+{} more failure(s))", rest.len()),
    }
}
