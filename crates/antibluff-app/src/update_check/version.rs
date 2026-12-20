//! Release-tag parsing and comparison against the running version.
//!
//! A tag that does not parse as `v?MAJOR.MINOR.PATCH` is never newer, so a
//! malformed or renamed release cannot flip the app into an update loop.

/// The version this build was compiled as (`CARGO_PKG_VERSION`), the value the
/// update check compares releases against.
pub fn running_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Short display version for subtle UI labels (`"0.1.0"` -> `"v0.1"`,
/// `"0.1.2"` -> `"v0.1.2"`).
pub fn display_version() -> String {
    let raw = running_version().trim();
    let short = raw.strip_suffix(".0").unwrap_or(raw);
    format!("v{short}")
}

/// True when `tag` names a release numerically newer than `running`.
///
/// Both sides tolerate a leading `v`/`V` and anything after the numeric core
/// (`0.2.0-beta` counts as 0.2.0), and compare their dotted numbers left to
/// right with missing parts read as zero. Anything unparsable is `false`.
pub fn is_newer_version(tag: &str, running: &str) -> bool {
    let (Some(mut tag), Some(mut running)) = (numeric_core(tag), numeric_core(running)) else {
        return false;
    };
    // Missing parts read as zero, so `0.1` and `0.1.0` compare equal.
    let len = tag.len().max(running.len());
    tag.resize(len, 0);
    running.resize(len, 0);
    tag > running
}

/// The `MAJOR.MINOR.PATCH` numbers inside a version string, or `None` when it
/// does not start with a parsable dotted number.
fn numeric_core(version: &str) -> Option<Vec<u64>> {
    let trimmed = version.trim().trim_start_matches(['v', 'V']);
    // A pre-release or build suffix ("0.2.0-beta+1") does not change the core.
    let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
    if core.is_empty() {
        return None;
    }
    let parts: Option<Vec<u64>> = core.split('.').map(|part| part.parse().ok()).collect();
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_higher_tag_is_newer_and_a_lower_tag_is_not() {
        assert!(is_newer_version("0.2.0", "0.1.0"));
        assert!(is_newer_version("v1.0.0", "0.9.9"));
        assert!(is_newer_version("1.10.0", "1.9.0"));
        assert!(is_newer_version("0.1.1", "0.1"));
        assert!(is_newer_version("0.1.0.1", "0.1.0"));
        assert!(!is_newer_version("0.1.0", "0.1.0"));
        assert!(!is_newer_version("0.1.0", "0.1.1"));
        assert!(!is_newer_version("1.0", "1.0.0"));
    }

    #[test]
    fn prefixes_and_suffixes_do_not_change_the_core() {
        assert!(is_newer_version("V0.2.0", "0.1.0"));
        assert!(is_newer_version("0.2.0-beta", "0.1.0"));
        assert!(!is_newer_version("0.2.0-beta", "0.2.0"));
        assert!(!is_newer_version(" 0.1.0 ", "0.1.0"));
    }

    #[test]
    fn a_malformed_tag_is_never_newer() {
        assert!(!is_newer_version("", "0.1.0"));
        assert!(!is_newer_version("latest", "0.1.0"));
        assert!(!is_newer_version("v", "0.1.0"));
        assert!(!is_newer_version("0.x.2", "0.1.0"));
        // A malformed running version makes nothing newer either: the check
        // declines to act rather than guessing.
        assert!(!is_newer_version("0.2.0", "dev"));
    }

    #[test]
    fn display_version_formats_current_package_tag() {
        assert_eq!(display_version(), "v0.1");
    }
}
