//! GPUI `RenderOnce` implementation for [`Button`].

use gpui_kit::base::Button as Control;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Sizable as _, Size as ControlSize};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window, px, rgb,
};

use crate::views::colors::live;
use crate::views::ui::{CTRL_RADIUS, font_display, font_ui, fs_base, fs_sm, scale_px};

use super::style::{busy_look, disabled_look, focus_ring, hover_tone, icon_color, rest_tone};
use super::{BTN_H, BTN_ICON_GAP, BTN_PAD_X, Button, MIN_WIDTH, Tone};

impl RenderOnce for Button {
    /// Builds the control: tone surfaces, spinner or icon, and caps label,
    /// with the hover flag feeding the icon's colour next frame.
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Button {
            id,
            tone,
            label,
            icon,
            tooltip,
            disabled,
            loading,
            on_click,
        } = self;

        let blocked = disabled || loading;
        // SVG icons snapshot their colour at build time, so a hover style on
        // the button never reaches them. Remember the pointer and paint the
        // icon with the hover foreground on the next frame.
        let hot = (!blocked && icon.is_some()).then(|| {
            window.use_keyed_state(SharedString::from(format!("btn-hot-{id}")), cx, |_, _| {
                false
            })
        });
        let is_hot = hot.as_ref().is_some_and(|flag| *flag.read(cx));
        let glyph = rgb(icon_color(tone, disabled && !loading, is_hot));
        let icon: Option<AnyElement> = if loading {
            Some(
                Spinner::new()
                    .with_size(ControlSize::Small)
                    .color(glyph.into())
                    .into_any_element(),
            )
        } else {
            icon.map(|icon| {
                icon.with_size(ControlSize::Small)
                    .text_color(glyph)
                    .into_any_element()
            })
        };
        let accessible = label.clone().or_else(|| tooltip.clone());
        let labelled = label.is_some();

        let btn_h = BTN_H.max(scale_px(BTN_H));
        let mut button = Control::new(id)
            .disabled(blocked)
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .rounded(px(CTRL_RADIUS))
            .border_1()
            .font_family(font_ui())
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(fs_sm()))
            // Primary CTA uses the display face at semibold, one step up.
            .when(tone == Tone::Primary, |button| {
                button
                    .font_family(font_display())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(fs_base()))
            })
            .whitespace_nowrap()
            .gap(px(BTN_ICON_GAP))
            .when(labelled, |button| {
                button.h(px(btn_h)).px(px(BTN_PAD_X)).min_w(px(MIN_WIDTH))
            })
            .when(!labelled, |button| button.size(px(btn_h)))
            .styles(move |styles| {
                styles.disabled(move |style| {
                    if loading {
                        busy_look(style, tone)
                    } else {
                        disabled_look(style, tone)
                    }
                })
            })
            .when_some(accessible, |button, name| button.accessibility_label(name))
            .when_some(on_click.filter(|_| !blocked), |button, on_click| {
                button.on_click(on_click)
            });

        button = rest_tone(button, tone);
        if blocked {
            button = button.cursor_default();
        } else {
            button = button
                .cursor_pointer()
                .focus_visible(|style| style.border_color(rgb(live().signal)).shadow(focus_ring()));
            button = hover_tone(button, tone);
            if let Some(flag) = hot {
                button = button.on_hover(move |hovered, _, cx| {
                    flag.update(cx, |value, cx| {
                        if *value != *hovered {
                            *value = *hovered;
                            cx.notify();
                        }
                    });
                });
            }
        }

        if let Some(tooltip) = tooltip {
            button =
                button.tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx));
        }

        button
            .when_some(icon, |button, icon| button.child(icon))
            .when_some(label, |button, label| button.child(label))
    }
}
