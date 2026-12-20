//! The finding-review body: optional issue sidebar, notice banner, and detail
//! pane (severity chips, prose, remediation box, and evidence code block).

use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    div, prelude::FluentBuilder as _, px, rgb, rgba,
};

use crate::views::ui::{
    FONT_MONO, fs_base, fs_lg, fs_xs, ROW_RADIUS, label, live, severity_chip, with_alpha,
};

use super::code::code_block;
use super::list::{finding_list_row, issue_list, notice_banner};
use super::vm::{ReviewFinding, confidence_percent};
use super::window::FindingReview;

impl FindingReview {
    /// Renders the split body: issue sidebar (when multiple findings exist) and
    /// the scrollable detail pane for the selected finding.
    pub(super) fn render_body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let finding = self.selected_finding();
        let finding_count = self.findings.len();
        let selected = self.selected;

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_row()
            .when(finding_count > 1, |body| {
                body.child(
                    div()
                        .w(px(280.0))
                        .flex_shrink_0()
                        .h_full()
                        .flex()
                        .flex_col()
                        .border_r_1()
                        .border_color(rgb(live().hairline))
                        .bg(rgb(live().sidebar))
                        .child(
                            div()
                                .flex_shrink_0()
                                .px(px(16.0))
                                .pt(px(14.0))
                                .pb(px(8.0))
                                .child(label(format!(
                                    "{} {}",
                                    finding_count,
                                    if finding_count == 1 {
                                        "issue"
                                    } else {
                                        "issues"
                                    }
                                ))),
                        )
                        .child(issue_list(
                            &self.list_scroll,
                            self.findings.iter().enumerate().map(|(index, finding)| {
                                finding_list_row(index, finding, index == selected, cx)
                            }),
                        )),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .children(self.notice.as_deref().map(notice_banner))
                    .child(
                        div()
                            .id("finding-body")
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .p(px(20.0))
                            .overflow_y_scrollbar()
                            .id(("finding-body-scroll", selected))
                            .children(finding.map(render_detail)),
                    ),
            )
    }
}

/// Renders the selected finding's full detail body.
fn render_detail(finding: &ReviewFinding) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .w_full()
        .min_w_0()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(severity_chip(&finding.severity))
                        .child(finding.kind.chip()),
                )
                .children(
                    confidence_percent(&finding.confidence)
                        .map(|pct| label(format!("{pct}% confidence")).flex_shrink_0()),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .w_full()
                .min_w_0()
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .text_size(px(fs_lg()))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(live().ink))
                        .line_height(px(24.0))
                        .whitespace_normal()
                        .child(finding.title.clone()),
                )
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .text_size(px(fs_base()))
                        .text_color(rgb(live().ink_soft))
                        .line_height(px(21.0))
                        .whitespace_normal()
                        .child(finding.description.clone()),
                ),
        )
        .children(finding.remediation.as_deref().map(render_remediation))
        .child(render_evidence(finding))
}

/// Renders the "HOW TO FIX" callout card when remediation guidance is present.
fn render_remediation(fix: &str) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap(px(12.0))
        .w_full()
        .px(px(14.0))
        .py(px(12.0))
        .rounded(px(ROW_RADIUS))
        .bg(rgb(live().sidebar))
        .border_1()
        .border_color(rgba(with_alpha(live().green, 0x66)))
        .child(
            Icon::new(IconName::Check)
                .small()
                .text_color(rgb(live().green)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .min_w_0()
                .flex_1()
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(px(fs_xs()))
                        .text_color(rgb(live().green))
                        .child("HOW TO FIX"),
                )
                .child(
                    div()
                        .text_size(px(fs_base()))
                        .text_color(rgb(live().ink_soft))
                        .whitespace_normal()
                        .line_height(px(20.0))
                        .child(fix.to_string()),
                ),
        )
}

/// Renders the Evidence heading, rule/engine metadata, and source excerpt block.
fn render_evidence(finding: &ReviewFinding) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .w_full()
        .min_w_0()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .min_w_0()
                .child(label("Evidence"))
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(fs_xs()))
                        .text_color(rgb(live().faint))
                        .child(format!("{} · {}", finding.rule_id, finding.engine)),
                ),
        )
        .child(code_block(finding.locus.clone(), &finding.code))
}
