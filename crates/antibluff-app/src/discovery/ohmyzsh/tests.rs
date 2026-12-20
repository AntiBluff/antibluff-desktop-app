use std::fs;

use antibluff_ipc::DiscoveredKind;

use super::discover_ohmyzsh;
use super::zshrc::{ohmyzsh_root, zshrc_enabled_plugins, zshrc_theme};
use crate::discovery::registry::SeenSpecs;
use crate::discovery::test_util::scratch_dir;

#[test]
fn zshrc_parsing_handles_plugin_lists_and_theme() {
    let rc = r#"
export ZSH="$HOME/.oh-my-zsh"
ZSH_THEME="fletcherm"  # prompt
plugins=(
  git
  zsh-autosuggestions   # completions
  history
)
plugins+=(docker)
"#;
    assert_eq!(
        zshrc_enabled_plugins(rc),
        vec!["git", "zsh-autosuggestions", "history", "docker"]
    );
    assert_eq!(zshrc_theme(rc).as_deref(), Some("fletcherm"));
    assert_eq!(zshrc_enabled_plugins("plugins=(git z)"), vec!["git", "z"]);
    assert_eq!(zshrc_theme("ZSH_THEME=\"random\""), None);

    let home = scratch_dir("zshroot");
    let zshrc = home.join(".zshrc");
    fs::write(&zshrc, "export ZSH=\"$HOME/.oh-my-zsh\"\n").unwrap();
    assert_eq!(ohmyzsh_root(&home, &zshrc), home.join(".oh-my-zsh"));
    fs::write(&zshrc, "ZSH=~/omz\n").unwrap();
    assert_eq!(ohmyzsh_root(&home, &zshrc), home.join("omz"));
    fs::write(&zshrc, "# nothing\n").unwrap();
    assert_eq!(ohmyzsh_root(&home, &zshrc), home.join(".oh-my-zsh"));
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn ohmyzsh_discovery_covers_builtins_theme_and_custom() {
    let home = scratch_dir("omz");
    let zsh = home.join(".oh-my-zsh");
    fs::create_dir_all(zsh.join("plugins/git")).unwrap();
    fs::write(
        zsh.join("plugins/git/git.plugin.zsh"),
        "alias gs='git status'\n",
    )
    .unwrap();
    fs::create_dir_all(zsh.join("plugins/history")).unwrap();
    fs::create_dir_all(zsh.join("themes")).unwrap();
    fs::write(zsh.join("themes/fletcherm.zsh-theme"), "PROMPT='%~ '\n").unwrap();
    fs::create_dir_all(zsh.join(".git")).unwrap();
    fs::write(zsh.join(".git/HEAD"), "ref: refs/heads/master\n").unwrap();
    fs::create_dir_all(zsh.join(".git/refs/heads")).unwrap();
    fs::write(
        zsh.join(".git/refs/heads/master"),
        "0123456789abcdef0123456789abcdef01234567\n",
    )
    .unwrap();
    // Custom plugin with a URL file (Oh My Zsh's convention), one with a git remote,
    // one with neither, plus the shipped `example` placeholder.
    let auto = zsh.join("custom/plugins/zsh-autosuggestions");
    fs::create_dir_all(&auto).unwrap();
    fs::write(
        auto.join("URL"),
        "https://github.com/zsh-users/zsh-autosuggestions\n",
    )
    .unwrap();
    let syntax = zsh.join("custom/plugins/fast-syntax-highlighting");
    fs::create_dir_all(syntax.join(".git")).unwrap();
    fs::write(
        syntax.join(".git/config"),
        "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = git@github.com:zdharma-continuum/fast-syntax-highlighting.git\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n",
    )
    .unwrap();
    let local_only = zsh.join("custom/plugins/my-aliases");
    fs::create_dir_all(&local_only).unwrap();
    fs::write(
        local_only.join("my-aliases.plugin.zsh"),
        "alias ll='ls -la'\n",
    )
    .unwrap();
    fs::create_dir_all(zsh.join("custom/plugins/example")).unwrap();
    fs::create_dir_all(zsh.join("custom/themes")).unwrap();
    fs::write(zsh.join("custom/themes/example.zsh-theme"), "").unwrap();
    fs::write(zsh.join("custom/themes/mine.zsh-theme"), "PROMPT='> '\n").unwrap();

    let zshrc = home.join(".zshrc");
    fs::write(
        &zshrc,
        "export ZSH=\"$HOME/.oh-my-zsh\"\nZSH_THEME=\"fletcherm\"\nplugins=( git zsh-autosuggestions history )\n",
    )
    .unwrap();

    let mut items = Vec::new();
    let mut seen = SeenSpecs::new();
    discover_ohmyzsh(&zsh, &zshrc, &mut items, &mut seen, &mut |_, _| {});

    let specs: Vec<_> = items.iter().map(|i| i.scan_spec.as_str()).collect();
    assert!(specs.contains(&"omz:git"), "{specs:?}");
    assert!(specs.contains(&"omz:history"), "{specs:?}");
    assert!(specs.contains(&"omz:theme/fletcherm"), "{specs:?}");
    assert!(
        specs.contains(&"omz:zsh-users/zsh-autosuggestions"),
        "{specs:?}"
    );
    assert!(
        specs.contains(&"omz:zdharma-continuum/fast-syntax-highlighting"),
        "{specs:?}"
    );
    assert!(
        specs.contains(&local_only.to_string_lossy().as_ref()),
        "custom plugin without a remote is a local path spec: {specs:?}"
    );
    assert!(
        specs.contains(
            &zsh.join("custom/themes/mine.zsh-theme")
                .to_string_lossy()
                .as_ref()
        ),
        "{specs:?}"
    );
    assert!(
        specs.iter().all(|s| !s.contains("example")),
        "example placeholders are skipped: {specs:?}"
    );
    // zsh-autosuggestions is enabled in .zshrc but lives in custom/, so it must not also
    // appear as a built-in `omz:zsh-autosuggestions`.
    assert!(!specs.contains(&"omz:zsh-autosuggestions"), "{specs:?}");
    assert!(
        items
            .iter()
            .all(|i| i.kind == DiscoveredKind::OhMyZshPlugin)
    );
    let git = items.iter().find(|i| i.scan_spec == "omz:git").unwrap();
    assert_eq!(git.version, "0123456");

    let _ = fs::remove_dir_all(&home);
}
