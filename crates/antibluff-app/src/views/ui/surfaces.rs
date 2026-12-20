//! Card surfaces and the brand lockup.

use gpui_kit::{Div, FontWeight, ParentElement as _, Styled as _, div, px, rgb, svg};

use antibluff_ipc::app_wordmark;

use crate::views::colors::live;

use super::tokens::{
    BRAND_MARK_PATH, CARD_PAD, CARD_RADIUS, CHIP_RADIUS, FS_STAT, font_display,
};

// ── Surfaces ────────────────────────────────────────────────────────────────

/// Primary card surface. Pages stack these on the canvas.
pub fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .p(px(CARD_PAD))
        .rounded(px(CARD_RADIUS))
        .bg(rgb(live().card))
        .border_1()
        .border_color(rgb(live().hairline))
}

/// Card with no inner padding, for lists whose rows run edge to edge.
pub fn card_flush() -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(CARD_RADIUS))
        .bg(rgb(live().card))
        .border_1()
        .border_color(rgb(live().hairline))
        .overflow_hidden()
}

/// Header strip of a flush card: title on the left, controls on the right.
pub fn card_header() -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .w_full()
        .px(px(CARD_PAD))
        .py(px(13.0))
}

/// One titled group inside a pane of a flush card, such as a section of the
/// Settings page. No border of its own: it opens with a [`band_header`] and
/// the caller closes it with a [`divider`].
pub fn pane_group() -> Div {
    div().flex().flex_col().w_full()
}

/// Header strip of a [`pane_group`]. One step darker than the card, so where
/// a group starts is visible without boxing the group in a second border.
pub fn band_header() -> Div {
    card_header()
        .flex_wrap()
        .gap_y(px(8.0))
        .bg(rgb(live().canvas))
}

/// 1px horizontal rule.
pub fn divider() -> Div {
    div().w_full().h(px(1.0)).bg(rgb(live().hairline))
}

// ── Brand ───────────────────────────────────────────────────────────────────

/// The wolf-in-sheep's-clothing mark's SVG viewBox is 100×100.
const BRAND_MARK_ASPECT: f32 = 1.0;

/// The wolf mark inside a raised rounded box and the two-tone wordmark
/// ("Anti" in Warm Phosphor, "Bluff" in Safety Orange) in the display face,
/// matching `DESIGN.md` and the landing-page app preview.
fn brand(mark_h: f32, text_size: f32, gap: f32) -> Div {
    let wordmark = app_wordmark();
    let word = if wordmark.eq_ignore_ascii_case("antibluff") {
        div()
            .flex()
            .flex_row()
            .items_baseline()
            .font_family(font_display())
            .font_weight(FontWeight::BOLD)
            .text_size(px(text_size))
            .whitespace_nowrap()
            .child(div().text_color(rgb(live().ink)).child("Anti"))
            .child(div().text_color(rgb(live().signal)).child("Bluff"))
    } else {
        div()
            .font_family(font_display())
            .font_weight(FontWeight::BOLD)
            .text_size(px(text_size))
            .text_color(rgb(live().ink))
            .whitespace_nowrap()
            .child(wordmark)
    };
    let box_size = (mark_h * 1.4).max(30.0);
    let glyph_h = (box_size * 0.84).round();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(gap))
        .child(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .size(px(box_size))
                .rounded(px(CHIP_RADIUS))
                .bg(rgb(live().card_inner))
                .border_1()
                .border_color(rgb(live().hairline))
                .child(
                    svg()
                        .path(BRAND_MARK_PATH)
                        .flex_shrink_0()
                        .w(px(glyph_h * BRAND_MARK_ASPECT))
                        .h(px(glyph_h))
                        .text_color(rgb(live().ink)),
                ),
        )
        .child(word)
}

/// The sidebar brand, enlarged slightly above the nav items for clear hierarchy.
pub fn brand_lockup() -> Div {
    brand(27.0, 16.0, 10.0).min_w_0().h(px(38.0))
}

/// The brand at twice the size, for the middle of the window while the app opens.
pub fn brand_splash() -> Div {
    brand(38.0, FS_STAT, 14.0)
}
