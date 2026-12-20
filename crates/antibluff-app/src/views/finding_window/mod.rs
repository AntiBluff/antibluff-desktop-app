//! Smaller window for one package with findings: the full issue, the code, and
//! the actions that used to be squeezed into the inventory row.
//!
//! * [`window`] — the window root, excerpt loader, and keyboard handling.
//! * [`header`] — the top bar with package title, verdict chip, and actions.
//! * [`detail`] — the split body with issue sidebar and finding detail pane.
//! * [`vm`] — the finding view-models and excerpt request loader.
//! * [`helpers`] — pure text, classification, and selection helpers.
//! * [`list`] — the issue column and the notice banner.
//! * [`places`] — the "Installed at" line and its popover.
//! * [`code`] — the source-excerpt block.

mod code;
mod detail;
mod header;
mod helpers;
mod list;
mod places;
#[cfg(test)]
mod tests;
mod vm;
mod window;

pub use window::open_block_window;
