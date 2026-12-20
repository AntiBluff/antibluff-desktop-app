//! Extracting the app and shim binaries from a downloaded release zip.

use anyhow::{Context, Result, bail};
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use super::download::{APP_BINARY, staging_dir};

/// The staged binaries one release zip yielded.
#[derive(Debug)]
pub(super) struct ExtractedUpdate {
    /// The staged `antibluff-app` binary, ready to swap in.
    pub app: PathBuf,
    /// The staged `antibluff-shim` binary, when the zip carried one.
    pub shim: Option<PathBuf>,
}

/// Unpack the release zip into the staging directory: the app binary (always)
/// and the shim binary (when the zip carries one). Metadata sidecars a macOS
/// zip adds (`__MACOSX/`, `._*`) are skipped.
pub(super) fn extract_binaries(zip_path: &Path) -> Result<ExtractedUpdate> {
    let stage = staging_dir().join("staged");
    extract_binaries_into(zip_path, &stage)
}

/// The unpacking core, staged into an explicit directory so tests can run it
/// against a throwaway folder instead of the real home.
fn extract_binaries_into(zip_path: &Path, stage: &Path) -> Result<ExtractedUpdate> {
    let file =
        File::open(zip_path).with_context(|| format!("Failed to open {}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(file)
        .with_context(|| format!("{} is not a readable zip", zip_path.display()))?;
    fs::create_dir_all(stage).with_context(|| format!("Failed to create {}", stage.display()))?;

    let shim_name = antibluff_ipc::shim_binary_name();
    let mut app: Option<PathBuf> = None;
    let mut shim: Option<PathBuf> = None;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .context("The release zip has an unreadable entry")?;
        let entry_name = entry.name().to_string();
        // Resource forks and AppleDouble sidecars are never the binaries.
        if entry.is_dir() || entry_name.contains("__MACOSX") {
            continue;
        }
        let Some(base) = entry_name.rsplit('/').next().filter(|n| !n.is_empty()) else {
            continue;
        };
        if base.starts_with("._") {
            continue;
        }
        let destination = if base == APP_BINARY {
            stage.join(APP_BINARY)
        } else if base == shim_name {
            stage.join(&shim_name)
        } else {
            continue;
        };
        let mut out = File::create(&destination)
            .with_context(|| format!("Failed to create {}", destination.display()))?;
        std::io::copy(&mut entry, &mut out)
            .with_context(|| format!("Failed to unpack {entry_name}"))?;
        let _ = out.sync_all();
        set_executable(&destination, entry.unix_mode());
        if base == APP_BINARY {
            app = Some(destination);
        } else {
            shim = Some(destination);
        }
    }
    let Some(app) = app else {
        bail!("The release zip does not contain the {APP_BINARY} binary");
    };
    Ok(ExtractedUpdate { app, shim })
}

/// Make a staged binary executable for this user. A zip entry's stored mode is
/// honored, but the executable bits are ensured either way.
#[cfg(unix)]
fn set_executable(path: &Path, stored: Option<u32>) {
    use std::os::unix::fs::PermissionsExt as _;
    let mode = stored.unwrap_or(0o755) | 0o755;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
}

/// Windows and other platforms: the swap in `apply` is Unix-only, so the mode
/// is only set where it exists.
#[cfg(not(unix))]
fn set_executable(_path: &Path, _stored: Option<u32>) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// A zip holding the given `(name, bytes)` entries, written to a temp file.
    fn zip_with(entries: &[(&str, &[u8])]) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("release.zip");
        let file = File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        for (name, bytes) in entries {
            zip.start_file(
                *name,
                zip::write::SimpleFileOptions::default().unix_permissions(0o755),
            )
            .unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
        (dir, path)
    }

    #[cfg(unix)]
    fn mode_of(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt as _;
        fs::metadata(path).unwrap().permissions().mode()
    }

    #[test]
    fn a_release_zip_round_trips_into_staged_binaries() {
        let (_dir, zip) = zip_with(&[
            ("antibluff-app", b"new-app"),
            ("nested/antibluff-shim", b"new-shim"),
            ("__MACOSX/._antibluff-app", b"sidecar"),
            ("notes.txt", b"ignored"),
        ]);
        let stage = tempfile::tempdir().unwrap();
        let extracted = extract_binaries_into(&zip, stage.path()).unwrap();
        assert_eq!(extracted.app, stage.path().join(APP_BINARY));
        assert_eq!(fs::read(&extracted.app).unwrap(), b"new-app");
        assert_eq!(
            extracted.shim.as_deref(),
            Some(stage.path().join("antibluff-shim").as_path())
        );
        assert_eq!(
            fs::read(extracted.shim.as_ref().unwrap()).unwrap(),
            b"new-shim"
        );
        assert!(!stage.path().join("notes.txt").exists());
        #[cfg(unix)]
        assert_eq!(mode_of(&extracted.app) & 0o111, 0o111);
    }

    #[test]
    fn a_zip_without_the_app_binary_is_refused() {
        let (_dir, zip) = zip_with(&[("antibluff-shim", b"shim"), ("readme.md", b"hi")]);
        let stage = tempfile::tempdir().unwrap();
        let err = extract_binaries_into(&zip, stage.path())
            .unwrap_err()
            .to_string();
        assert!(err.contains("does not contain"), "got: {err}");
    }
}
