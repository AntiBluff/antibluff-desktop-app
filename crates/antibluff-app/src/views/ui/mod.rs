//! Shared layout primitives for the AntiBluff desktop UI.
//!
//! Colors live in [`super::colors`]. Everything here is a small, composable
//! atom; pages assemble them and never hard-code sizes of their own.
//!
//! * [`tokens`] — type scale, layout constants, fonts, pagination window.
//! * [`text`] — pure text helpers.
//! * [`places`] — install-place naming and the location-bucket engine.
//! * [`vocab`] — stage labels, inventory counting, verdict semantics.
//! * [`surfaces`] — cards, panels, dividers, the brand lockup.
//! * [`typography`] — headers, figures, labels, body text.
//! * [`chips`] — dots, chips, monograms, ecosystem icons.
//! * [`controls`] — links, pagers, rows, empty states, the confirm dialog.
//! * [`panes`] — resizable panes and their draggable edges.
//! * [`visuals`] — level colours, progress lines, the ring gauge.
//!
//! Every atom is re-exported from the crate-root surface `views::ui::`, and
//! `Button` / the palette arrive here too, so pages import one glob.

mod chips;
mod controls;
mod panes;
mod places;
mod surfaces;
mod text;
mod tokens;
mod typography;
mod visuals;
mod vocab;

pub use super::button::{BTN_GAP, BTN_H, Button};
pub use super::colors::*;
pub use gpui_kit::assets::IconName;

pub use chips::*;
pub use controls::*;
pub use panes::*;
pub use places::*;
pub use surfaces::*;
pub use text::*;
pub use tokens::*;
pub use typography::*;
pub use visuals::*;
pub use vocab::*;
