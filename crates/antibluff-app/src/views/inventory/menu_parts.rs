//! Shared building blocks for inventory column-header filter popovers:
//! trigger button, menu surface, option rows, counts, check marks, and pick
//! callbacks.

use gpui_kit::assets::IconName;
use gpui_kit::component::popover::PopoverState;
use gpui_kit::component::{Icon, Selectable};
use gpui_kit::{
    App, ClickEvent, Context, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Stateful, Styled as _, WeakEntity, Window, div,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::views::ui::{
    CHIP_RADIUS, FONT_MONO, fs_sm, fs_xs, ROW_RADIUS, caps, dot, fmt_count, live,
};

use super::super::AntiBluffMainWindow;

/// Column title that opens a filter menu. Red icon once the menu is open or a
/// value other than "all" is chosen.
#[derive(IntoElement)]
pub(super) struct HeaderFilter {
    label: &'static str,
    active: bool,
    open: bool,
}

impl HeaderFilter {
    /// Creates the trigger with the popover closed; the popover sets the open flag.
    pub(super) fn new(label: &'static str, active: bool) -> Self {
        Self {
            label,
            active,
            open: false,
        }
    }
}

impl Selectable for HeaderFilter {
    /// Sets the open state through the `Selectable` interface.
    fn selected(self, selected: bool) -> Self {
        self.open(selected)
    }

    /// Reads the open state through the `Selectable` interface.
    fn is_selected(&self) -> bool {
        self.open
    }

    /// Records whether the popover anchored to this trigger is open.
    fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// The recorded open state, used to tint the trigger.
    fn is_open(&self) -> bool {
        self.open
    }
}

impl RenderOnce for HeaderFilter {
    /// The label and filter icon, tinted while the popover is open or a filter is
    /// set.
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let on = self.open || self.active;
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(5.0))
            .cursor_pointer()
            .font_family(FONT_MONO)
            .text_size(px(fs_xs()))
            .whitespace_nowrap()
            .text_color(rgb(if on { live().ink } else { live().muted }))
            .hover(|row| row.text_color(rgb(live().ink)))
            .child(caps(self.label))
            .child(
                Icon::new(IconName::ListFilter)
                    .size(px(12.0))
                    .text_color(rgb(if on { live().signal } else { live().faint })),
            )
    }
}

/// The rounded panel a filter menu's options sit in.
pub(super) fn menu_surface(width: f32) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .w(px(width))
        .p(px(4.0))
        .rounded(px(ROW_RADIUS))
        .bg(rgb(live().card_inner))
        .border_1()
        .border_color(rgb(live().outline))
}

/// One status-menu row: an optional dot, the label, a count, and a check mark on
/// the selected option.
pub(super) fn menu_option(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    count: usize,
    selected: bool,
    reserve_dot: bool,
    dot_color: Option<u32>,
) -> Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .w_full()
        .h(px(32.0))
        .px(px(8.0))
        .rounded(px(CHIP_RADIUS))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .hover(|row| row.bg(rgb(live().card_hover)))
        .when(reserve_dot, |row| {
            row.child(
                div()
                    .flex_shrink_0()
                    .w(px(7.0))
                    .flex()
                    .justify_center()
                    .when_some(dot_color, |slot, color| slot.child(dot(color))),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(fs_sm()))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(if selected {
                    live().ink
                } else {
                    live().ink_soft
                }))
                .child(label.into()),
        )
        .child(menu_count(count))
        .child(menu_check(selected))
}

/// The count at the right of a menu row.
pub(super) fn menu_count(count: usize) -> gpui_kit::Div {
    div()
        .flex_shrink_0()
        .text_size(px(fs_xs()))
        .text_color(rgb(live().faint))
        .child(fmt_count(count))
}

/// The check mark on a selected menu row.
pub(super) fn menu_check(selected: bool) -> gpui_kit::Div {
    div()
        .flex_shrink_0()
        .w(px(14.0))
        .flex()
        .justify_end()
        .when(selected, |mark| {
            mark.child(
                Icon::new(IconName::Check)
                    .size(px(12.0))
                    .text_color(rgb(live().signal)),
            )
        })
}

/// Runs an apply callback on the main window, then dismisses the popover.
pub(super) fn on_menu_pick(
    view: WeakEntity<AntiBluffMainWindow>,
    popover: WeakEntity<PopoverState>,
    apply: impl Fn(&mut AntiBluffMainWindow, &mut Window, &mut Context<AntiBluffMainWindow>) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |_, window, cx| {
        if let Some(view) = view.upgrade() {
            view.update(cx, |this, cx| apply(this, window, cx));
        }
        if let Some(popover) = popover.upgrade() {
            popover.update(cx, |state, cx| state.dismiss(window, cx));
        }
    }
}
