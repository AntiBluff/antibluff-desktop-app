//! npm discovery: global installs, version-manager layouts, and watched-folder walks.

mod global;
mod manifest;
mod walk;

#[cfg(test)]
mod tests;

pub(super) use global::candidate_global_npm_dirs;
pub(super) use walk::{NPM_DIR_CAP, discover_npm_node_modules, discover_npm_under};
