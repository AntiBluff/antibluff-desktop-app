//! On-disk report cache keying, epoch validation, and rescoring.

use antibluff_core::{ResultCache, ScanReport, TargetSpec};
use antibluff_ipc::ScanOptionsDto;
use serde_json::json;
use sha2::{Digest, Sha256};

/// Cache key: the target plus the options that change what the pipeline does
/// (force-refresh bypasses the cache entirely), plus — when detection skills
/// are loaded — their catalog digest. Skills change the finding set (guidance
/// moves agent verdicts, payloads move the Jev stage, rules move static
/// analysis), so an automated-path cache hit must not keep serving a report
/// from another skills epoch; an empty digest keeps the key exactly as it was
/// for machines without skills. The engine build is still not part of the key;
/// instead a hit only serves while the report's recorded `engine_version`
/// matches the engine this app ships — detection logic changes findings, so a
/// report from another engine epoch is treated as a miss and re-scanned (the
/// same rule the skills epoch follows, for the same reason).
pub(crate) fn cache_key(target: &str, options: &ScanOptionsDto, skills_digest: &str) -> String {
    let mut fingerprint = json!({
        "cve": options.enable_cve,
        "static": options.enable_static,
        "binary": options.enable_binary,
        "ghidra": options.enable_ghidra,
        "llm": options.enable_llm,
        "block_on_suspicious": options.block_on_suspicious,
    });
    if !skills_digest.is_empty() {
        fingerprint["skills"] = json!(skills_digest);
    }
    let canonical = format!("report\n{target}\n{fingerprint}");
    hex::encode(Sha256::digest(canonical.as_bytes()))
}

/// Look up a cached report for `target`, filtering out reports from another engine epoch.
pub(crate) fn load_cached_report(
    cache: &ResultCache,
    target: &str,
    options: &ScanOptionsDto,
    skills_digest: &str,
) -> Option<ScanReport> {
    cache
        .get_json::<ScanReport>(&cache_key(target, options, skills_digest))
        // A hit from another engine build is a miss: detection logic changes the
        // finding set (the Nov-2026 hollow-package wave was exactly stale-era
        // reports surviving upgrades), so an automated path must not keep serving
        // what another engine epoch produced. Same-epoch hits still serve and
        // rescore below.
        .filter(|cached| cached.engine_version == antibluff_engine::ENGINE_VERSION)
}

/// Check whether `target` parses and has a same-epoch report in `cache`.
pub(crate) fn is_target_cached(
    cache: &ResultCache,
    target: &str,
    options: &ScanOptionsDto,
    skills_digest: &str,
) -> bool {
    TargetSpec::parse(target).is_ok()
        && load_cached_report(cache, target, options, skills_digest).is_some()
}

/// Rescore a cached report with the current verdict formula and clear its recorded usage.
pub(crate) fn rescore_cached_report(report: &mut ScanReport) {
    // Rescore with the current formula, exactly as a serving cache should: the
    // verdict follows the code that ships in this app, not the code that cached it.
    let (score, verdict) = ScanReport::compute_score_and_verdict(&report.findings);
    report.risk_score = score;
    report.verdict = verdict;
    report.cache_hit = true;
    // A cache hit spends nothing: drop the previous run's usage so the ledger never
    // double-counts it.
    report.usage = None;
}
