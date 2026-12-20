//! Unit tests for `antibluff-local`.

mod config_tests;
mod prompt_tests;
mod runner_tests;

use std::path::PathBuf;

use antibluff_ipc::{JevSettings, LlmSettings, PromptSettings, ScanOptionsDto};

use crate::{EngineSettings, LocalRunner};

/// Default scan options for every test in this module.
pub(super) fn scan_options() -> ScanOptionsDto {
    ScanOptionsDto::default()
}

/// A tiny on-disk npm package directory.
pub(super) fn package_dir() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let pkg = dir.path().join("tiny-pkg");
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(
        pkg.join("package.json"),
        r#"{"name":"tiny-pkg","version":"1.0.0","description":"test package"}"#,
    )
    .unwrap();
    std::fs::write(pkg.join("index.js"), "module.exports = 1;\n").unwrap();
    (dir, pkg)
}

/// A runner whose caches live in a throwaway temp directory.
pub(super) fn runner_with_temp() -> (LocalRunner, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let settings = EngineSettings {
        cache_dir: dir.path().to_path_buf(),
        jev: JevSettings::default(),
        llm: LlmSettings::default(),
        prompts: PromptSettings::default(),
        skills: antibluff_skills::SkillCatalog::default(),
    };
    (LocalRunner::new(settings).unwrap(), dir)
}
