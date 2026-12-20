//! Static and helper components for the Skills section: folder path row,
//! empty state, loader warning row, and the pinned calibration footnote.

use crate::views::{AntiBluffMainWindow, ui::*};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    Context, Div, InteractiveElement as _, ParentElement as _, Stateful,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px, rgb,
};
use std::path::Path;

/// The skills folder as the user reads it: the home prefix shortened to `~`,
/// so the row carries the folder's place in it, not the whole absolute path.
fn tilde_path(path: &Path) -> String {
    let text = path.display().to_string();
    let Some(home) = dirs::home_dir() else {
        return text;
    };
    let home = home.display().to_string();
    match text.strip_prefix(&home) {
        Some(rest) => format!("~{rest}"),
        None => text,
    }
}

/// The folder row: where skills live on disk, the loader's digest epoch, and
/// the link that opens the folder in Finder. The open action lives here —
/// beside what it opens — so the header stays two controls wide.
pub(super) fn skills_folder_row(
    path: &Path,
    digest: &str,
    cx: &mut Context<AntiBluffMainWindow>,
) -> Div {
    let shown = tilde_path(path);
    let open_path = path.to_path_buf();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .px(px(CARD_PAD))
        .py(px(10.0))
        .min_w_0()
        .child(
            Icon::new(IconName::Folder)
                .small()
                .text_color(rgb(live().muted)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(fs_sm()))
                .text_color(rgb(live().ink_soft))
                .child(shown),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .flex_shrink_0()
                .when(!digest.is_empty(), |row| {
                    row.child(chip_quiet(format!("epoch {digest}")))
                })
                .child(
                    link_arrow("skills-open-folder", "Open folder").on_click(cx.listener(
                        move |_, _, _, _| {
                            if let Err(err) = open::that(&open_path) {
                                tracing::warn!("could not open the skills folder: {err:#}");
                            }
                        },
                    )),
                ),
        )
}

/// The empty list: what makes a skill, and the action that writes one.
pub(super) fn skills_empty_state(cx: &mut Context<AntiBluffMainWindow>) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .w_full()
        .py(px(34.0))
        .child(
            Icon::new(IconName::Sparkles)
                .size(px(20.0))
                .text_color(rgb(live().faint)),
        )
        .child(
            div()
                .max_w(px(460.0))
                .text_center()
                .text_size(px(fs_sm()))
                .text_color(rgb(live().muted))
                .whitespace_normal()
                .child(
                    "No skills yet — each folder you add under the skills directory becomes one",
                ),
        )
        .child(
            Button::new("btn-skills-example-empty")
                .label("Create example")
                .icon(Icon::new(IconName::Plus))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.create_example_skill(cx);
                })),
        )
}

/// One verbatim warning surfaced by the skills loader.
pub(super) fn skill_warning_row(idx: usize, warning: String) -> Stateful<Div> {
    div()
        .id(("skill-warning", idx))
        .flex()
        .flex_row()
        .items_start()
        .gap(px(8.0))
        .px(px(CARD_PAD))
        .py(px(6.0))
        .child(
            Icon::new(IconName::TriangleAlert)
                .xsmall()
                .text_color(rgb(live().red)),
        )
        .child(
            div()
                .text_size(px(fs_sm()))
                .text_color(rgb(live().ink_soft))
                .whitespace_normal()
                .child(warning),
        )
}

/// The Skills pane's pinned footnote: the calibration caveat, the same note
/// the Prompt manager carries, at the very bottom of the section — under a
/// hairline, quiet, and always in view while the list scrolls above it.
/// [`crate::views::shield`] mounts it as the pane's footer; the scrolling
/// section itself never carries it.
pub(crate) fn skills_footnote() -> Div {
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w_full()
        .child(divider())
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(px(7.0))
                .px(px(CARD_PAD))
                .py(px(10.0))
                .child(
                    Icon::new(IconName::Info)
                        .xsmall()
                        .flex_shrink_0()
                        .text_color(rgb(live().faint)),
                )
                .child(
                    div()
                        // The caveat is a footnote, not a ticker: it wraps to
                        // the pane's width and never runs past it.
                        .flex_1()
                        .min_w_0()
                        .text_size(px(fs_xs()))
                        .line_height(px(16.0))
                        .text_color(rgb(live().muted))
                        .whitespace_normal()
                        .child(
                            "Skills are advisory: the agent weighs them, and its \
                             verdict caps and the fail-closed gates stay in force. \
                             They do shift model behavior, so the measured \
                             false-positive and recall figures were taken without \
                             them.",
                        ),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::tilde_path;

    #[test]
    fn the_home_prefix_reads_as_a_tilde() {
        let home = dirs::home_dir().expect("the test machine has a home");
        assert_eq!(
            tilde_path(&home.join(".antibluff/skills")),
            "~/.antibluff/skills"
        );
        // A path outside the home stays absolute.
        assert_eq!(
            tilde_path(std::path::Path::new("/opt/skills")),
            "/opt/skills"
        );
    }
}
