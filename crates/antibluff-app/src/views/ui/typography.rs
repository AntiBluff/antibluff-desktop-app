//! Typography atoms: page headers, titles, figures, labels, and body text.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    Div, FontWeight, ParentElement as _, SharedString, Styled as _, div,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::views::colors::live;

use super::text::caps;
use super::tokens::{
    FONT_MONO, font_display, fs_base, fs_md, fs_sm, fs_stat, fs_title, fs_xs, scale_px,
};

/// Page title with an optional one-line subtitle. Caller appends actions;
/// the actions column is centred against the whole title block, so a page's
/// controls sit at one height whatever the title beneath them says.
pub fn page_header(title: impl Into<SharedString>, subtitle: Option<SharedString>) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .w_full()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(3.0))
                .min_w_0()
                .child(title_text(title))
                .when_some(subtitle, |col, subtitle| {
                    col.child(
                        div()
                            .truncate()
                            .text_size(px(fs_base()))
                            .text_color(rgb(live().muted))
                            .child(subtitle),
                    )
                }),
        )
}

/// Page-title sized line. Display face, sentence case per `DESIGN.md`.
pub fn title_text(text: impl Into<SharedString>) -> Div {
    div()
        .font_family(font_display())
        .text_size(px(fs_title()))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(live().ink))
        .line_height(px(scale_px(28.0)))
        .child(text.into())
}

/// A title inside a card or row: display face, sentence case. Caller sets the size.
pub fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .font_family(font_display())
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(live().ink))
        .child(text.into())
}

/// Leading of a [`figure`].
const FIGURE_LH: f32 = 30.0;

/// Line height for [`FS_SM`] text that puts its baseline on a [`figure`]'s
/// baseline when both sit in a bottom-aligned row.
///
/// GPUI draws a baseline `(line_height + descent − ascent) / 2` above the
/// bottom of its line box. A 26px Tektur figure (ascent 1.0em, descent
/// 0.3em) on 30px leading puts it 5.9px up; 12px Tektur (same metrics) needs
/// a 20px box to land within a tenth of a pixel. Nested rows (a dot and a
/// label) have no text baseline of their own, which is why the row aligns
/// bottoms instead of baselines.
const FIGURE_CAPTION_LH: f32 = 20.0;

/// Large figure. Display face, tight leading.
pub fn figure(text: impl Into<SharedString>) -> Div {
    div()
        .font_family(font_display())
        .text_size(px(fs_stat()))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(live().ink))
        .line_height(px(scale_px(FIGURE_LH)))
        .child(text.into())
}

/// A figure with smaller text sitting on its baseline: a caption, or a row of
/// [`super::visuals::count_legend`]s. `trailing` receives the caption line height and may hold
/// nested rows.
pub fn figure_row(value: impl Into<SharedString>, trailing: Div) -> Div {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_end()
        .gap_x(px(10.0))
        .gap_y(px(4.0))
        .min_w_0()
        .child(figure(value))
        .child(
            trailing
                .min_w_0()
                .text_size(px(fs_sm()))
                .line_height(px(scale_px(FIGURE_CAPTION_LH))),
        )
}

/// Caption for a [`figure_row`].
pub fn figure_caption(text: impl Into<SharedString>) -> Div {
    div()
        .truncate()
        .text_color(rgb(live().muted))
        .child(text.into())
}

/// Small label above a value. Caps so it reads as a label and not as a
/// second line of copy.
pub fn label(text: impl Into<SharedString>) -> Div {
    div()
        .font_family(FONT_MONO)
        .text_size(px(fs_xs()))
        .text_color(rgb(live().muted))
        .child(caps(text))
}

/// Icon + title row used at the top of a card. Never shrinks, so controls
/// beside it cannot push it out of the card.
pub fn card_title(icon: IconName, title: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .flex_shrink_0()
        .child(Icon::new(icon).small().text_color(rgb(live().muted)))
        .child(heading(title).whitespace_nowrap().text_size(px(fs_md())))
}

/// Small muted label above a group of controls.
pub fn section_label(text: impl Into<SharedString>) -> Div {
    div()
        .font_family(FONT_MONO)
        .text_size(px(fs_xs()))
        .text_color(rgb(live().muted))
        .child(caps(text))
}

/// Name of a settings row: reading face, sentence case. Quieter than a
/// [`heading`], so a page of rows does not shout.
pub fn row_title(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(fs_base()))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(live().ink))
        .child(text.into())
}

/// Secondary body text.
pub fn muted(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(fs_sm()))
        .text_color(rgb(live().muted))
        .child(text.into())
}
