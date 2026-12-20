//! Resizable panes: the sidebar and the rails beside a page's content, each
//! with a draggable trailing edge.

use std::rc::Rc;

use gpui_kit::base::{HandleEdge, ResizeHandle, ResizeHandleRenderer, ResizeHandleState};
use gpui_kit::{
    AppContext as _, Axis, Context, ElementId, Empty, IntoElement, Render, Styled as _, Window,
    div, px, rgb,
};

use crate::views::colors::live;

use super::tokens::SIDEBAR_W;

/// The most of the room beside it a pane may take, so dragging one wide never
/// squeezes the content next to it shut.
const ROOM_SHARE: f32 = 0.3;

/// A pane whose width the user can drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    /// The app's navigation sidebar.
    Sidebar,
    /// The source list beside the inventory table.
    InventoryRail,
    /// The section list beside the settings pane.
    SettingsRail,
}

impl Pane {
    /// Width the pane opens at.
    pub const fn default_width(self) -> f32 {
        match self {
            Self::Sidebar => SIDEBAR_W,
            Self::InventoryRail | Self::SettingsRail => 188.0,
        }
    }

    /// Narrowest the pane may be dragged to.
    const fn min_width(self) -> f32 {
        match self {
            Self::Sidebar => 180.0,
            Self::InventoryRail | Self::SettingsRail => 150.0,
        }
    }

    /// Widest the pane may reach before its share of the room is applied.
    const fn max_width(self) -> f32 {
        match self {
            Self::Sidebar => 320.0,
            Self::InventoryRail | Self::SettingsRail => 300.0,
        }
    }

    /// `width` held to this pane's limits and to its share of `room`, the
    /// width of the area the pane and its content split between them.
    pub fn fit(self, width: f32, room: f32) -> f32 {
        let max = self
            .max_width()
            .min(room * ROOM_SHARE)
            .max(self.min_width());
        width.clamp(self.min_width(), max)
    }
}

/// What a pane edge carries while it is dragged. GPUI tells drags apart by
/// payload type, so every edge shares this one and listeners match on the pane.
#[derive(Clone)]
pub struct PaneDrag(pub Pane);

impl Render for PaneDrag {
    /// A drag payload paints nothing; the edge's own renderer draws the line.
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// The draggable trailing edge of a pane. The pane must be `relative`, and
/// follows the drag with `on_drag_move::<PaneDrag>`. The edge draws the pane's
/// 1px border itself, so the pane sets none on that side.
pub fn pane_edge(id: impl Into<ElementId>, pane: Pane) -> ResizeHandle<PaneDrag, PaneDrag> {
    gpui_kit::base::resize_handle(id, Axis::Horizontal)
        .inside(HandleEdge::Trailing)
        .with_appearance(edge_line())
        .on_drag(PaneDrag(pane), |drag, _, _, cx| cx.new(|_| drag.clone()))
}

/// A hairline at rest, brighter under the pointer, hazard yellow while held:
/// the same
/// answer an outline button gives.
fn edge_line() -> ResizeHandleRenderer {
    Rc::new(|handle, _, _| {
        let color = match handle.state() {
            ResizeHandleState::Idle => live().hairline,
            ResizeHandleState::Hovered => live().faint,
            ResizeHandleState::Pressed | ResizeHandleState::Dragging => live().signal,
        };
        Some(
            div()
                .flex_none()
                .w(px(1.0))
                .h_full()
                .bg(rgb(color))
                .into_any_element(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::Pane;

    #[test]
    fn a_pane_stays_inside_its_limits() {
        assert_eq!(Pane::Sidebar.fit(40.0, 1600.0), 180.0);
        assert_eq!(Pane::Sidebar.fit(900.0, 1600.0), 320.0);
        assert_eq!(Pane::Sidebar.fit(240.0, 1600.0), 240.0);
        assert_eq!(Pane::InventoryRail.fit(10.0, 1200.0), 150.0);
        assert_eq!(Pane::SettingsRail.fit(900.0, 1200.0), 300.0);
    }

    #[test]
    fn a_pane_never_takes_more_than_its_share_of_a_small_window() {
        // 30% of a 960px window, not the 320px the sidebar may reach in a wide one.
        assert_eq!(Pane::Sidebar.fit(320.0, 960.0), 288.0);
        // The minimum still wins when the room is tiny.
        assert_eq!(Pane::InventoryRail.fit(300.0, 200.0), 150.0);
    }

    #[test]
    fn defaults_are_within_limits() {
        for pane in [Pane::Sidebar, Pane::InventoryRail, Pane::SettingsRail] {
            assert_eq!(pane.fit(pane.default_width(), 2000.0), pane.default_width());
        }
    }
}
