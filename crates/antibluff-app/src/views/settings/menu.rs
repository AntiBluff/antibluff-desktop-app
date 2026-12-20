//! Models popover menu panel: reload row, status message, and scrollable list.

use super::super::{AntiBluffMainWindow, ui::*};
use super::catalog::{ModelSlot, fetch_key, start_model_fetch};
use super::trigger::pick_model;
use crate::state::SharedAppState;
use gpui_kit::component::popover::PopoverState;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    AnyElement, Div, FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _,
    Stateful, StatefulInteractiveElement as _, Styled as _, WeakEntity, div,
    prelude::FluentBuilder as _, px, rgb,
};

/// Width of one model dropdown's panel.
const MODELS_MENU_W: f32 = 360.0;
/// How many model rows show before the list starts scrolling.
const MODELS_MENU_MAX_ROWS: usize = 8;

/// Everything one models menu render needs: what the catalog holds, the
/// endpoint it belongs to, and the entities a pick talks back to.
pub(super) struct ModelsMenuContext {
    pub(super) slot: ModelSlot,
    pub(super) ids: Vec<String>,
    pub(super) status: Option<String>,
    /// The Jev form's protocol — "" for the generative auditor, which speaks
    /// chat completions everywhere.
    pub(super) protocol: String,
    pub(super) url: String,
    pub(super) key: Option<String>,
    pub(super) current: String,
    pub(super) state: SharedAppState,
    pub(super) view: WeakEntity<AntiBluffMainWindow>,
    pub(super) popover: WeakEntity<PopoverState>,
}

/// The Models popover body: a reload row when the endpoint is askable, then
/// the list, or the one-line status that explains why there is none. A pick
/// writes the model into the form and dismisses the popover.
pub(super) fn models_menu(ctx: ModelsMenuContext) -> Div {
    let ModelsMenuContext {
        slot,
        ids,
        status,
        protocol,
        url,
        key,
        current,
        state,
        view,
        popover,
    } = ctx;
    let askable = fetch_key(&url, &key).is_some();
    let mut surface = models_menu_surface().when(askable, |panel| {
        panel.child(reload_row(
            slot,
            &protocol,
            &state,
            &url,
            &key,
            view.clone(),
        ))
    });
    if let Some(status) = &status {
        surface = surface.child(models_status_row(status));
    }
    if !ids.is_empty() {
        let rows: Vec<AnyElement> = ids
            .iter()
            .enumerate()
            .map(|(index, model)| {
                model_option(
                    slot,
                    index,
                    model.clone(),
                    model == &current,
                    view.clone(),
                    popover.clone(),
                )
                .into_any_element()
            })
            .collect();
        surface = surface.child(models_list(slot, rows));
    } else if status.is_none() && !askable {
        surface = surface.child(models_status_row(
            "Enter the API key first — a localhost endpoint needs none.",
        ));
    }
    surface
}

/// The rounded panel the model list sits in, the same shape the inventory
/// filter menus use.
fn models_menu_surface() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .w(px(MODELS_MENU_W))
        .p(px(4.0))
        .rounded(px(ROW_RADIUS))
        .bg(rgb(live().card_inner))
        .border_1()
        .border_color(rgb(live().outline))
}

/// One quiet line of explanation inside the models menu: loading, a fetch
/// error, or what a list needs before it can load.
fn models_status_row(text: &str) -> Div {
    div()
        .px(px(8.0))
        .py(px(8.0))
        .text_size(px(fs_xs()))
        .text_color(rgb(live().muted))
        .whitespace_normal()
        .child(text.to_string())
}

/// The row that refetches the list: forgets what the current list was
/// fetched for, then starts a fetch if none is in flight.
fn reload_row(
    slot: ModelSlot,
    protocol: &str,
    state: &SharedAppState,
    url: &str,
    key: &Option<String>,
    view: WeakEntity<AntiBluffMainWindow>,
) -> Stateful<Div> {
    let state = state.clone();
    let protocol = protocol.to_string();
    let url = url.to_string();
    let key = key.clone();
    div()
        .id(slot.reload_id())
        .w_full()
        .h(px(30.0))
        .px(px(8.0))
        .rounded(px(CHIP_RADIUS))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .hover(|row| row.bg(rgb(live().card_hover)))
        .child(Icon::new(IconName::RefreshCw).small())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(fs_sm()))
                .text_color(rgb(live().ink_soft))
                .child("Reload list"),
        )
        .on_click(move |_, _, cx| {
            let Some(view) = view.upgrade() else { return };
            view.update(cx, |_, cx| {
                if let Ok(mut guard) = state.lock() {
                    let catalog = slot.catalog(&mut guard);
                    start_model_fetch(catalog, &state, slot, &protocol, &url, &key, true);
                }
                cx.notify();
            });
        })
}

/// The model rows, scrolling past [`MODELS_MENU_MAX_ROWS`]. The scrollable
/// variant is a different element type, so both shapes return as
/// `AnyElement`.
fn models_list(slot: ModelSlot, rows: Vec<AnyElement>) -> AnyElement {
    let list = div()
        .id(slot.scroll_id())
        .w_full()
        .flex()
        .flex_col()
        .gap(px(2.0));
    if rows.len() > MODELS_MENU_MAX_ROWS {
        list.max_h(px(320.0))
            .overflow_y_scrollbar()
            .children(rows)
            .into_any_element()
    } else {
        list.children(rows).into_any_element()
    }
}

/// One model row: the id, a check mark when it is the form's current value.
fn model_option(
    slot: ModelSlot,
    index: usize,
    model: String,
    selected: bool,
    view: WeakEntity<AntiBluffMainWindow>,
    popover: WeakEntity<PopoverState>,
) -> Stateful<Div> {
    div()
        .id((slot.row_id(), index))
        .w_full()
        .h(px(30.0))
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
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(fs_sm()))
                .font_weight(if selected {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(rgb(if selected {
                    live().ink
                } else {
                    live().ink_soft
                }))
                .child(model.clone()),
        )
        .when(selected, |row| {
            row.child(Icon::new(IconName::Check).small())
        })
        .on_click(pick_model(view, popover, slot, model))
}
