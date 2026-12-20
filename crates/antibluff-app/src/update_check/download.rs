//! Downloading a release asset into the staging directory and verifying its SHA-256 digest.

use antibluff_ipc::antibluff_home_dir;
use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::github::{self, FetchedRelease, ReleaseAsset};

/// The app binary's file name — the one thing branding cannot derive, so it
/// is kept in step with the `[[bin]]` name in `Cargo.toml`, like the note in
/// `antibluff_ipc::branding` says.
pub(super) const APP_BINARY: &str = "antibluff-app";

/// Where a download and the staged binaries live: `~/.antibluff/update`.
pub(super) fn staging_dir() -> PathBuf {
    antibluff_home_dir().join("update")
}

/// Download one release asset into the staging directory, reporting progress
/// from 0 to 100 as the bytes land.
pub(super) fn download_asset(
    asset: &ReleaseAsset,
    progress: &mut dyn FnMut(u8),
) -> Result<PathBuf> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(format!(
            "{APP_BINARY}/{}",
            super::version::running_version()
        ))
        .timeout(Duration::from_secs(600))
        .build()
        .context("Failed to build the download client")?;
    let mut response = client
        .get(&asset.url)
        .send()
        .with_context(|| format!("The download of {} did not start", asset.name))?;
    if !response.status().is_success() {
        bail!(
            "GitHub refused the download of {}: {}",
            asset.name,
            response.status()
        );
    }
    let total: Option<u64> = response
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok());

    let dir = staging_dir();
    fs::create_dir_all(&dir).with_context(|| format!("Failed to create {}", dir.display()))?;
    // Asset names come from the release; keep only the file part for local use.
    let file_name = asset
        .name
        .rsplit('/')
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or("update.zip");
    let zip_path = dir.join(file_name);
    let mut file = File::create(&zip_path)
        .with_context(|| format!("Failed to create {}", zip_path.display()))?;

    let mut buffer = [0u8; 64 * 1024];
    let mut written = 0u64;
    let mut last_pct = 0u8;
    progress(0);
    loop {
        let read = response
            .read(&mut buffer)
            .context("The download stream ended early")?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])
            .with_context(|| format!("Failed to write {}", zip_path.display()))?;
        written += read as u64;
        if let Some(total) = total.filter(|total| *total > 0) {
            let pct = ((written * 100) / total).min(100) as u8;
            if pct != last_pct {
                progress(pct);
                last_pct = pct;
            }
        }
    }
    let _ = file.sync_all();
    progress(100);
    Ok(zip_path)
}

/// The file's SHA-256, compared against the digest the release published.
/// The expected text follows the `sha256sum` shape — `<digest>  <file name>`
/// — so only its first token is compared.
pub(super) fn verify_sha256(zip_path: &Path, expected: &str) -> Result<()> {
    let mut file =
        File::open(zip_path).with_context(|| format!("Failed to reopen {}", zip_path.display()))?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)
        .with_context(|| format!("Failed to read {}", zip_path.display()))?;
    let actual = hex::encode(hasher.finalize());
    let expected = expected.split_whitespace().next().unwrap_or_default();
    if !actual.eq_ignore_ascii_case(expected) {
        bail!("The downloaded zip does not match the release's checksum");
    }
    Ok(())
}

/// Fetch the release's published digest when it carried a checksum asset. A
/// missing asset is `Ok(None)`; one that cannot be fetched is an error, so a
/// release that promised a checksum never installs unverified.
pub(super) fn fetch_expected_checksum(release: &FetchedRelease) -> Result<Option<String>> {
    match release.checksum.as_deref() {
        None => Ok(None),
        Some(url) => github::fetch_checksum_text(url).map(Some),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checksum_mismatch_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("update.zip");
        fs::write(&file, b"downloaded bytes").unwrap();
        verify_sha256(&file, &"0".repeat(64)).unwrap_err();
        // The real digest of `b"downloaded bytes"` verifies, in the
        // `sha256sum` shape: the digest first, the file name after it.
        let digest = hex::encode(Sha256::digest(b"downloaded bytes"));
        verify_sha256(&file, &format!("{digest}  update.zip")).unwrap();
        // A digest that is not 64 hex characters is not a match either.
        verify_sha256(&file, "not-a-digest").unwrap_err();
    }
}
