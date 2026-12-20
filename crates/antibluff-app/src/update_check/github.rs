//! The GitHub REST call: the release currently marked `latest`, the platform
//! asset inside it, and the checksum asset published beside it.
//!
//! The wire shape follows GitHub's public, unauthenticated `/releases/latest`
//! route; only the fields the updater uses are deserialized, and a repo with
//! no published release (HTTP 404) is `Ok(None)`, not an error.

use antibluff_ipc::APP_NAME_SLUG;
use anyhow::{Context, Result, bail};
use reqwest::blocking::Client;
use reqwest::header::ACCEPT;
use serde::Deserialize;
use std::time::Duration;

pub(super) use super::release_assets::{FetchedRelease, ReleaseAsset};
use super::release_assets::{checksum_beside, pick_asset};
use super::version;

/// The public REST host the update check polls.
const GITHUB_API: &str = "https://api.github.com";

/// One blocking request for the poll and the checksum download, off any UI thread.
fn github_client() -> Result<Client> {
    Client::builder()
        // GitHub refuses requests without a User-Agent.
        .user_agent(format!(
            "{APP_NAME_SLUG}-app/{}",
            version::running_version()
        ))
        .timeout(Duration::from_secs(30))
        .build()
        .context("Failed to build the GitHub client")
}

/// One asset of the REST reply.
#[derive(Debug, Deserialize)]
struct ReleaseAssetDto {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// The REST reply for `/repos/{repo}/releases/latest`, trimmed to the fields used.
#[derive(Debug, Deserialize)]
struct LatestReleaseDto {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<ReleaseAssetDto>,
}

/// The release GitHub currently marks `latest`, or `Ok(None)` when the repo
/// has no published release, its latest is a draft or a prerelease, or it
/// carries no zip this machine can install.
pub(super) fn fetch_latest_release(repo: &str) -> Result<Option<FetchedRelease>> {
    let repo = repo.trim().trim_matches('/');
    if repo.split('/').count() != 2 {
        bail!("The update repo \"{repo}\" is not an owner/name pair");
    }
    let response = github_client()?
        .get(format!("{GITHUB_API}/repos/{repo}/releases/latest"))
        .header(ACCEPT, "application/vnd.github+json")
        .send()
        .context("GitHub is unreachable")?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let response = error_for_status(response)?;
    let release: LatestReleaseDto =
        serde_json::from_str(&response.text().context("GitHub sent an unreadable reply")?)
            .context("GitHub sent an unexpected release shape")?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let assets: Vec<ReleaseAsset> = release
        .assets
        .into_iter()
        .map(|asset| ReleaseAsset {
            name: asset.name,
            url: asset.browser_download_url,
            size: asset.size,
        })
        .collect();
    let Some(asset) = pick_asset(&assets) else {
        // A release published without this machine's zip is not installable;
        // the check records nothing rather than promising an update.
        return Ok(None);
    };
    let checksum = checksum_beside(&assets, &asset.name);
    Ok(Some(FetchedRelease {
        version: release
            .tag_name
            .trim()
            .trim_start_matches(['v', 'V'])
            .to_string(),
        tag: release.tag_name,
        url: release.html_url,
        notes: release.name.unwrap_or_default(),
        asset,
        checksum,
    }))
}

/// Turn any non-2xx reply into an error that carries GitHub's own message.
fn error_for_status(response: reqwest::blocking::Response) -> Result<reqwest::blocking::Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let detail = response
        .text()
        .ok()
        .and_then(|body| {
            serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|value| {
                    value
                        .get("message")
                        .and_then(|message| message.as_str().map(str::to_string))
                })
        })
        .unwrap_or_default();
    bail!("GitHub refused the request: {status} {detail}");
}

/// Extract the first 64-hex SHA-256 token from checksum text, lowercased.
fn parse_checksum_digest(text: &str) -> Option<String> {
    let digest = text
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    (digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(digest)
}

/// Download a checksum asset and return its first 64-hex token, lowercased.
pub(super) fn fetch_checksum_text(url: &str) -> Result<String> {
    let response = github_client()?
        .get(url)
        .send()
        .context("The checksum download failed")?;
    let response = error_for_status(response)?;
    let text = response
        .text()
        .context("The checksum file was unreadable")?;
    parse_checksum_digest(&text).context("The checksum file does not hold a SHA-256 digest")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_release_reduces_to_the_fields_used() {
        let body = r#"{
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/acme/antibluff/releases/tag/v0.2.0",
            "name": "Faster scans",
            "draft": false,
            "prerelease": false,
            "assets": [
                {"name": "antibluff-app-0.2.0-x86_64-pc-windows-msvc.zip", "browser_download_url": "https://w", "size": 9},
                {"name": "antibluff-app-0.2.0-universal-apple-darwin.zip", "browser_download_url": "https://m", "size": 8},
                {"name": "antibluff-app-0.2.0-universal-apple-darwin.zip.sha256", "browser_download_url": "https://c", "size": 65}
            ]
        }"#;
        let dto: LatestReleaseDto = serde_json::from_str(body).unwrap();
        assert_eq!(dto.tag_name, "v0.2.0");
        assert_eq!(dto.name.as_deref(), Some("Faster scans"));
        assert!(!dto.draft && !dto.prerelease);
        assert_eq!(dto.assets.len(), 3);
        // An assetless body still parses: every optional field has a default.
        let bare: LatestReleaseDto =
            serde_json::from_str(r#"{"tag_name": "v0.3.0", "html_url": "u"}"#).unwrap();
        assert!(bare.name.is_none() && bare.assets.is_empty());
        assert!(!bare.draft && !bare.prerelease);
    }

    #[test]
    fn checksum_text_takes_the_first_hex_token() {
        let digest = "b1946ac92492d2347c6235b4d2611184c7b3f0e59e6c1a1d0d2f5e6a7b8c9d0e";
        assert_eq!(
            parse_checksum_digest(&format!("{digest}  antibluff.zip")),
            Some(digest.to_string())
        );
        assert_eq!(parse_checksum_digest("not-a-digest"), None);
        assert_eq!(parse_checksum_digest(""), None);
    }
}
