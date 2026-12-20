//! Platform release-asset selection and sidecar checksum matching.

/// A release asset the updater can download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ReleaseAsset {
    /// The asset's file name, e.g. `antibluff-app-0.2.0-aarch64-apple-darwin.zip`.
    pub name: String,
    /// The direct download URL GitHub serves the asset bytes from.
    pub url: String,
    /// The asset's size in bytes, for the progress line.
    pub size: u64,
}

/// The latest release reduced to what the check records and the updater
/// downloads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FetchedRelease {
    /// The release's tag exactly as published, e.g. `v0.2.0`.
    pub tag: String,
    /// The tag with any `v` prefix stripped, e.g. `0.2.0`.
    pub version: String,
    /// The release's browser page.
    pub url: String,
    /// The release's title line.
    pub notes: String,
    /// The zip asset built for this machine.
    pub asset: ReleaseAsset,
    /// The download URL of the SHA-256 text published beside the asset, when
    /// the release carries one; absent means the zip is trusted as delivered.
    pub checksum: Option<String>,
}

/// The platform tokens a release asset's name must carry for this build: the
/// OS half of the Rust target triple and this machine's arch. An Apple
/// `universal` build matches either arch.
fn platform_tokens() -> [&'static str; 2] {
    let os = match std::env::consts::OS {
        "macos" => "apple-darwin",
        "linux" => "linux",
        "windows" => "windows",
        other => other,
    };
    [os, std::env::consts::ARCH]
}

/// The one asset this machine can install: the first `.zip` whose name carries
/// this platform's OS and arch tokens (or a macOS `universal` build), sorted by
/// name so a release with several matches stays deterministic.
pub(super) fn pick_asset(assets: &[ReleaseAsset]) -> Option<ReleaseAsset> {
    let [os, arch] = platform_tokens();
    let mut candidates: Vec<&ReleaseAsset> = assets
        .iter()
        .filter(|asset| {
            let name = asset.name.to_ascii_lowercase();
            if !name.ends_with(".zip") || !name.contains(os) {
                return false;
            }
            name.contains(arch) || (os == "apple-darwin" && name.contains("universal"))
        })
        .collect();
    candidates.sort_by(|a, b| a.name.cmp(&b.name));
    candidates.first().map(|asset| (*asset).clone())
}

/// The download URL of the SHA-256 text published beside an asset, when the
/// release carries one: `<asset>.sha256` (or `.sha256sum`), matched case-insensitively.
pub(super) fn checksum_beside(assets: &[ReleaseAsset], asset: &str) -> Option<String> {
    let lower = asset.to_ascii_lowercase();
    let sha256 = format!("{lower}.sha256");
    let sha256sum = format!("{lower}.sha256sum");
    assets
        .iter()
        .find(|candidate| {
            let name = candidate.name.to_ascii_lowercase();
            name == sha256 || name == sha256sum
        })
        .map(|candidate| candidate.url.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> ReleaseAsset {
        ReleaseAsset {
            name: name.to_string(),
            url: format!("https://github.com/x/releases/download/{name}"),
            size: 1,
        }
    }

    #[test]
    fn the_asset_pick_follows_this_machine() {
        let [os, arch] = platform_tokens();
        // A name built from the running platform's own tokens always matches.
        let matching = asset(&format!("antibluff-app-0.2.0-{arch}-{os}.zip"));
        let assets = vec![asset("antibluff-app-0.2.0-foreign.zip"), matching.clone()];
        assert_eq!(pick_asset(&assets), Some(matching));
        // Checksum files and non-zips never match, even with the right tokens.
        let wrong_kind = vec![
            asset(&format!("antibluff-app-0.2.0-{arch}-{os}.sha256")),
            asset(&format!("antibluff-app-0.2.0-{arch}-{os}.tar.gz")),
        ];
        assert!(pick_asset(&wrong_kind).is_none());
        // A macOS universal build matches whatever arch is running.
        if os == "apple-darwin" {
            let universal = asset("antibluff-app-0.2.0-universal-apple-darwin.zip");
            assert_eq!(
                pick_asset(&[asset("antibluff-app-0.2.0-foreign.zip"), universal.clone()]),
                Some(universal)
            );
        }
    }

    #[test]
    fn checksums_are_matched_by_name_case_insensitively() {
        let assets = vec![
            asset("antibluff-app-0.2.0-aarch64-apple-darwin.zip"),
            asset("ANTIBLUFF-APP-0.2.0-AARCH64-APPLE-DARWIN.ZIP.SHA256SUM"),
        ];
        let url = checksum_beside(&assets, "antibluff-app-0.2.0-aarch64-apple-darwin.zip");
        assert_eq!(
            url.as_deref(),
            Some(
                "https://github.com/x/releases/download/ANTIBLUFF-APP-0.2.0-AARCH64-APPLE-DARWIN.ZIP.SHA256SUM"
            )
        );
        assert!(checksum_beside(&assets, "some-other.zip").is_none());
    }
}
