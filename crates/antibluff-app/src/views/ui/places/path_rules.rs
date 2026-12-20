//! Path classification rules and segment utilities for install locations.

/// Path segments packages are installed under; the directory above one owns
/// the install.
pub(super) const INSTALL_MARKERS: &[&str] = &["node_modules", "site-packages", "dist-packages"];

/// Directory names that hold a machine's or runtime's installs rather than
/// one project's (`lib`, `usr`, `Cellar`, `python3.11`, …).
pub(super) fn is_install_root(name: &str) -> bool {
    matches!(
        name,
        "global"
            | "lib"
            | "lib64"
            | "Library"
            | "usr"
            | "local"
            | "opt"
            | "Cellar"
            | "python"
            | "share"
            | "versions"
    ) || name.starts_with("python")
        || is_runtime_version(name)
}

/// Version-like names: an optional `v`, a leading digit, and a dot (`3.11`,
/// `v18.20.0`).
fn is_runtime_version(name: &str) -> bool {
    let rest = name.strip_prefix('v').unwrap_or(name);
    rest.chars().next().is_some_and(|ch| ch.is_ascii_digit()) && rest.contains('.')
}

/// Common workspace folders (`src`, `frontend`, `packages`, `api`) that name
/// a place only next to their parent.
pub(super) fn is_generic_dir(name: &str) -> bool {
    matches!(
        name,
        "frontend"
            | "backend"
            | "src"
            | "app"
            | "apps"
            | "packages"
            | "server"
            | "client"
            | "web"
            | "dist"
            | "build"
            | "public"
            | "api"
    )
}

/// Directory names that mark a filesystem or home volume (`Users`, `home`,
/// `Desktop`, `Volumes`) and dotfolders — never a project's name.
pub(super) fn is_volume_dir(name: &str) -> bool {
    matches!(
        name,
        "Users"
            | "home"
            | "Desktop"
            | "Documents"
            | "Downloads"
            | "Projects"
            | "developer"
            | "opt"
            | "usr"
            | "local"
            | "var"
            | "tmp"
            | "private"
            | "Volumes"
            | "Applications"
    ) || name.starts_with('.')
}

/// Virtualenv directory names; a venv belongs to the project containing it.
pub(super) fn is_env_wrapper(name: &str) -> bool {
    matches!(name, ".venv" | "venv" | "env" | "virtualenv")
}

/// Segments of global install prefixes — nvm's `versions`, `Library`,
/// `Application Support` — that never name a project.
pub(super) fn is_global_container(name: &str) -> bool {
    matches!(
        name,
        "node"
            | "versions"
            | "Python"
            | "Cellar"
            | "homebrew"
            | "npm"
            | "pnpm"
            | "yarn"
            | "Library"
            | "Application Support"
    )
}

/// Path segments with empty parts dropped, split on both separators.
pub(super) fn split_path(path: &str) -> Vec<&str> {
    path.split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .collect()
}

/// Rebuild a path from `parts[..end]`, keeping the original's separator style
/// and leading slash or UNC prefix.
pub(super) fn join_dir(original: &str, parts: &[&str], end: usize) -> String {
    let sep = if original.contains('\\') && !original.contains('/') {
        "\\"
    } else {
        "/"
    };
    let body = parts[..end].join(sep);
    if original.starts_with('/') {
        format!("/{body}")
    } else if original.starts_with("\\\\") {
        format!("\\\\{body}")
    } else {
        body
    }
}
