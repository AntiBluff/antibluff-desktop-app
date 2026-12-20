//! Sub-elements for the sidebar activity card: pulsing indicator dot and progress bar.

use std::time::Duration;

use gpui_kit::component::progress::Progress;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, Div, IntoElement, ParentElement as _, SharedString,
    Styled as _, div, ease_in_out, px, rgb,
};

use crate::views::ui::{FONT_MONO, fs_xs, dot, live};

use super::snapshot::FooterSnapshot;

/// Indicator dot with an optional pulsing halo while an activity is running.
pub(super) fn status_indicator(dot_color: u32, pulsing: bool) -> AnyElement {
    if pulsing {
        div()
            .relative()
            .flex_shrink_0()
            .size(px(14.0))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .absolute()
                    .size(px(14.0))
                    .rounded_full()
                    .bg(rgb(dot_color))
                    .with_animation(
                        "footer-pulse",
                        Animation::new(Duration::from_millis(1400))
                            .repeat()
                            .with_easing(ease_in_out),
                        |halo, delta| {
                            let wave = 1.0 - (delta * 2.0 - 1.0).abs();
                            halo.opacity(0.10 + wave * 0.26)
                        },
                    ),
            )
            .child(dot(dot_color))
            .into_any_element()
    } else {
        div()
            .flex_shrink_0()
            .size(px(14.0))
            .flex()
            .items_center()
            .justify_center()
            .child(dot(dot_color))
            .into_any_element()
    }
}

/// Progress bar and trailing counter/percent row for an active scan or discovery.
pub(super) fn progress_section(snapshot: &FooterSnapshot) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .w_full()
        .pt(px(2.0))
        .children(snapshot.bar_pct.map(|pct| {
            Progress::new("footer-progress")
                .w_full()
                .h(px(3.0))
                .color(rgb(live().signal))
                .value(pct as f32)
        }))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .w_full()
                .child(
                    div()
                        .text_size(px(fs_xs()))
                        .text_color(rgb(live().faint))
                        .child(SharedString::from(
                            snapshot.meta_prefix.clone().unwrap_or_default(),
                        )),
                )
                .children(snapshot.meta_accent.as_ref().map(|accent| {
                    div()
                        .font_family(FONT_MONO)
                        .text_size(px(fs_xs()))
                        .text_color(rgb(live().signal))
                        .child(SharedString::from(accent.clone()))
                })),
        )
}
