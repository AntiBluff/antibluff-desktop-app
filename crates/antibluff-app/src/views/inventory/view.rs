//! The inventory page shell: layout framing, column header row, virtualized
//! list container, pager, and finding-window opener.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::base::{InteractiveElementExt as _, ScrollBounce};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::{
    Context, DragMoveEvent, ElementId, InteractiveElement as _, IntoElement, ListSizingBehavior,
    ParentElement as _, SharedString, Styled as _, div, prelude::FluentBuilder as _, px,
    uniform_list,
};

use crate::views::shield::SettingsSection;
use crate::views::ui::{
    Button, CARD_PAD, Pane, PaneDrag, card_flush, divider, empty_state, pane_edge,
};
use crate::views::{ActiveTab, PagerFacts};

use super::super::finding_window::open_block_window;
use super::actions::set_inventory_page;
use super::layout::InventoryColumns;

impl super::super::AntiBluffMainWindow {
    /// Scrolls the inventory list back to the top.
    pub(crate) fn reset_inventory_scroll(&self) {
        self.inventory_scroll_handle
            .0
            .borrow()
            .base_handle
            .set_offset(gpui_kit::Point::default());
    }

    /// Renders the Inventory tab: header actions, source rail, filter header, and
    /// the paged row list.
    pub(crate) fn render_inventory(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_inventory_cache();
        // `ensure_inventory_cache` above always leaves a cache in place; a `None` here
        // would be a bug in that method, not a condition to handle.
        let cache = self
            .inventory_cache
            .as_ref()
            .expect("ensure_inventory_cache populated the cache");
        let subtitle = cache.subtitle.clone();
        let scan_label = cache.scan_label.clone();
        let scanning = cache.scanning;
        let filtered_count = cache.filtered_count;
        let selected_source_loading = cache.selected_source_loading;
        let all_sources_disabled = cache.source_enabled.iter().all(|&on| !on);
        let window = cache.window;
        let row_count = cache.rows.len();
        let filter_key = SharedString::from(format!(
            "{}:{}:{}:{}",
            self.discovery_filter.ecosystem_name(),
            self.inventory_status.as_key(),
            self.inventory_location.as_deref().unwrap_or("all"),
            self.inventory_sort.as_key(),
        ));
        let cols = InventoryColumns::for_width(self.rail_content_width(Pane::InventoryRail));

        card_flush()
            .flex_1()
            .min_h_0()
            .h_full()
            .child(self.render_inventory_toolbar(
                subtitle,
                scan_label,
                scanning,
                filtered_count,
                cx,
            ))
            .child(divider())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .h_full()
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_shrink_0()
                            .w(px(self.pane_width(Pane::InventoryRail)))
                            .h_full()
                            .min_h_0()
                            .on_drag_move(cx.listener(
                                |this, event: &DragMoveEvent<PaneDrag>, _, cx| {
                                    this.resize_pane(Pane::InventoryRail, event, cx)
                                },
                            ))
                            .child(self.render_source_rail(cx))
                            .child(
                                pane_edge("inv-sources-edge", Pane::InventoryRail).on_double_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.reset_pane(Pane::InventoryRail, cx)
                                    }),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .h_full()
                            .child(self.render_inventory_header(cols, cx))
                            .child(divider())
                            .child(if all_sources_disabled {
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(10.0))
                                    .child(empty_state(
                                        IconName::Package,
                                        "No inventory sources are tracked.",
                                    ))
                                    .child(
                                        Button::new("inv-open-settings")
                                            .label("Choose sources in Settings")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.settings_section = SettingsSection::Inventory;
                                                this.go_to(ActiveTab::Shield, cx);
                                            })),
                                    )
                                    .into_any_element()
                            } else if row_count == 0 {
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(empty_state(
                                        IconName::Package,
                                        if selected_source_loading {
                                            "Finding this source…"
                                        } else {
                                            "Nothing matches these filters."
                                        },
                                    ))
                                    .into_any_element()
                            } else {
                                div()
                                    .relative()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .flex()
                                    .flex_col()
                                    .overflow_hidden()
                                    .child(ScrollBounce::new(
                                        (
                                            ElementId::from(("inv-bounce", self.inventory_page)),
                                            filter_key.clone(),
                                        ),
                                        &self.inventory_scroll_handle,
                                        uniform_list(
                                            (
                                                ElementId::from(("inv-list", self.inventory_page)),
                                                filter_key,
                                            ),
                                            row_count,
                                            cx.processor(
                                                move |this, visible_range: Range<usize>, _, cx| {
                                                    this.render_inventory_visible_rows(
                                                        visible_range,
                                                        cols,
                                                        cx,
                                                    )
                                                },
                                            ),
                                        )
                                        .flex_1()
                                        .size_full()
                                        .with_sizing_behavior(ListSizingBehavior::Auto)
                                        .track_scroll(&self.inventory_scroll_handle),
                                    ))
                                    .vertical_scrollbar(&self.inventory_scroll_handle)
                                    .into_any_element()
                            })
                            .when(window.page_count > 1, |d| {
                                d.child(divider()).child(
                                    div().flex_shrink_0().px(px(CARD_PAD)).py(px(10.0)).child(
                                        self.list_pager(
                                            PagerFacts {
                                                id_base: "inv-page",
                                                page: window.page,
                                                page_count: window.page_count,
                                                range_start: window.start,
                                                range_end: window.start + row_count,
                                                total: filtered_count,
                                            },
                                            cx,
                                            set_inventory_page,
                                        ),
                                    ),
                                )
                            }),
                    ),
            )
    }

    /// Opens the finding window for the discovered item matching a scan spec.
    pub(super) fn open_inventory_finding(&mut self, scan_spec: &str, cx: &mut Context<Self>) {
        let found = self.state.lock().ok().and_then(|guard| {
            guard
                .discovered_items
                .iter()
                .find(|item| item.scan_spec == scan_spec)
                .cloned()
        });
        if let Some(item) = found {
            open_block_window(self.state.clone(), item, cx);
            cx.notify();
        }
    }
}
