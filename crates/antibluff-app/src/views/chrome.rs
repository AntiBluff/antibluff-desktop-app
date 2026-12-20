//! Window chrome helpers: resizable pane widths, list pagers, and scroll tokens.

use gpui_kit::{
    Context, DragMoveEvent, ElementId, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px, rgb,
};

use super::ui::{CONTENT_X, IconName, Pane, PaneDrag, fmt_count, fs_sm, live, muted, page_nav};
use super::{ActiveTab, AntiBluffMainWindow, PagerFacts};

impl AntiBluffMainWindow {
    /// The field holding `pane`'s user-chosen width.
    fn pane_slot(&mut self, pane: Pane) -> &mut f32 {
        match pane {
            Pane::Sidebar => &mut self.sidebar_w,
            Pane::InventoryRail => &mut self.inventory_rail_w,
            Pane::SettingsRail => &mut self.settings_rail_w,
        }
    }

    /// Width of the area `pane` and the content beside it share.
    fn pane_room(&self, pane: Pane) -> f32 {
        match pane {
            Pane::Sidebar => self.viewport_w,
            Pane::InventoryRail | Pane::SettingsRail => self.content_width(),
        }
    }

    /// Width of the main content area inside the window (excluding the sidebar
    /// and page margins).
    pub(crate) fn content_width(&self) -> f32 {
        (self.viewport_w - self.pane_width(Pane::Sidebar) - 2.0 * CONTENT_X).max(0.0)
    }

    /// Width of the content pane beside a section rail (`InventoryRail` or
    /// `SettingsRail`).
    pub(crate) fn rail_content_width(&self, rail: Pane) -> f32 {
        (self.content_width() - self.pane_width(rail)).max(0.0)
    }

    /// Width to draw `pane` at: the user's width, held to what the window has room for.
    pub(crate) fn pane_width(&self, pane: Pane) -> f32 {
        let stored = match pane {
            Pane::Sidebar => self.sidebar_w,
            Pane::InventoryRail => self.inventory_rail_w,
            Pane::SettingsRail => self.settings_rail_w,
        };
        pane.fit(stored, self.pane_room(pane))
    }

    /// Follow a drag of `pane`'s edge. `event.bounds` is the pane itself, so
    /// the pointer's distance from its left side is the new width.
    pub(crate) fn resize_pane(
        &mut self,
        pane: Pane,
        event: &DragMoveEvent<PaneDrag>,
        cx: &mut Context<Self>,
    ) {
        if event.drag(cx).0 != pane {
            return;
        }
        let pointer = f32::from(event.event.position.x - event.bounds.left());
        self.set_pane_width(pane, pointer, cx);
    }

    /// Double-clicking an edge puts its pane back to the default width.
    pub(crate) fn reset_pane(&mut self, pane: Pane, cx: &mut Context<Self>) {
        self.set_pane_width(pane, pane.default_width(), cx);
    }

    /// Stores `pane`'s width, clamped to the room the window has; the poll
    /// loop persists it once the drag ends.
    fn set_pane_width(&mut self, pane: Pane, width: f32, cx: &mut Context<Self>) {
        let width = pane.fit(width.round(), self.pane_room(pane));
        let slot = self.pane_slot(pane);
        if *slot != width {
            *slot = width;
            self.panes_dirty = true;
            cx.notify();
        }
    }

    /// The `N–M of T` counter with prev / page / next buttons under a paged
    /// list; `set_page` applies the chosen page.
    pub(crate) fn list_pager(
        &self,
        facts: PagerFacts,
        cx: &mut Context<Self>,
        set_page: fn(&mut Self, usize),
    ) -> impl IntoElement {
        let PagerFacts {
            id_base,
            page,
            page_count,
            range_start,
            range_end,
            total,
        } = facts;
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .w_full()
            .child(muted(format!(
                "{}–{} of {}",
                fmt_count(range_start + 1),
                fmt_count(range_end),
                fmt_count(total)
            )))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .child({
                        let mut prev = page_nav(
                            (
                                ElementId::from(id_base),
                                SharedString::from(format!("prev-{page}")),
                            ),
                            IconName::ChevronLeft,
                            page > 0,
                        );
                        if page > 0 {
                            let target = page - 1;
                            prev = prev.on_click(cx.listener(move |this, _, _, cx| {
                                set_page(this, target);
                                cx.notify();
                            }));
                        }
                        prev
                    })
                    .child(
                        div()
                            .text_size(px(fs_sm()))
                            .text_color(rgb(live().ink_soft))
                            .child(format!("{} / {}", page + 1, fmt_count(page_count))),
                    )
                    .child({
                        let mut next = page_nav(
                            (
                                ElementId::from(id_base),
                                SharedString::from(format!("next-{page}")),
                            ),
                            IconName::ChevronRight,
                            page + 1 < page_count,
                        );
                        if page + 1 < page_count {
                            let target = page + 1;
                            next = next.on_click(cx.listener(move |this, _, _, cx| {
                                set_page(this, target);
                                cx.notify();
                            }));
                        }
                        next
                    }),
            )
    }

    /// The open page's scroll-identity key; a new key resets its scroll.
    pub(super) fn list_scroll_token(&self) -> String {
        match self.active_tab {
            ActiveTab::Home => "home".to_string(),
            ActiveTab::Inventory => format!("inv-{}", self.inventory_page),
            ActiveTab::Shield => format!("folders-{}", self.folder_page),
        }
    }
}
