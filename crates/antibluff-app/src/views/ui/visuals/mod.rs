//! Data visuals: level colours, icon wells, progress lines, and the ring gauge.

mod ring;

pub use ring::ring_gauge;

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{
    Div, FontWeight, ParentElement as _, SharedString, Styled as _, div,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::views::colors::live;

use super::chips::dot;
use super::tokens::CTRL_RADIUS;

// ── Data visuals ────────────────────────────────────────────────────────────
//
// Two shapes: a ring for the one headline number and a thin line for
// everything else. Pages pass a percent and a [`Level`]; they do not paint.

/// Good, normal, bad. Picks the status colour for a value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Good,
    Normal,
    Bad,
}

impl Level {
    /// High values are healthy. Coverage and the overall health score.
    pub fn from_health(percent: u32) -> Self {
        match percent {
            80..=100 => Self::Good,
            50..=79 => Self::Normal,
            _ => Self::Bad,
        }
    }

    /// High values are bad. Share of items with findings, unscanned share.
    pub fn from_pressure(percent: u32) -> Self {
        match percent {
            0..=39 => Self::Good,
            40..=74 => Self::Normal,
            _ => Self::Bad,
        }
    }

    /// Solid colour for a dot, line, or ring. The mid tier stays neutral —
    /// the palette's only alarm is red, and a middling reading is
    /// information, not an alarm.
    pub fn color(self) -> u32 {
        match self {
            Self::Good => live().green,
            Self::Normal => live().ink_soft,
            Self::Bad => live().red,
        }
    }
}

/// Square icon tile used on action tiles and settings rows.
pub fn icon_well(icon: IconName, size: f32) -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(CTRL_RADIUS))
        .bg(rgb(live().card_inner))
        .border_1()
        .border_color(rgb(live().hairline))
        .text_color(rgb(live().ink_soft))
        .child(Icon::new(icon).size(px((size * 0.5).round())))
}

/// Thin progress line. The track is the hover surface so it stays visible on
/// both card tones.
pub fn progress_line(percent: u32, color: u32) -> Div {
    let percent = percent.min(100);
    div()
        .relative()
        .w_full()
        .h(px(4.0))
        .bg(rgb(live().card_hover))
        .overflow_hidden()
        .when(percent > 0, |track| {
            track.child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .h_full()
                    .w(gpui_kit::relative(percent as f32 / 100.0))
                    .bg(rgb(color)),
            )
        })
}

/// Thin line split into coloured segments, each taking its share of the whole.
/// Shows composition where [`progress_line`] shows a single share. An empty
/// `parts` (or all zeros) paints just the track.
pub fn stacked_line(parts: &[(usize, u32)]) -> Div {
    stacked_bar(parts, 4.0)
}

/// A [`stacked_line`] of any height, for where the split is the subject and
/// not a footnote under a figure.
pub fn stacked_bar(parts: &[(usize, u32)], height: f32) -> Div {
    let total: usize = parts.iter().map(|(n, _)| *n).sum();
    div()
        .flex()
        .flex_row()
        .gap(px(2.0))
        .w_full()
        .h(px(height))
        .bg(rgb(live().card_hover))
        .overflow_hidden()
        .when(total > 0, |track| {
            track.children(parts.iter().filter(|(n, _)| *n > 0).map(|(n, color)| {
                div()
                    .h_full()
                    .w(gpui_kit::relative(*n as f32 / total as f32))
                    .bg(rgb(*color))
            }))
        })
}

/// Coloured dot and a short count, for the trailing row of a
/// [`super::typography::figure_row`].
pub fn count_legend(color: u32, text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .flex_shrink_0()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(live().ink_soft))
        .whitespace_nowrap()
        // Centre the dot on the lowercase letters, which sit a little below
        // the middle of the tall caption line box.
        .child(dot(color).relative().top(px(1.0)))
        .child(text.into())
}

#[cfg(test)]
mod level_tests {
    use super::Level;

    #[test]
    fn health_and_pressure_use_opposite_ends_of_the_scale() {
        assert_eq!(Level::from_health(90), Level::Good);
        assert_eq!(Level::from_health(60), Level::Normal);
        assert_eq!(Level::from_health(20), Level::Bad);
        assert_eq!(Level::from_pressure(10), Level::Good);
        assert_eq!(Level::from_pressure(50), Level::Normal);
        assert_eq!(Level::from_pressure(90), Level::Bad);
    }
}
