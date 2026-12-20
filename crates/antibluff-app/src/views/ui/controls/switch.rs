//! Hardware-tooled toggle switch control.

use std::rc::Rc;

use gpui_kit::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
    rgb,
};

use crate::views::colors::live;
use crate::views::ui::tokens::CHIP_RADIUS;

/// Callback invoked when a [`Switch`] toggles between off and on.
type SwitchChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// Squarer hardware-tooled switch matching `app-preview.css` `.app-switch`:
/// a `6px`-rounded track (`40×20`) with a circular thumb (`14×14`).
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    checked: bool,
    on_change: Option<SwitchChangeHandler>,
}

impl Switch {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            checked: false,
            on_change: None,
        }
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let checked = self.checked;
        let on_change = self.on_change;
        let track_bg = if checked {
            live().signal
        } else {
            live().card_inner
        };
        let track_border = if checked {
            live().signal
        } else {
            live().hairline
        };
        let thumb_bg = if checked { live().canvas } else { live().ink };

        div()
            .id(self.id)
            .relative()
            .flex_shrink_0()
            .w(px(40.0))
            .h(px(20.0))
            .rounded(px(CHIP_RADIUS))
            .bg(rgb(track_bg))
            .border_1()
            .border_color(rgb(track_border))
            .cursor_pointer()
            .when(!checked, |el| {
                el.hover(|s| s.border_color(rgb(live().outline)))
            })
            .when_some(on_change, |el, handler| {
                el.on_click(move |_, window, cx| {
                    let next = !checked;
                    handler(&next, window, cx);
                })
            })
            .child(
                div()
                    .absolute()
                    .top(px(2.0))
                    .left(px(if checked { 22.0 } else { 2.0 }))
                    .size(px(14.0))
                    .rounded_full()
                    .bg(rgb(thumb_bg)),
            )
    }
}
