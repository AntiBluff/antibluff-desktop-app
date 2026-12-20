//! Spring-animated rendering for the sidebar activity card.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    AnimationExt as _, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, SpringAnimation, SpringConfig, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::views::AntiBluffMainWindow;
use crate::views::ui::{FONT_MONO, ROW_RADIUS, caps, fs_sm, fs_xs, live, scale_px};

use super::parts::{progress_section, status_indicator};
use super::snapshot::FooterSnapshot;

impl AntiBluffMainWindow {
    /// Live scan progress and transient notices. Lives in the sidebar so it
    /// never covers page content.
    pub(crate) fn activity_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.footer.open;
        let inner = self.status_bar(cx).into_any_element();
        div().w_full().with_spring(
            "footer-slide",
            SpringAnimation::new(SpringConfig::new(210.0, 24.0, 1.0))
                .to(if open { 1.0 } else { 0.0 })
                .from(0.0)
                .with_epsilon(0.005),
            move |slot, t| {
                let opacity = t.clamp(0.0, 1.0);
                let visible = open || opacity > 0.01;
                slot.when(visible, |slot| {
                    let slide_y = (1.0 - t) * 10.0;
                    slot.child(
                        div()
                            .relative()
                            .top(px(slide_y))
                            .opacity(opacity)
                            .pb(px(8.0))
                            .child(inner),
                    )
                })
            },
        )
    }

    /// The card's bordered shell; empty until a snapshot exists.
    fn status_bar(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let Some(snapshot) = self.footer.last_snapshot.as_ref() else {
            return div();
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .px(px(12.0))
            .py(px(10.0))
            .rounded(px(ROW_RADIUS))
            .overflow_hidden()
            .bg(rgb(live().card))
            .border_1()
            .border_color(rgb(live().hairline))
            .child(self.render_footer_contents(
                snapshot,
                self.footer.live_activity,
                self.footer.live_banner.clone(),
                cx,
            ))
    }

    /// The card's rows: indicator dot, title, dismiss X, then the item, bar,
    /// and counter when the snapshot carries progress.
    fn render_footer_contents(
        &self,
        snapshot: &FooterSnapshot,
        activity: bool,
        banner_for_dismiss: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let indicator = status_indicator(snapshot.dot_color, snapshot.pulsing);
        let dismiss = div()
            .id("footer-dismiss")
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .size(px(18.0))
            .cursor_pointer()
            .text_color(rgb(live().faint))
            .hover(|s| s.text_color(rgb(live().signal)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.footer.dismiss(activity, &banner_for_dismiss);
                cx.notify();
            }))
            .child(Icon::new(IconName::X).xsmall());

        let is_progress = snapshot.bar_pct.is_some();
        let title: SharedString = snapshot.title.clone().into();

        // Row 1: indicator · title · dismiss
        let head = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .w_full()
            .min_w_0()
            .child(indicator)
            .child(if is_progress {
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .font_family(FONT_MONO)
                    .text_size(px(fs_sm()))
                    .text_color(rgb(live().ink))
                    .child(caps(title))
            } else {
                // Notices wrap to a few lines; the sidebar is narrow.
                div()
                    .min_w_0()
                    .flex_1()
                    .text_size(px(fs_sm()))
                    .line_height(px(scale_px(17.0)))
                    .text_color(rgb(live().ink_soft))
                    .whitespace_normal()
                    .line_clamp(4)
                    .child(title)
            })
            .child(dismiss);

        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(px(6.0))
            .child(head)
            // Row 2: the item being worked on, full width
            .children(
                snapshot
                    .detail
                    .as_ref()
                    .filter(|d| !d.is_empty())
                    .map(|detail| {
                        div()
                            .w_full()
                            .min_w_0()
                            .truncate()
                            .text_size(px(fs_xs()))
                            .text_color(rgb(live().muted))
                            .child(SharedString::from(detail.clone()))
                    }),
            )
            // Row 3: bar, then counter · percent
            .when(is_progress, |col| col.child(progress_section(snapshot)))
    }
}
