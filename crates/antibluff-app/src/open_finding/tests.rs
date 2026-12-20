//! Unit tests for finding locus formatting, file resolution, and code excerpts.

use super::*;
use antibluff_ipc::APP_NAME_SLUG;
use std::fs;
use std::path::PathBuf;

/// A fresh temp directory unique to this test run.
fn scratch(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "{APP_NAME_SLUG}-open-{label}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn locus_keeps_the_file_and_line() {
    assert_eq!(
        finding_locus(Some("seaborn/core.py"), Some(42), Some(48)).as_deref(),
        Some("seaborn/core.py:42-48")
    );
    assert_eq!(
        finding_locus(Some("setup.py"), Some(3), None).as_deref(),
        Some("setup.py:3")
    );
}

#[test]
fn dist_info_finding_resolves_to_the_sibling_module() {
    let root = scratch("pypi");
    let site = root.join("site-packages");
    let dist = site.join("seaborn-0.13.2.dist-info");
    fs::create_dir_all(&dist).unwrap();
    fs::write(dist.join("METADATA"), "Name: seaborn\n").unwrap();
    let module = site.join("seaborn");
    fs::create_dir_all(&module).unwrap();
    fs::write(module.join("core.py"), "x = 1\n").unwrap();

    let found = resolve_finding_file(&dist, "seaborn/core.py").unwrap();
    assert_eq!(found, module.join("core.py"));

    let nested = resolve_finding_file(&dist, "seaborn-0.13.2/seaborn/core.py").unwrap();
    assert_eq!(nested, module.join("core.py"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn excerpt_highlights_the_blocking_lines_and_keeps_context() {
    let mut source = String::new();
    for n in 1..=40 {
        source.push_str(&format!("line {n}\n"));
    }
    let excerpt = excerpt_from_source("utils.py".into(), &source, Some(20), Some(22));
    assert_eq!(excerpt.lines.first().unwrap().number, 14);
    assert_eq!(excerpt.lines.last().unwrap().number, 30);
    let highlighted: Vec<_> = excerpt
        .lines
        .iter()
        .filter(|line| line.highlighted)
        .map(|line| line.number)
        .collect();
    assert_eq!(highlighted, vec![20, 21, 22]);
    assert!(!excerpt.truncated);
}

#[test]
fn package_directory_finding_resolves_directly() {
    let root = scratch("npm");
    let pkg = root.join("node_modules/left-pad");
    fs::create_dir_all(&pkg).unwrap();
    fs::write(pkg.join("index.js"), "module.exports = {}\n").unwrap();

    let found = resolve_finding_file(&pkg, "index.js").unwrap();
    assert_eq!(found, pkg.join("index.js"));
    assert!(resolve_finding_file(&pkg, "../secrets.env").is_none());
    let _ = fs::remove_dir_all(&root);
}
