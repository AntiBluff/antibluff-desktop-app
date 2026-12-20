//! Verdict and severity metadata: colours, labels, and categories.

use crate::views::colors::live;

/// Maps a service verdict / status string to a (colour, short human label).
/// The verdict colours are semantic, straight from the website's style guide:
/// green is passed, red is suspicious, hazard yellow is blocked. Neutral
/// white marks the low tier, and green doubles as the live state.
pub fn verdict_meta(verdict: &str) -> (u32, &'static str) {
    match verdict {
        "CLEAN" => (live().green, "Clean"),
        "MARKED_SAFE" => (live().green, "Marked safe"),
        "MALICIOUS_OR_CRITICAL" => (live().signal, "Blocked"),
        "SUSPICIOUS" | "WARN" | "WARNING" => (live().red, "Suspicious"),
        "LOW_RISK" => (live().ink_soft, "Low risk"),
        "running" | "queued" | "pending" => (live().green, "Running"),
        "failed" | "error" => (live().red, "Failed"),
        antibluff_ipc::SCAN_FAILED_VERDICT => (live().faint, "Scan failed"),
        _ => (live().faint, "Unknown"),
    }
}

/// Colour for a finding severity: caution red for anything a person must
/// review — critical, high, or medium — neutral white for low, muted for
/// anything else.
pub fn severity_color(severity: &str) -> u32 {
    match severity.to_ascii_uppercase().as_str() {
        "CRITICAL" | "HIGH" | "MEDIUM" | "MODERATE" => live().red,
        "LOW" => live().ink_soft,
        _ => live().muted,
    }
}

/// Package-level category derived from the service verdict. The UI only ever
/// distinguishes these four states; individual findings never promote a
/// package past what the scoring engine decided. The labels match
/// [`verdict_meta`] one for one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VerdictCategory {
    Clean,
    LowRisk,
    Suspicious,
    Blocked,
}

impl VerdictCategory {
    /// Category for a service verdict string; `None` for verdicts no category
    /// rests on (unscanned, scan-failed, unknown).
    pub fn from_verdict(verdict: &str) -> Option<Self> {
        match verdict {
            "CLEAN" | "MARKED_SAFE" => Some(Self::Clean),
            "LOW_RISK" => Some(Self::LowRisk),
            "SUSPICIOUS" | "WARN" | "WARNING" => Some(Self::Suspicious),
            "MALICIOUS_OR_CRITICAL" => Some(Self::Blocked),
            _ => None,
        }
    }

    /// Blocked and Suspicious items are the ones a person should look at.
    pub fn needs_attention(self) -> bool {
        matches!(self, Self::Blocked | Self::Suspicious)
    }

    /// Worst first: Blocked, Suspicious, Low risk, Clean.
    pub fn severity_rank(self) -> u8 {
        match self {
            Self::Blocked => 0,
            Self::Suspicious => 1,
            Self::LowRisk => 2,
            Self::Clean => 3,
        }
    }
}
