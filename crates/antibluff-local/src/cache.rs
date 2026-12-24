//! On-disk report cache keying, epoch validation, and rescoring.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use antibluff_core::{ResultCache, ScanReport, TargetSpec};
use antibluff_ipc::ScanOptionsDto;
use serde_json::json;
use sha2::{Digest, Sha256};

/// Whether `target` is an exact, immutable registry version pin whose cached verdict can
/// be reused without re-querying the registry (e.g. `npm:lodash@4.17.21` or
/// `pypi:requests==2.32.3`). Floating ranges, tags (`latest`), and unversioned specs return
/// `false` so installs always check what the registry currently serves.
pub(crate) fn is_pinned_registry_spec(target: &str) -> bool {
    if let Some(rest) = target.strip_prefix("npm:") {
        let Some(at) = rest.rfind('@') else {
            return false;
        };
        if at == 0 {
            return false;
        }
        let name = &rest[..at];
        let ver = &rest[at + 1..];
        return !name.trim().is_empty()
            && !ver.is_empty()
            && ver.as_bytes()[0].is_ascii_digit()
            && ver.contains('.')
            && !ver.contains(['^', '~', '*', 'x', 'X', '>', '<', '=', '|', ' ', '\t']);
    }

    if let Some(rest) = target
        .strip_prefix("pypi:")
        .or_else(|| target.strip_prefix("pip:"))
    {
        let Some((name, ver)) = rest.split_once("==") else {
            return false;
        };
        return !name.trim().is_empty()
            && !ver.is_empty()
            && ver.as_bytes()[0].is_ascii_digit()
            && !ver.contains(['*', ',', ';', ' ', '\t']);
    }

    false
}

/// Extract the on-disk regular file path when `target` refers to a staged archive or file
/// (either bare `/tmp/.../pkg.tgz` or ecosystem-prefixed `npm:/tmp/.../pkg.tgz`).
/// Directories return `None` so directory targets keep path-based keying.
pub(crate) fn extract_local_file_path(target: &str) -> Option<&Path> {
    let bare = Path::new(target);
    if bare.is_file() {
        return Some(bare);
    }
    let stripped = target
        .strip_prefix("npm:")
        .or_else(|| target.strip_prefix("pypi:"))
        .or_else(|| target.strip_prefix("pip:"))
        .or_else(|| target.strip_prefix("brew:"))
        .or_else(|| target.strip_prefix("homebrew:"))?;
    let candidate = Path::new(stripped);
    candidate.is_file().then_some(candidate)
}

/// Whether `target` is eligible for fast-path warm-cache verdict reuse before or after staging:
/// either an exact pinned registry spec or an existing local archive file (keyed by content SHA-256).
pub(crate) fn is_warm_cache_eligible(target: &str) -> bool {
    is_pinned_registry_spec(target) || extract_local_file_path(target).is_some()
}

/// Stream-hash a regular file with SHA-256 using a fixed 64 KB stack buffer.
fn sha256_file_hex(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hex::encode(hasher.finalize()))
}

/// Canonical cache target identifier. Regular files (such as shim-staged tarballs or wheels
/// in ephemeral temp directories) are keyed by their content SHA-256 so repeated installs of
/// the same archive hit the warm cache regardless of temp-directory path. Registry specs and
/// directory targets keep their literal string.
pub(crate) fn canonical_cache_target(target: &str) -> String {
    if let Some(path) = extract_local_file_path(target)
        && let Some(digest) = sha256_file_hex(path)
    {
        return format!("archive-sha256:{digest}");
    }
    target.to_string()
}

/// Normalize a Python package name per PEP 503 (`-`, `_`, `.` runs collapse to `-`, lowercase).
fn normalize_pep503(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut prev_dash = false;
    for ch in name.chars() {
        if matches!(ch, '-' | '_' | '.') {
            if !prev_dash {
                out.push('-');
                prev_dash = true;
            }
        } else {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        }
    }
    out
}

/// Verify that a pinned registry `spec` matches the `resolved_name` and `resolved_version`
/// actually extracted from `report`, preventing a mismatched archive from aliasing a registry key.
pub(crate) fn pinned_spec_matches_report(spec: &str, report: &ScanReport) -> bool {
    if !is_pinned_registry_spec(spec) {
        return false;
    }
    let resolved_ver = report.resolved_version.trim().trim_start_matches('v');
    if let Some(rest) = spec.strip_prefix("npm:")
        && let Some(at) = rest.rfind('@')
    {
        let name = &rest[..at];
        let ver = rest[at + 1..].trim_start_matches('v');
        return report.resolved_name.eq_ignore_ascii_case(name) && resolved_ver == ver;
    }
    if let Some(rest) = spec
        .strip_prefix("pypi:")
        .or_else(|| spec.strip_prefix("pip:"))
        && let Some((name, ver)) = rest.split_once("==")
    {
        return normalize_pep503(&report.resolved_name) == normalize_pep503(name)
            && resolved_ver == ver;
    }
    false
}

/// Cache key: the canonical target plus the options that change what the pipeline does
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
    let effective_target = canonical_cache_target(target);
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
    let canonical = format!("report\n{effective_target}\n{fingerprint}");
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
