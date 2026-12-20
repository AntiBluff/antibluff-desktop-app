//! Scratch directories and fixture writers shared by the discovery tests.

use std::fs;
use std::path::{Path, PathBuf};

use antibluff_ipc::APP_NAME_SLUG;

/// Unique scratch directory under the system temp dir, labeled per test.
pub(super) fn scratch_dir(label: &str) -> PathBuf {
    let unique = format!(
        "{APP_NAME_SLUG}-discovery-{}-{}-{}",
        label,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let path = std::env::temp_dir().join(unique);
    fs::create_dir_all(&path).unwrap();
    path
}

/// Writes `<dir>/package.json` declaring `name` and `version`.
pub(super) fn write_pkg(dir: &Path, name: &str, version: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(
        dir.join("package.json"),
        format!(r#"{{"name":"{name}","version":"{version}"}}"#),
    )
    .unwrap();
}
