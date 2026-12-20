//! The sidebar: brand, nav items, and the activity card.

use gpui_kit::assets::IconName;
use gpui_kit::base::InteractiveElementExt as _;
use gpui_kit::component::Icon;
use gpui_kit::{
    Context, Div, DragMoveEvent, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px, rgb, transparent_black,
};

use super::ActiveTab;
use super::ui::{
    CHIP_RADIUS, FONT_MONO, Pane, PaneDrag, brand_lockup, font_ui, fs_sm, fs_xs, live, pane_edge,
    scale_px,
};

impl super::AntiBluffMainWindow {
    /// One sidebar row: icon and sentence-case label, matching the landing-page
    /// app preview's raised-well active state.
    fn nav_item(
        &self,
        id: &'static str,
        icon: IconName,
        label: &'static str,
        tab: ActiveTab,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.active_tab == tab;
        div()
            .id(id)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.0))
            .h(px(34.0_f32.max(scale_px(34.0))))
            .px(px(10.0))
            .rounded(px(CHIP_RADIUS))
            .border_1()
            .border_color(if active {
                rgb(live().hairline).into()
            } else {
                transparent_black()
            })
            .cursor_pointer()
            .font_family(font_ui())
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(fs_sm()))
            .text_color(rgb(if active { live().ink } else { live().ink_soft }))
            .when(active, |d| d.bg(rgb(live().card_inner)))
            .hover(move |s| {
                if active {
                    s
                } else {
                    s.bg(rgb(live().card_inner)).text_color(rgb(live().ink))
                }
            })
            .child(Icon::new(icon).size(px(16.0)).text_color(rgb(if active {
                live().signal
            } else {
                live().muted
            })))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| this.go_to(tab, cx)))
    }

    /// The sidebar: brand, the nav rows, the activity card, and a draggable
    /// right edge.
    pub(super) fn render_sidebar(&self, cx: &mut Context<Self>) -> Div {
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(self.pane_width(Pane::Sidebar)))
            .h_full()
            .bg(rgb(live().card))
            .border_r_1()
            .border_color(rgb(live().hairline))
            .pt(px(18.0))
            .pb(px(12.0))
            .px(px(12.0))
            .on_drag_move(cx.listener(|this, event: &DragMoveEvent<PaneDrag>, _, cx| {
                this.resize_pane(Pane::Sidebar, event, cx)
            }))
            // Brand. Inset to sit on the nav icons below it.
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .px(px(10.0))
                    .pb(px(20.0))
                    .child(brand_lockup()),
            )
            // Navigation
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(self.nav_item("nav-home", IconName::House, "Home", ActiveTab::Home, cx))
                    .child(self.nav_item(
                        "nav-inventory",
                        IconName::Package,
                        "Inventory",
                        ActiveTab::Inventory,
                        cx,
                    ))
                    .child(self.nav_item(
                        "nav-settings",
                        IconName::Settings,
                        "Settings",
                        ActiveTab::Shield,
                        cx,
                    )),
            )
            .child(div().flex_1())
            .child(self.activity_card(cx))
            .child(
                div()
                    .px(px(10.0))
                    .pt(px(6.0))
                    .font_family(FONT_MONO)
                    .text_size(px(fs_xs()))
                    .text_color(rgb(live().muted))
                    .child(crate::update_check::display_version()),
            )
            .child(
                pane_edge("sidebar-edge", Pane::Sidebar).on_double_click(
                    cx.listener(|this, _, _, cx| this.reset_pane(Pane::Sidebar, cx)),
                ),
            )
    }
}
