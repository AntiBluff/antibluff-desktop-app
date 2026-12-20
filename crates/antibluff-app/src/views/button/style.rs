//! Tone surface, hover, busy, disabled, and focus-ring styles for [`super::Button`].

use gpui_kit::base::{Button as Control, StateStyle};
use gpui_kit::{
    BoxShadow, Hsla, InteractiveElement as _, StatefulInteractiveElement as _, Styled as _, px,
    rgb, rgba, transparent_black,
};

use crate::views::colors::{live, with_alpha};

use super::Tone;

/// The icon's colour: faint when disabled, Carbon Ink on Safety Orange,
/// `on_accent` on Selected, Safety Orange on hovered ghost buttons.
pub(super) fn icon_color(tone: Tone, disabled: bool, hot: bool) -> u32 {
    if disabled {
        live().faint
    } else if tone == Tone::Primary {
        live().on_signal
    } else if tone == Tone::Selected {
        live().on_accent
    } else if hot && tone == Tone::Ghost {
        live().signal
    } else {
        live().ink_soft
    }
}

/// Applies the tone's resting surface, border, and label colour.
pub(super) fn rest_tone(button: Control, tone: Tone) -> Control {
    match tone {
        Tone::Primary => button
            .bg(rgb(live().signal_fill))
            .border_color(rgb(live().signal_fill))
            .text_color(rgb(live().on_signal)),
        Tone::Selected => button
            .bg(rgb(live().accent))
            .border_color(rgb(live().accent))
            .text_color(rgb(live().on_accent)),
        Tone::Secondary => button
            .bg(rgb(live().card_inner))
            .border_color(rgb(live().hairline))
            .text_color(rgb(live().ink)),
        Tone::Ghost => button
            .bg(transparent_black())
            .border_color(transparent_black())
            .text_color(rgb(live().ink_soft)),
    }
}

/// Applies the tone's hover and pressed styles.
pub(super) fn hover_tone(button: Control, tone: Tone) -> Control {
    match tone {
        Tone::Primary => button
            .hover(|style| {
                style
                    .bg(rgb(live().signal_fill_hover))
                    .border_color(rgb(live().signal_fill_hover))
                    .text_color(rgb(live().on_signal))
            })
            .active(|style| {
                style
                    .bg(rgb(live().signal_fill_pressed))
                    .border_color(rgb(live().signal_fill_pressed))
                    .text_color(rgb(live().on_signal))
            }),
        Tone::Selected => button
            .hover(|style| {
                style
                    .bg(rgb(live().accent_hover))
                    .border_color(rgb(live().accent_hover))
                    .text_color(rgb(live().on_accent))
            })
            .active(|style| {
                style
                    .bg(rgb(live().accent_pressed))
                    .border_color(rgb(live().accent_pressed))
                    .text_color(rgb(live().on_accent))
            }),
        Tone::Secondary => button
            .hover(|style| {
                style
                    .bg(rgb(live().card_hover))
                    .border_color(rgb(live().outline))
                    .text_color(rgb(live().ink))
            })
            .active(|style| {
                style
                    .bg(rgb(live().card))
                    .border_color(rgb(live().signal))
                    .text_color(rgb(live().ink))
            }),
        Tone::Ghost => button
            .hover(|style| {
                style
                    .bg(rgb(live().card_inner))
                    .border_color(rgb(live().hairline))
                    .text_color(rgb(live().signal))
            })
            .active(|style| {
                style
                    .bg(rgb(live().card_hover))
                    .border_color(rgb(live().outline))
                    .text_color(rgb(live().signal_hover))
            }),
    }
}

/// Same fill as the resting button, so a spinner still sits on the action colour.
pub(super) fn busy_look(mut style: StateStyle, tone: Tone) -> StateStyle {
    style = match tone {
        Tone::Primary => style
            .bg(rgb(live().signal_fill))
            .border_color(rgb(live().signal_fill))
            .text_color(rgb(live().on_signal)),
        Tone::Selected => style
            .bg(rgb(live().accent))
            .border_color(rgb(live().accent))
            .text_color(rgb(live().on_accent)),
        Tone::Secondary => style
            .bg(rgb(live().card_inner))
            .border_color(rgb(live().hairline))
            .text_color(rgb(live().ink)),
        Tone::Ghost => style
            .bg(transparent_black())
            .border_color(transparent_black())
            .text_color(rgb(live().ink_soft)),
    };
    style.cursor_default()
}

/// The disabled look: flat fill per tone, faint text, no shadow.
pub(super) fn disabled_look(style: StateStyle, tone: Tone) -> StateStyle {
    let (bg, border): (Hsla, Hsla) = match tone {
        Tone::Primary | Tone::Selected => {
            (rgb(live().card_inner).into(), rgb(live().hairline).into())
        }
        Tone::Secondary => (transparent_black(), rgb(live().hairline).into()),
        Tone::Ghost => (transparent_black(), transparent_black()),
    };
    style
        .bg(bg)
        .border_color(border)
        .text_color(rgb(live().faint))
        .shadow_none()
        .cursor_default()
}

/// Keyboard focus ring: a translucent hazard spread just outside the border.
pub(super) fn focus_ring() -> Vec<BoxShadow> {
    let color: Hsla = rgba(with_alpha(live().signal, 0x66)).into();
    vec![BoxShadow::new(px(0.), px(0.), color).spread_radius(px(2.))]
}
