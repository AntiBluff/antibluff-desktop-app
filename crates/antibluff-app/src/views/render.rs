//! Top-level GPUI `Render` implementation for [`super::AntiBluffMainWindow`].

use std::time::Instant;

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::{
    AnimationExt as _, Context, ElementId, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, prelude::FluentBuilder as _, px, rgb,
};

use super::startup;
use super::ui::{CONTENT_X, CONTENT_Y, SECTION_GAP, font_ui, fs_base, live};
use super::{ActiveTab, AntiBluffMainWindow};

impl Render for AntiBluffMainWindow {
    /// The whole window at once: sidebar beside the open page. On first open
    /// the startup logo and settle animation play over it, unless the user
    /// has asked for reduced motion.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_live_stamp();
        self.viewport_w = f32::from(window.viewport_size().width);

        let (status_banner, active_scan, discovery) = {
            let guard = self.state.lock().unwrap_or_else(|err| err.into_inner());
            (
                guard.status_banner.clone(),
                guard.active_scan.clone(),
                guard.discovery.clone(),
            )
        };

        self.prepare_footer(&status_banner, active_scan.as_ref(), discovery.as_ref());

        let page = match self.active_tab {
            ActiveTab::Home => self.render_home(cx).into_any_element(),
            ActiveTab::Inventory => self.render_inventory(cx).into_any_element(),
            ActiveTab::Shield => self.render_shield(cx).into_any_element(),
        };

        let content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .px(px(CONTENT_X))
            .pt(px(CONTENT_Y))
            .pb(px(20.0))
            // Inventory and Settings keep their own scrollers so the header and rail
            // stay put. Home scrolls as one column. The page token resets that scroll
            // when the list page changes, and each tab keeps its own offset.
            .child(if self.active_tab != ActiveTab::Home {
                div()
                    .flex_1()
                    .min_h_0()
                    .h_full()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(page)
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .pb(px(4.0))
                            .flex()
                            .flex_col()
                            .gap(px(SECTION_GAP))
                            .child(page),
                    )
                    .overflow_y_scrollbar()
                    .id((
                        ElementId::from(("page-scroll", self.active_tab.index())),
                        SharedString::from(self.list_scroll_token()),
                    ))
                    .into_any_element()
            });

        let frame = div()
            .size_full()
            .flex()
            .flex_row()
            .child(self.render_sidebar(cx));

        let root = div()
            .font_family(font_ui())
            .relative()
            .flex()
            .size_full()
            .bg(rgb(live().canvas))
            .text_color(rgb(live().ink))
            .text_size(px(fs_base()));

        if !self.show_splash || cx.reduce_motion() {
            return root.child(frame.child(content));
        }

        // Once, when the window opens: the logo alone, then the app fades up
        // and the page settles into place as the logo leaves. The frame keeps
        // its wrapper for good, so nothing under it changes identity when the
        // animation ends; only the logo is dropped.
        let now = Instant::now();
        let splash_until = *self.splash_until.get_or_insert(now + startup::STARTUP);
        root.child(
            frame
                .child(content.relative().with_animation(
                    "startup-settle",
                    startup::clock(),
                    |content, t| content.top(px(startup::page_drop(t))),
                ))
                .with_animation("startup-fade", startup::clock(), |frame, t| {
                    frame.opacity(startup::app_arrival(t))
                }),
        )
        .when(now < splash_until, |root| root.child(startup::splash()))
    }
}
