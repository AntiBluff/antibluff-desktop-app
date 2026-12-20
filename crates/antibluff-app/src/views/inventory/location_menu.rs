//! The Location column header and its searchable folder-filter popover.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::popover::{Popover, PopoverState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    AnyElement, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _,
    WeakEntity, div, prelude::FluentBuilder as _, px, rgb,
};

use crate::views::ui::{CHIP_RADIUS, fs_sm, fs_xs, live};

use super::super::AntiBluffMainWindow;
use super::filters::matching_locations;
use super::layout::{LOCATION_MENU_H, MENU_LOCATION_W, location_slot};
use super::menu_parts::{HeaderFilter, menu_check, menu_count, menu_surface, on_menu_pick};
use super::model::InventoryLocationVm;

/// The Location column header, opening the folder popover with its search box.
pub(super) fn location_header(
    view: WeakEntity<AntiBluffMainWindow>,
    active: bool,
    selected: Option<String>,
    locations: Vec<InventoryLocationVm>,
    all_count: usize,
    input: Entity<InputState>,
) -> gpui_kit::Div {
    location_slot().child(
        Popover::new("inv-location-menu")
            .appearance(false)
            .overlay_closable(true)
            .trigger(HeaderFilter::new("Location", active))
            .content(move |_, _, pop_cx| {
                let popover = pop_cx.entity().downgrade();
                let query = input.read(pop_cx).value().to_string();
                let shown = matching_locations(&locations, &query);
                let all_selected = selected.is_none();
                let all_row = location_option(
                    "inv-loc-all",
                    "All locations".into(),
                    SharedString::from(""),
                    all_count,
                    all_selected,
                )
                .on_click(on_menu_pick(
                    view.clone(),
                    popover.clone(),
                    |this, _, cx| {
                        this.apply_inventory_location(None, cx);
                    },
                ));
                let folder_rows =
                    location_folder_rows(&shown, selected.as_deref(), &view, &popover);
                menu_surface(MENU_LOCATION_W)
                    .child(
                        div()
                            .w_full()
                            .px(px(2.0))
                            .pt(px(2.0))
                            .pb(px(4.0))
                            // Every input draws at the same height, so the
                            // menu's search field matches the forms.
                            .child(Input::new(&input).cleanable(true)),
                    )
                    .child(all_row)
                    .child(location_folder_list(&query, folder_rows))
            }),
    )
}

/// One folder-menu row, with a second line for the subtitle when present.
fn location_option(
    id: impl Into<ElementId>,
    label: SharedString,
    subtitle: SharedString,
    count: usize,
    selected: bool,
) -> Stateful<gpui_kit::Div> {
    let two_lines = !subtitle.is_empty();
    div()
        .id(id)
        .w_full()
        .h(px(if two_lines { 44.0 } else { 32.0 }))
        .px(px(8.0))
        .rounded(px(CHIP_RADIUS))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .hover(|row| row.bg(rgb(live().card_hover)))
        .child(
            div()
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(1.0))
                .min_w_0()
                .flex_1()
                .child(
                    div()
                        .truncate()
                        .min_w_0()
                        .text_size(px(fs_sm()))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(if selected {
                            live().ink
                        } else {
                            live().ink_soft
                        }))
                        .child(label),
                )
                .when(two_lines, |col| {
                    col.child(
                        div()
                            .truncate()
                            .min_w_0()
                            .text_size(px(fs_xs()))
                            .text_color(rgb(live().faint))
                            .child(subtitle),
                    )
                }),
        )
        .child(menu_count(count))
        .child(menu_check(selected))
}

/// The clickable folder rows for the location menu, each applying its key on
/// pick and carrying a tooltip when it has one.
fn location_folder_rows(
    shown: &[InventoryLocationVm],
    selected: Option<&str>,
    view: &WeakEntity<AntiBluffMainWindow>,
    popover: &WeakEntity<PopoverState>,
) -> Vec<AnyElement> {
    shown
        .iter()
        .enumerate()
        .map(|(index, loc)| {
            let key = loc.key.clone();
            let tip = loc.tip.clone();
            let row = location_option(
                ("inv-loc", index),
                SharedString::from(loc.label.clone()),
                SharedString::from(loc.subtitle.clone()),
                loc.count,
                selected == Some(loc.key.as_str()),
            )
            .on_click(on_menu_pick(
                view.clone(),
                popover.clone(),
                move |this, _, cx| this.apply_inventory_location(Some(key.clone()), cx),
            ));
            if tip.is_empty() {
                row.into_any_element()
            } else {
                row.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    .into_any_element()
            }
        })
        .collect()
}

/// Wraps the folder rows, scrolling them past six and showing the no-match line
/// when a search finds nothing.
fn location_folder_list(query: &str, rows: Vec<AnyElement>) -> AnyElement {
    if rows.is_empty() && !query.trim().is_empty() {
        return div()
            .px(px(8.0))
            .py(px(8.0))
            .text_size(px(fs_xs()))
            .text_color(rgb(live().faint))
            .child("No folder matches")
            .into_any_element();
    }
    let scroll = rows.len() > 6;
    let list = div()
        .id("inv-loc-scroll")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(2.0));
    if scroll {
        list.max_h(px(LOCATION_MENU_H))
            .overflow_y_scrollbar()
            .children(rows)
            .into_any_element()
    } else {
        list.children(rows).into_any_element()
    }
}
