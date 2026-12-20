//! The issue column and the transient notice banner.

use gpui_kit::assets::IconName;
use gpui_kit::base::ScrollBounce;
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, ScrollHandle,
    Stateful, StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
    rgb, rgba,
};

use crate::views::ui::{
    CTRL_RADIUS, fs_base, fs_sm, fs_xs, live, severity_color, title_case, with_alpha,
};

use super::vm::{ReviewFinding, finding_list_label};
use super::window::FindingReview;

/// The issue column. Rows are direct children of the scrolled element so the
/// current row can be brought into view.
pub(super) fn issue_list(
    scroll: &ScrollHandle,
    rows: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    let scroll = scroll.clone();
    div()
        .flex_1()
        .min_h_0()
        .w_full()
        .relative()
        .flex()
        .flex_col()
        .child(ScrollBounce::new(
            "finding-list-bounce",
            &scroll,
            div()
                .id("finding-list")
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .px(px(8.0))
                .pb(px(8.0))
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .children(rows),
        ))
        .child(
            div().absolute().inset_0().child(
                Scrollbar::vertical(&scroll)
                    .id("finding-list-bar")
                    .viewport_from_layout(),
            ),
        )
}

/// One issue row; a click selects it and hands focus back to the window so
/// arrows keep working. Advisory titles split into id and package lines.
pub(super) fn finding_list_row(
    index: usize,
    finding: &ReviewFinding,
    active: bool,
    cx: &mut Context<FindingReview>,
) -> Stateful<gpui_kit::Div> {
    let (primary, package) = finding_list_label(&finding.title);
    let has_package = !package.is_empty();
    let severity = severity_color(&finding.severity);
    div()
        .id(("finding-pick", index))
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .px(px(10.0))
        .py(px(8.0))
        .rounded(px(CTRL_RADIUS))
        .cursor_pointer()
        .when(active, |row| row.bg(rgb(live().card_inner)))
        .hover(move |row| {
            if active {
                row
            } else {
                row.bg(rgb(live().card))
            }
        })
        .on_click(cx.listener(move |this, _, window, cx| {
            this.focus_handle.focus(window, cx);
            if this.selected == index {
                return;
            }
            this.selected = index;
            this.list_scroll.scroll_to_item(index);
            cx.notify();
        }))
        // Severity as a short bar, so a column of "High" chips does not
        // shout over the titles.
        .child(
            div()
                .flex_shrink_0()
                .w(px(3.0))
                .h(px(28.0))
                .bg(rgb(severity)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .truncate()
                        .text_size(px(fs_base()))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(if active { live().ink } else { live().ink_soft }))
                        .child(primary),
                )
                .when(has_package, |col| {
                    col.child(
                        div()
                            .truncate()
                            .text_size(px(fs_xs()))
                            .text_color(rgb(live().muted))
                            .child(format!("{} · {package}", title_case(&finding.severity))),
                    )
                })
                .when(!has_package, |col| {
                    col.child(
                        div()
                            .truncate()
                            .text_size(px(fs_xs()))
                            .text_color(rgb(live().muted))
                            .child(title_case(&finding.severity)),
                    )
                }),
        )
}

/// The transient banner above the detail pane. Text containing "no source line"
/// or "Failed to" reads as a failure; anything else reads as a success.
pub(super) fn notice_banner(notice: &str) -> gpui_kit::Div {
    let warning = notice.contains("no source line") || notice.contains("Failed to");
    let color = if warning { live().red } else { live().green };
    div()
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .mx(px(20.0))
        .mt(px(16.0))
        .px(px(12.0))
        .py(px(9.0))
        .rounded(px(CTRL_RADIUS))
        .bg(rgb(live().sidebar))
        .border_1()
        .border_color(rgba(with_alpha(color, 0x66)))
        .text_size(px(fs_sm()))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(color))
        .line_height(px(18.0))
        .whitespace_normal()
        .child(
            Icon::new(if warning {
                IconName::CircleAlert
            } else {
                IconName::Check
            })
            .xsmall(),
        )
        .child(notice.to_string())
}
