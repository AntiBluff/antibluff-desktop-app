//! Confirmation modal dialog helper.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, ParentElement as _, SharedString, Styled as _, Window, div, px, rgb};

use crate::views::button::{BTN_GAP, Button};
use crate::views::colors::live;
use crate::views::ui::tokens::{fs_base, fs_lg, scale_px};
use crate::views::ui::typography::heading;
use crate::views::ui::visuals::icon_well;

/// Copy for a [`confirm`] dialog.
pub struct Confirm {
    /// Glyph in the well above the copy.
    pub icon: IconName,
    /// Heading of the dialog.
    pub title: SharedString,
    /// Explanation paragraph under the heading.
    pub body: SharedString,
    /// Label on the committed button.
    pub action: SharedString,
}

/// The confirmed-action callback a [`confirm`] dialog runs after it closes. Shared
/// as `Rc` because the dialog clones it into each button's handler.
type ConfirmAction = Rc<dyn Fn(&mut Window, &mut App)>;

/// Opens a small modal with Cancel and one committed action. `on_confirm`
/// runs after the dialog closes. Escape and the overlay cancel.
pub fn confirm(
    window: &mut Window,
    cx: &mut App,
    spec: Confirm,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
) {
    let on_confirm: ConfirmAction = Rc::new(on_confirm);
    let spec = Rc::new(spec);
    window.open_dialog(cx, move |dialog, _, _| {
        let spec = spec.clone();
        let on_confirm = on_confirm.clone();
        dialog
            .w(px(420.0))
            .bg(rgb(live().card))
            .border_color(rgb(live().outline))
            .overlay_closable(true)
            .keyboard(true)
            .close_button(false)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .pb(px(6.0))
                    .child(icon_well(spec.icon, 40.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                heading(spec.title.clone())
                                    .text_size(px(fs_lg()))
                                    .line_height(px(scale_px(24.0))),
                            )
                            .child(
                                div()
                                    .text_size(px(fs_base()))
                                    .line_height(px(scale_px(20.0)))
                                    .text_color(rgb(live().muted))
                                    .whitespace_normal()
                                    .child(spec.body.clone()),
                            ),
                    ),
            )
            .footer(
                div()
                    .flex()
                    .flex_row()
                    .justify_end()
                    .gap(px(BTN_GAP))
                    .pt(px(4.0))
                    .child(
                        Button::new("confirm-cancel")
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("confirm-ok")
                            .primary()
                            .label(spec.action.clone())
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                on_confirm(window, cx);
                            }),
                    ),
            )
    });
}
