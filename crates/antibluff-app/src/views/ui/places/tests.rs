use super::{
    install_location, install_place, installs_summary, location_buckets, location_parent_hint,
    place_name,
};

#[test]
fn project_installs_keep_the_project_name() {
    assert_eq!(
        place_name("/Users/me/Desktop Old/news_lp/node_modules/lodash"),
        Some("news_lp".to_string())
    );
    assert_eq!(
        place_name("/Users/me/avatarai.web/frontend/node_modules/lodash"),
        Some("avatarai.web/frontend".to_string())
    );
}

#[test]
fn global_and_python_installs_have_no_project() {
    assert_eq!(
        place_name("/Users/me/.yarn/global/node_modules/lodash"),
        None
    );
    assert_eq!(
        place_name("/Users/me/.nvm/versions/node/v18.20.0/lib/node_modules/lodash"),
        None
    );
    assert_eq!(
        place_name("/Users/me/Library/Python/3.11/lib/python/site-packages/requests"),
        None
    );
}

#[test]
fn several_copies_collapse_to_one_install_count() {
    let locations = [
        (
            "Global npm",
            "/Users/me/.yarn/global/node_modules/callsites",
        ),
        (
            "Project node_modules",
            "/Users/me/news_lp/node_modules/callsites",
        ),
        (
            "Project node_modules",
            "/Users/me/news_lp/node_modules/callsites",
        ),
        (
            "Project node_modules",
            "/Users/me/avatarai.web/frontend/node_modules/callsites",
        ),
    ];
    let (label, tip) = installs_summary("Global npm", locations[0].1, &locations);
    assert_eq!(label, "3 installs");
    assert_eq!(tip, "Global npm, news_lp, avatarai.web/frontend");
}

#[test]
fn one_copy_names_the_place_and_keeps_the_path_for_hover() {
    let path = "/Users/me/news_lp/node_modules/callsites";
    assert_eq!(install_place("Project node_modules", path), "news_lp");
    let (label, tip) = installs_summary("Project node_modules", path, &[]);
    assert_eq!(label, "news_lp");
    assert_eq!(tip, path);
}

#[test]
fn location_parent_hint_drops_the_leaf_and_shortens() {
    assert_eq!(
        location_parent_hint("/Users/me/Desktop/erc-4973"),
        "…/me/Desktop"
    );
    assert_eq!(location_parent_hint("/tmp"), "");
    assert_eq!(location_parent_hint(""), "");
    assert_eq!(location_parent_hint("src:Global npm"), "");
}

#[test]
fn a_project_install_keys_on_that_projects_folder() {
    let loc = install_location(
        "Project node_modules",
        "/Users/me/Desktop/news_lp/node_modules/lodash",
    )
    .unwrap();
    assert_eq!(loc.key, "/Users/me/Desktop/news_lp");
    assert_eq!(loc.label, "news_lp");
    assert_eq!(loc.path, loc.key);
}

#[test]
fn a_generic_folder_keeps_its_parent_in_the_name() {
    let loc = install_location(
        "Project node_modules",
        "/Users/me/avatarai.web/frontend/node_modules/lodash",
    )
    .unwrap();
    assert_eq!(loc.key, "/Users/me/avatarai.web/frontend");
    assert_eq!(loc.label, "avatarai.web/frontend");
}

#[test]
fn nested_copies_stay_with_the_outer_project() {
    let loc = install_location(
        "Project node_modules",
        "/Users/me/news_lp/node_modules/foo/node_modules/bar",
    )
    .unwrap();
    assert_eq!(loc.key, "/Users/me/news_lp");
    assert_eq!(loc.label, "news_lp");
}

#[test]
fn a_virtualenv_belongs_to_the_project_that_contains_it() {
    let loc = install_location(
        "Virtualenv PyPI",
        "/Users/me/antibluff/service/.venv/lib/python3.11/site-packages/foo-1.0.dist-info",
    )
    .unwrap();
    assert_eq!(loc.key, "/Users/me/antibluff/service");
    assert_eq!(loc.label, "service");
}

#[test]
fn global_installs_share_their_source_label() {
    let npm = install_location(
        "Global npm",
        "/Users/me/.nvm/versions/node/v18.20.0/lib/node_modules/lodash",
    )
    .unwrap();
    assert_eq!(npm.key, "src:Global npm");
    assert_eq!(npm.label, "Global npm");
    assert!(npm.path.is_empty());

    let python = install_location(
        "System/User PyPI",
        "/Users/me/Library/Python/3.11/lib/python/site-packages/requests",
    )
    .unwrap();
    assert_eq!(python.key, "src:System/User PyPI");
}

#[test]
fn a_manifest_declaration_uses_the_project_directory() {
    let loc = install_location("package.json", "/Users/me/news_lp/package.json").unwrap();
    assert_eq!(loc.key, "/Users/me/news_lp");
    assert_eq!(loc.label, "news_lp");
}

#[test]
fn formulae_in_one_cellar_share_that_cellar() {
    let wget = install_location("Homebrew Cellar", "/opt/homebrew/Cellar/wget/1.21").unwrap();
    let curl = install_location("Homebrew Cellar", "/opt/homebrew/Cellar/curl/8.0").unwrap();
    assert_eq!(wget.key, "/opt/homebrew/Cellar");
    assert_eq!(wget.key, curl.key);
    let intel = install_location("Homebrew Cellar", "/usr/local/Cellar/wget").unwrap();
    assert_eq!(intel.key, "/usr/local/Cellar");
    let buckets = location_buckets([wget, intel]);
    assert_eq!(buckets.len(), 2);
    assert_ne!(buckets[0].label, buckets[1].label);
}

#[test]
fn folders_with_the_same_name_keep_a_parent() {
    let buckets = location_buckets([
        install_location("Project node_modules", "/Users/a/blog/node_modules/lodash").unwrap(),
        install_location("Project node_modules", "/Users/b/blog/node_modules/lodash").unwrap(),
    ]);
    assert_eq!(buckets.len(), 2);
    let labels: Vec<_> = buckets.iter().map(|bucket| bucket.label.as_str()).collect();
    assert!(labels.contains(&"…/a/blog"), "{labels:?}");
    assert!(labels.contains(&"…/b/blog"), "{labels:?}");
}

#[test]
fn busier_folders_come_first() {
    let news =
        install_location("Project node_modules", "/Users/me/news_lp/node_modules/a").unwrap();
    let other = install_location("Project node_modules", "/Users/me/other/node_modules/a").unwrap();
    let buckets = location_buckets([news.clone(), other, news]);
    assert_eq!(buckets[0].key, "/Users/me/news_lp");
    assert_eq!(buckets[0].count, 2);
    assert_eq!(buckets[1].count, 1);
}

#[test]
fn a_windows_project_keeps_its_drive() {
    let loc = install_location(
        "Project node_modules",
        r"C:\Users\me\news_lp\node_modules\lodash",
    )
    .unwrap();
    assert_eq!(loc.key, r"C:\Users\me\news_lp");
    assert_eq!(loc.label, "news_lp");
}
