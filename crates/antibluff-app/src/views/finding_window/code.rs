//! The source-excerpt block: file strip, note strip, and the highlighted lines.

use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px, rgb, rgba,
};

use crate::views::ui::{fs_sm, fs_xs, ROW_RADIUS, live, with_alpha};

use super::vm::{CodeState, RenderedCodeLine};

/// Source excerpt. The strip on top names the file and line; when the file
/// could not be read, a second strip carries that note.
pub(super) fn code_block(locus: String, code: &CodeState) -> impl IntoElement {
    let (loading, excerpt) = match code {
        CodeState::Loading => (true, None),
        CodeState::Ready(excerpt) => (false, Some(excerpt)),
    };
    let note = excerpt.map(|e| e.note.clone()).unwrap_or_default();
    let lines: &[RenderedCodeLine] = excerpt.map(|e| e.lines.as_slice()).unwrap_or(&[]);
    let truncated = excerpt.is_some_and(|e| e.truncated);
    // The note repeats the locus when the excerpt was read from the file.
    let note_is_path = note.as_ref() == locus || locus.starts_with(note.as_ref());
    let show_note = !note.trim().is_empty() && !note_is_path;
    div()
        .id("finding-code")
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(ROW_RADIUS))
        .bg(rgb(live().sidebar))
        .border_1()
        .border_color(rgb(live().hairline))
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .px(px(12.0))
                .h(px(34.0))
                .bg(rgb(live().card))
                .border_b_1()
                .border_color(rgb(live().hairline))
                .child(
                    Icon::new(IconName::FileScan)
                        .xsmall()
                        .text_color(rgb(live().muted)),
                )
                .child(
                    div()
                        .truncate()
                        .min_w_0()
                        .font_family("Menlo")
                        .text_size(px(fs_xs()))
                        .text_color(rgb(live().ink_soft))
                        .child(locus),
                ),
        )
        .when(show_note, |block| {
            block.child(
                div()
                    .px(px(12.0))
                    .py(px(8.0))
                    .text_size(px(fs_xs()))
                    .text_color(rgb(live().muted))
                    .line_height(px(16.0))
                    .whitespace_normal()
                    .border_b_1()
                    .border_color(rgb(live().hairline))
                    .child(note),
            )
        })
        .when(loading, |block| {
            block.child(
                div()
                    .px(px(12.0))
                    .py(px(14.0))
                    .text_size(px(fs_sm()))
                    .text_color(rgb(live().faint))
                    .child("Reading the installed file…"),
            )
        })
        .when(!loading && lines.is_empty(), |block| {
            block.child(
                div()
                    .px(px(12.0))
                    .py(px(14.0))
                    .text_size(px(fs_sm()))
                    .text_color(rgb(live().faint))
                    .child("No source excerpt for this issue."),
            )
        })
        .when(!lines.is_empty(), |block| {
            block.child(
                div()
                    .overflow_x_scrollbar()
                    .py(px(8.0))
                    .font_family("Menlo")
                    .text_size(px(12.0))
                    .line_height(px(19.0))
                    .children(lines.iter().map(|line| {
                        div()
                            .flex()
                            .flex_row()
                            .items_start()
                            .gap(px(12.0))
                            .pr(px(12.0))
                            .when(line.highlighted, |row| {
                                row.bg(rgba(with_alpha(live().red, 0x16)))
                            })
                            .child(
                                div()
                                    .w(px(44.0))
                                    .flex_shrink_0()
                                    .text_right()
                                    .text_color(rgb(if line.highlighted {
                                        live().red
                                    } else {
                                        live().faint
                                    }))
                                    .child(line.number_label.clone()),
                            )
                            .child(
                                div()
                                    .whitespace_nowrap()
                                    .text_color(rgb(if line.highlighted {
                                        live().ink
                                    } else {
                                        live().ink_soft
                                    }))
                                    .child(line.text.clone()),
                            )
                    }))
                    .when(truncated, |block| {
                        block.child(
                            div()
                                .px(px(12.0))
                                .pt(px(8.0))
                                .text_size(px(fs_xs()))
                                .text_color(rgb(live().faint))
                                .child("The finding continues past the lines shown here."),
                        )
                    }),
            )
        })
}
