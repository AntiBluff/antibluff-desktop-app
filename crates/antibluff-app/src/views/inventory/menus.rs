//! Column headers and their popover filter menus.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::input::InputState;
use gpui_kit::component::popover::Popover;
use gpui_kit::{
    Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, div, prelude::FluentBuilder as _, px,
    rgb,
};

use crate::views::ui::{Button, FONT_MONO, fs_xs, live};

use super::super::AntiBluffMainWindow;
use super::layout::{
    HEADER_H, InventoryColumns, MARK_W, MENU_STATUS_W, action_slot, inventory_line, package_slot,
    scanned_slot, status_slot,
};
use super::location_menu::location_header;
use super::menu_parts::{HeaderFilter, menu_option, menu_surface, on_menu_pick};
use super::model::{InventorySort, InventoryStatusFilter, STATUS_FILTERS};

impl AntiBluffMainWindow {
    /// Column titles. Package and Last scanned sort. Location and Status open a menu.
    /// The header stays up when the body is empty, so a filter can still be changed.
    pub(super) fn render_inventory_header(
        &self,
        cols: InventoryColumns,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // Only called from `render_inventory`, which ensures the cache first.
        let cache = self
            .inventory_cache
            .as_ref()
            .expect("render_inventory ensured the cache");
        let status_counts = cache.status_counts;
        let location_all_count = cache.location_all_count;
        let locations = cache.locations.clone();
        let sort = self.inventory_sort;
        let location_active = self.inventory_location.is_some();
        let status_active = self.inventory_status != InventoryStatusFilter::All;
        let selected_status = self.inventory_status;
        let selected_location = self.inventory_location.clone();
        let location_input: Entity<InputState> = self.location_query_input.clone();
        let view = cx.entity().downgrade();

        inventory_line(cols)
            .flex_shrink_0()
            .h(px(HEADER_H))
            .child(package_header(cols, sort, cx))
            .child(location_header(
                view.clone(),
                location_active,
                selected_location,
                locations,
                location_all_count,
                location_input,
            ))
            .child(status_header(
                cols,
                view,
                status_active,
                selected_status,
                status_counts,
            ))
            .when(cols.show_scanned, |line| {
                line.child(scanned_header(cols, sort, cx))
            })
            .child(clear_header(cols, self.inventory_filters_on(), cx))
    }

    /// True while a status or location filter narrows the table.
    fn inventory_filters_on(&self) -> bool {
        self.inventory_status != InventoryStatusFilter::All || self.inventory_location.is_some()
    }
}

/// Clickable sort label used by sortable column headers (PACKAGE, LAST SCANNED).
/// Shows the active direction chevron in the accent hue, or a muted bidirectional
/// affordance when another column owns the sort.
fn sort_header_button(
    id: &'static str,
    label: &'static str,
    active_desc: Option<bool>,
    on_toggle: impl Fn(InventorySort) -> InventorySort + 'static,
    cx: &mut Context<AntiBluffMainWindow>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let active = active_desc.is_some();
    let icon = match active_desc {
        Some(true) => IconName::ChevronDown,
        Some(false) => IconName::ChevronUp,
        None => IconName::ArrowUpDown,
    };
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.0))
        .cursor_pointer()
        .font_family(FONT_MONO)
        .text_size(px(fs_xs()))
        .whitespace_nowrap()
        .text_color(rgb(if active { live().ink } else { live().muted }))
        .hover(|el| el.text_color(rgb(if active { live().signal } else { live().ink })))
        .child(label)
        .child(Icon::new(icon).size(px(12.0)).text_color(rgb(if active {
            live().signal
        } else {
            live().faint
        })))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.inventory_sort = on_toggle(this.inventory_sort);
            this.inventory_page = 0;
            this.reset_inventory_scroll();
            this.persist_view();
            cx.notify();
        }))
}

/// The PACKAGE column header; a click switches to or toggles the name sort.
pub(super) fn package_header(
    cols: InventoryColumns,
    sort: InventorySort,
    cx: &mut Context<AntiBluffMainWindow>,
) -> gpui_kit::Div {
    let active_desc = match sort {
        InventorySort::NameAsc => Some(false),
        InventorySort::NameDesc => Some(true),
        InventorySort::ScannedDesc | InventorySort::ScannedAsc => None,
    };
    package_slot()
        .when(cols.header_mark_inset, |slot| {
            slot.child(div().w(px(MARK_W)).flex_shrink_0())
        })
        .child(sort_header_button(
            "inv-sort-package",
            "PACKAGE",
            active_desc,
            InventorySort::toggle_name,
            cx,
        ))
}

/// The LAST SCANNED column header; a click switches to or toggles last-scanned sort.
pub(super) fn scanned_header(
    cols: InventoryColumns,
    sort: InventorySort,
    cx: &mut Context<AntiBluffMainWindow>,
) -> gpui_kit::Div {
    let active_desc = match sort {
        InventorySort::ScannedDesc => Some(true),
        InventorySort::ScannedAsc => Some(false),
        InventorySort::NameAsc | InventorySort::NameDesc => None,
    };
    scanned_slot(cols).child(sort_header_button(
        "inv-sort-scanned",
        "LAST SCANNED",
        active_desc,
        InventorySort::toggle_scanned,
        cx,
    ))
}

/// The Status column header, opening the status filter popover.
pub(super) fn status_header(
    cols: InventoryColumns,
    view: WeakEntity<AntiBluffMainWindow>,
    active: bool,
    selected: InventoryStatusFilter,
    counts: [usize; STATUS_FILTERS.len()],
) -> gpui_kit::Div {
    status_slot(cols).child(
        Popover::new("inv-status-menu")
            .appearance(false)
            .overlay_closable(true)
            .trigger(HeaderFilter::new("Status", active))
            .content(move |_, _, pop_cx| {
                let popover = pop_cx.entity().downgrade();
                menu_surface(MENU_STATUS_W).children(STATUS_FILTERS.iter().enumerate().map(
                    |(index, (label, status))| {
                        let status = *status;
                        menu_option(
                            ("inv-status", index),
                            *label,
                            counts[index],
                            selected == status,
                            true,
                            status.dot_color(),
                        )
                        .on_click(on_menu_pick(
                            view.clone(),
                            popover.clone(),
                            move |this, _, cx| this.apply_inventory_status(status, cx),
                        ))
                    },
                ))
            }),
    )
}

/// The Clear button, shown in the action slot while any filter narrows the table.
pub(super) fn clear_header(
    cols: InventoryColumns,
    filters_on: bool,
    cx: &mut Context<AntiBluffMainWindow>,
) -> gpui_kit::Div {
    action_slot(cols).when(filters_on, |slot| {
        slot.child(
            Button::new("inv-clear-filters")
                .label("Clear")
                .icon(Icon::new(IconName::X))
                .tooltip("Clear filters")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.clear_inventory_filters(window, cx);
                })),
        )
    })
}
