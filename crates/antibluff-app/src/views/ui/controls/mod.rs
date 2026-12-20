//! Interactive controls: links, pagers, rows, empty states, and the confirm dialog.

mod confirm;
mod switch;

pub use confirm::{Confirm, confirm};
pub use switch::Switch;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    Div, InteractiveElement as _, ParentElement as _, SharedString, Stateful, Styled as _, div,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::views::button::BTN_H;
use crate::views::colors::live;

use super::text::caps;
use super::tokens::{CARD_PAD, CHIP_RADIUS, FONT_MONO, fs_sm, fs_xs};

/// Inline text link with a trailing arrow. Caller attaches `on_click`.
pub fn link_arrow(
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.0))
        .flex_shrink_0()
        .cursor_pointer()
        .font_family(FONT_MONO)
        .text_size(px(fs_xs()))
        .text_color(rgb(live().muted))
        .hover(|s| s.text_color(rgb(live().signal)))
        .child(caps(label))
        .child(Icon::new(IconName::ArrowUpRight).xsmall())
}

/// Previous / Next arrow. Caller attaches `on_click` when `enabled`. The
/// square draws at the one control height, so a pager beside buttons and
/// inputs stays on the same grid.
pub fn page_nav(
    id: impl Into<gpui_kit::ElementId>,
    icon: IconName,
    enabled: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(BTN_H))
        .rounded(px(CHIP_RADIUS))
        .border_1()
        .border_color(rgb(if enabled {
            live().outline
        } else {
            live().hairline
        }))
        .text_color(rgb(if enabled {
            live().ink_soft
        } else {
            live().faint
        }))
        .when(enabled, |el| {
            el.cursor_pointer().hover(|s| {
                s.border_color(rgb(live().signal))
                    .text_color(rgb(live().signal))
            })
        })
        .child(Icon::new(icon).xsmall())
}

/// A flat list row. Rows sit directly on the card and are separated by
/// [`super::surfaces::divider`]s rather than each carrying a border.
pub fn list_row() -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(14.0))
        .w_full()
        .px(px(CARD_PAD))
        .py(px(10.0))
}

/// Empty-state block for lists.
pub fn empty_state(icon: IconName, text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .w_full()
        .py(px(32.0))
        .text_color(rgb(live().faint))
        .child(Icon::new(icon).size(px(20.0)))
        .child(
            div()
                .text_size(px(fs_sm()))
                .text_color(rgb(live().muted))
                .child(text.into()),
        )
}
