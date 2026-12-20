//! The one button used across the app.
//!
//! One size, everywhere: every button — labelled or icon-only, page header or
//! dialog footer — is 32px tall, the same height as every input and dropdown,
//! so a row of mixed controls always aligns. Labelled buttons carry 16px of
//! horizontal padding, a 64px minimum width, and 12px between siblings, with
//! 8px control corners (`CTRL_RADIUS`). Colours stay on
//! [`super::colors::Palette`], following `DESIGN.md`: primary is Safety Orange
//! (`#FF7B00`) with Carbon Ink (`#0D0C0B`) text, secondary uses `--ag-demo-raised`
//! (`card_inner`) with a 1px hairline border and Warm Phosphor text, ghost is
//! bare until hovered.

mod render;
mod style;

use gpui_kit::component::Icon;
use gpui_kit::{App, ClickEvent, ElementId, IntoElement, SharedString, Window};

/// Space between two buttons in the same row.
pub const BTN_GAP: f32 = 12.0;
/// Horizontal padding inside a labelled button, and the clearance to keep
/// beside neighbouring row content.
pub const BTN_PAD_X: f32 = 16.0;
/// Every button's height: labelled and icon-only alike. The same value the
/// kit's inputs draw at, so a button beside a field lines up exactly.
pub const BTN_H: f32 = 32.0;

/// Label size for the outline and ghost tones, in the mono face.
#[cfg(test)]
pub(super) const BTN_LABEL_FS: f32 = 12.0;
/// The committed button's label size: display face, one step up, per the
/// website's primary-button spec (Tektur 700 at 13px).
#[cfg(test)]
pub(super) const BTN_PRIMARY_FS: f32 = 13.0;
/// Gap between the icon and the label.
pub(super) const BTN_ICON_GAP: f32 = 8.0;
/// Width floor for a labelled button so a short label stays comfortably clickable.
pub(super) const MIN_WIDTH: f32 = 64.0;

/// How much surface a button carries.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tone {
    /// Safety Orange fill. The committed action in a group.
    Primary,
    /// Warm Phosphor fill with Carbon Ink text. Selected option in a segmented toggle.
    Selected,
    /// Raised well with 1px hairline border.
    Secondary,
    /// No surface until hovered. Row actions and icon buttons.
    Ghost,
}

/// A stored click listener.
pub(super) type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Shared button. Build with [`Button::new`], then [`Button::primary`] when
/// the action should stay filled. Everything else is secondary.
#[derive(IntoElement)]
pub struct Button {
    pub(super) id: ElementId,
    pub(super) tone: Tone,
    pub(super) label: Option<SharedString>,
    pub(super) icon: Option<Icon>,
    pub(super) tooltip: Option<SharedString>,
    pub(super) disabled: bool,
    /// Spinner in place of the icon. Clicks are ignored, and the fill stays
    /// the resting tone so the control still reads as in progress.
    pub(super) loading: bool,
    pub(super) on_click: Option<ClickHandler>,
}

impl Button {
    /// A secondary button; the builder methods reshape it.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            tone: Tone::Secondary,
            label: None,
            icon: None,
            tooltip: None,
            disabled: false,
            loading: false,
            on_click: None,
        }
    }

    /// Safety Orange fill. Use for the one committed action in a group.
    pub fn primary(mut self) -> Self {
        self.tone = Tone::Primary;
        self
    }

    /// Warm Phosphor fill. Use for the active choice in a segmented toggle.
    pub fn selected(mut self) -> Self {
        self.tone = Tone::Selected;
        self
    }

    /// Bare until hovered. Use inside rows, where a surface would be noise.
    pub fn ghost(mut self) -> Self {
        self.tone = Tone::Ghost;
        self
    }

    /// Sets the caps label; without one the button is icon-only.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the icon drawn before the label.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Sets the hover tooltip, which also serves as the accessible name when
    /// there is no label.
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Greys the button out and ignores clicks while true.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Show a spinning loader and ignore clicks. The button keeps its fill.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Sets what a click runs; ignored while disabled or loading.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::{BTN_GAP, BTN_H, BTN_ICON_GAP, BTN_LABEL_FS, BTN_PAD_X, BTN_PRIMARY_FS, MIN_WIDTH};

    #[test]
    fn measures_follow_the_anatomy_guide() {
        // One size everywhere: the height every button draws at, shared with
        // the inputs it sits beside.
        assert_eq!(BTN_H, 32.0);
        // The website's button rhythm: 16px of horizontal padding, 12px
        // between siblings.
        assert_eq!(BTN_PAD_X, 16.0);
        assert_eq!(BTN_GAP, 12.0);
        assert_eq!(MIN_WIDTH, 64.0);
        assert_eq!(BTN_ICON_GAP, 8.0);
        // The committed button's label is one step above the outline label.
        assert_eq!(BTN_PRIMARY_FS, BTN_LABEL_FS + 1.0);
    }
}
