//! Filter and paging actions applied when a menu option or the pager is used.

use gpui_kit::{Context, Window};

use antibluff_ipc::DiscoveredKind;

use super::model::InventoryStatusFilter;

impl super::super::AntiBluffMainWindow {
    /// Switches to one source, clearing the location filter (folders are
    /// source-specific), then loads that source from disk.
    pub(super) fn apply_inventory_source(
        &mut self,
        kind: DiscoveredKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.discovery_filter == kind {
            return;
        }
        self.discovery_filter = kind;
        // Folder lists are source-specific; keep a prior project and the page is empty.
        self.inventory_location = None;
        self.clear_location_query(window, cx);
        self.inventory_page = 0;
        self.reset_inventory_scroll();
        self.persist_view();
        crate::state::spawn_load_source(self.state.clone(), kind);
        cx.notify();
    }

    /// Applies a status filter picked in the menu, resetting the page and scroll.
    pub(super) fn apply_inventory_status(
        &mut self,
        status: InventoryStatusFilter,
        cx: &mut Context<Self>,
    ) {
        if self.inventory_status == status {
            return;
        }
        self.inventory_status = status;
        self.inventory_page = 0;
        self.reset_inventory_scroll();
        self.persist_view();
        cx.notify();
    }

    /// Applies a folder picked in the location menu, resetting the page and scroll.
    pub(super) fn apply_inventory_location(
        &mut self,
        location: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.inventory_location == location {
            return;
        }
        self.inventory_location = location;
        self.inventory_page = 0;
        self.reset_inventory_scroll();
        self.persist_view();
        cx.notify();
    }

    /// Resets status and location to their unfiltered defaults.
    pub(super) fn clear_inventory_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.inventory_status = InventoryStatusFilter::All;
        self.inventory_location = None;
        self.clear_location_query(window, cx);
        self.inventory_page = 0;
        self.reset_inventory_scroll();
        self.persist_view();
        cx.notify();
    }

    /// Empties the location search, in the field and in the input's state.
    pub(super) fn clear_location_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.location_query.clear();
        self.location_query_input
            .update(cx, |input, cx| input.set_value("", window, cx));
    }
}

/// Moves the table to a page, scrolling back to the top.
pub(super) fn set_inventory_page(this: &mut super::super::AntiBluffMainWindow, page: usize) {
    this.inventory_page = page;
    this.reset_inventory_scroll();
    this.persist_view();
}
