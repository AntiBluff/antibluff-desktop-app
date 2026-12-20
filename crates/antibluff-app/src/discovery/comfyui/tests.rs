use super::paths::read_desktop_base_path;
use super::*;
use crate::discovery::test_util::scratch_dir;

#[test]
fn discovers_custom_node_pack_with_pyproject_and_git_remote() {
    let root = scratch_dir("comfyui-nodes");
    let custom_nodes = root.join("custom_nodes");
    let impact = custom_nodes.join("ComfyUI-Impact-Pack");
    fs::create_dir_all(impact.join(".git/refs/heads")).unwrap();
    fs::write(
        impact.join("__init__.py"),
        "NODE_CLASS_MAPPINGS = {}\n",
    )
    .unwrap();
    fs::write(
        impact.join("pyproject.toml"),
        "[project]\nname = \"comfyui-impact-pack\"\nversion = \"8.1.2\"\n[tool.comfy]\nDisplayName = \"ComfyUI-Impact-Pack\"\n",
    )
    .unwrap();
    fs::write(
        impact.join(".git/config"),
        "[remote \"origin\"]\n\turl = https://github.com/ltdrdata/ComfyUI-Impact-Pack.git\n",
    )
    .unwrap();
    fs::write(impact.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(
        impact.join(".git/refs/heads/main"),
        "abcdef0123456789abcdef0123456789abcdef01\n",
    )
    .unwrap();
    // Ignored entries: __pycache__, dotfiles, and non-python example files.
    fs::create_dir_all(custom_nodes.join("__pycache__")).unwrap();
    fs::write(custom_nodes.join("example_node.py.example"), "# example").unwrap();
    // Single-file custom node.
    fs::write(custom_nodes.join("quick_node.py"), "NODE_CLASS_MAPPINGS = {}").unwrap();

    let mut items = Vec::new();
    let mut seen = SeenSpecs::new();
    discover_comfyui_custom_nodes(&custom_nodes, &mut items, &mut seen, &mut |_, _| {});

    assert_eq!(items.len(), 2, "{items:?}");
    let pack = items
        .iter()
        .find(|i| i.scan_spec == "comfyui:ltdrdata/ComfyUI-Impact-Pack")
        .expect("git-backed pack discovered");
    assert_eq!(pack.kind, DiscoveredKind::ComfyUiPlugin);
    assert_eq!(pack.name, "ComfyUI-Impact-Pack");
    assert_eq!(pack.version, "8.1.2");
    assert_eq!(pack.location_path, impact.to_string_lossy());

    let single = items
        .iter()
        .find(|i| i.name == "quick_node.py")
        .expect("single-file custom node discovered");
    assert_eq!(single.kind, DiscoveredKind::ComfyUiPlugin);
    assert_eq!(single.version, "installed");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn discovers_watched_folder_comfyui_and_reads_desktop_base_path() {
    let root = scratch_dir("comfyui-watched");
    let app_dir = root.join("ComfyUI");
    let custom_nodes = app_dir.join("custom_nodes");
    fs::create_dir_all(custom_nodes.join("my-local-node")).unwrap();
    fs::write(app_dir.join("main.py"), "# entry").unwrap();
    fs::write(
        custom_nodes.join("my-local-node/__init__.py"),
        "NODE_CLASS_MAPPINGS = {}\n",
    )
    .unwrap();

    let cfg = root.join("config.json");
    fs::write(&cfg, format!(r#"{{"basePath": "{}"}}"#, app_dir.display())).unwrap();
    assert_eq!(read_desktop_base_path(&cfg), Some(app_dir.clone()));

    let roots = candidate_comfyui_custom_node_roots(&[root.to_string_lossy().into_owned()]);
    let canonical = fs::canonicalize(&custom_nodes).unwrap();
    assert!(
        roots
            .iter()
            .any(|p| fs::canonicalize(p).unwrap_or_else(|_| p.clone()) == canonical),
        "{roots:?}"
    );
    let _ = fs::remove_dir_all(&root);
}
