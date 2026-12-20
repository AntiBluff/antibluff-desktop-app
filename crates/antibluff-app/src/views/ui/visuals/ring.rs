//! Ring gauge canvas painting and layout.

use std::f32::consts::PI;

use gpui_kit::{
    Bounds, Div, FontWeight, ParentElement as _, PathBuilder, Pixels, Point, SharedString,
    Styled as _, Window, canvas, div, point, px, rgb,
};

use crate::views::colors::live;
use crate::views::ui::text::caps;
use crate::views::ui::tokens::{FONT_MONO, font_display, fs_title, fs_xs, scale_px};

/// Ring gauge: a thin track with a flat-ended coloured arc from twelve
/// o'clock, and the figure and caption centred in the hole.
pub fn ring_gauge(
    percent: u32,
    color: u32,
    diameter: f32,
    figure_text: impl Into<SharedString>,
    caption: impl Into<SharedString>,
) -> Div {
    let percent = percent.min(100);
    let track = live().card_hover;
    div()
        .relative()
        .flex_shrink_0()
        .size(px(diameter))
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    paint_ring(bounds, percent, color, track, window);
                },
            )
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(1.0))
                .child(
                    div()
                        .font_family(font_display())
                        .text_size(px(fs_title()))
                        .font_weight(FontWeight::BOLD)
                        .line_height(px(scale_px(26.0)))
                        .text_color(rgb(live().ink))
                        .child(figure_text.into()),
                )
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(px(fs_xs()))
                        .text_color(rgb(live().muted))
                        .child(caps(caption)),
                ),
        )
}

/// Paint the ring into `bounds`: the track as two half-turn sectors, then
/// the arc from twelve o'clock, split the same way once it passes the half
/// turn.
fn paint_ring(bounds: Bounds<Pixels>, percent: u32, color: u32, track: u32, window: &mut Window) {
    let thickness = px(8.0);
    let center = point(
        bounds.origin.x + bounds.size.width * 0.5,
        bounds.origin.y + bounds.size.height * 0.5,
    );
    let outer = if bounds.size.width < bounds.size.height {
        bounds.size.width * 0.5
    } else {
        bounds.size.height * 0.5
    };
    let inner = outer - thickness;
    let start = -PI * 0.5;

    // Track, as two halves so the polygon never has to close on itself.
    paint_ring_sector(center, outer, inner, start, PI, track, window);
    paint_ring_sector(center, outer, inner, start + PI, PI, track, window);

    if percent == 0 {
        return;
    }
    let sweep = (percent as f32 / 100.0) * 2.0 * PI;
    if sweep > PI {
        paint_ring_sector(center, outer, inner, start, PI, color, window);
        paint_ring_sector(center, outer, inner, start + PI, sweep - PI, color, window);
    } else {
        paint_ring_sector(center, outer, inner, start, sweep, color, window);
    }
}

/// Fill one ring sector as a polygon strip between the outer and inner radii,
/// stepped at 96 points per full turn.
fn paint_ring_sector(
    center: Point<Pixels>,
    outer: Pixels,
    inner: Pixels,
    start: f32,
    sweep: f32,
    color: u32,
    window: &mut Window,
) {
    let steps = ((sweep / (2.0 * PI)) * 96.0).ceil().max(2.0) as usize;
    let mut points = Vec::with_capacity(steps * 2 + 2);
    for i in 0..=steps {
        let angle = start + sweep * (i as f32 / steps as f32);
        let (sy, sx) = angle.sin_cos();
        points.push(point(center.x + outer * sx, center.y + outer * sy));
    }
    for i in (0..=steps).rev() {
        let angle = start + sweep * (i as f32 / steps as f32);
        let (sy, sx) = angle.sin_cos();
        points.push(point(center.x + inner * sx, center.y + inner * sy));
    }
    let mut path = PathBuilder::fill();
    path.add_polygon(&points, true);
    if let Ok(path) = path.build() {
        window.paint_path(path, rgb(color));
    }
}
