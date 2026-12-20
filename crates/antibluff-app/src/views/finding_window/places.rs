//! The "Installed at" line: one install count with a popover that lists every
//! place the package is installed.

use std::collections::HashSet;

use gpui_kit::assets::IconName;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Selectable, Sizable as _};
use gpui_kit::{
    App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::views::ui::{CHIP_RADIUS, fs_sm, fs_xs, ROW_RADIUS, install_place, live, shorten_path};

use antibluff_ipc::DiscoveredItem;

use super::vm::ReviewLocation;

/// One line under the package name. Every copy of the same package is one
/// install count; the paths open from that line instead of stacking in the header.
pub(super) fn installed_at_list(
    scan_spec: &str,
    locations: &[ReviewLocation],
) -> gpui_kit::AnyElement {
    let summary = places_summary(locations);
    let single = locations.len() <= 1;
    let path = if single {
        locations.first().map(|loc| loc.path.clone())
    } else {
        None
    };
    let label = if single {
        div()
            .id("finding-place")
            .truncate()
            .min_w_0()
            .text_size(px(fs_sm()))
            .text_color(rgb(live().muted))
            .child(summary)
            .when_some(path, |line, path| {
                line.tooltip(move |window, cx| Tooltip::new(path.clone()).build(window, cx))
            })
            .into_any_element()
    } else {
        places_menu(scan_spec, summary, locations).into_any_element()
    };

    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .min_w_0()
        .child(label)
        .into_any_element()
}

/// The item's install locations with duplicate paths dropped; with none
/// reported, the primary location stands in as the only one.
pub(super) fn unique_review_locations(item: &DiscoveredItem) -> Vec<ReviewLocation> {
    if item.locations.is_empty() {
        return vec![ReviewLocation {
            path: item.location_path.clone(),
            source_label: item.source_label.clone(),
        }];
    }
    let mut seen = HashSet::new();
    item.locations
        .iter()
        .filter(|loc| seen.insert(loc.path.clone()))
        .map(ReviewLocation::from_location)
        .collect()
}

/// The header line: one install's place name, or `N installs` for several.
pub(super) fn places_summary(locations: &[ReviewLocation]) -> String {
    let n = locations.len();
    if n <= 1 {
        return locations
            .first()
            .map(|loc| install_place(&loc.source_label, &loc.path))
            .unwrap_or_default();
    }
    format!("{n} installs")
}

/// One popover row: the display label plus the full path for the tooltip.
#[derive(Clone)]
struct PlaceLine {
    label: SharedString,
    path: SharedString,
}

/// The popover listing every install, one row per location, keyed by scan spec.
fn places_menu(scan_spec: &str, summary: String, locations: &[ReviewLocation]) -> impl IntoElement {
    let rows: Vec<PlaceLine> = locations
        .iter()
        .map(|loc| PlaceLine {
            label: SharedString::from(install_place(&loc.source_label, &loc.path)),
            path: SharedString::from(loc.path.clone()),
        })
        .collect();
    Popover::new(SharedString::from(format!("places-{scan_spec}")))
        .appearance(false)
        .trigger(PlacesTrigger::new(summary))
        .content(move |_, _, _| {
            let rows = rows.clone();
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .w(px(420.0))
                .max_h(px(300.0))
                .p(px(4.0))
                .rounded(px(ROW_RADIUS))
                .bg(rgb(live().card_inner))
                .border_1()
                .border_color(rgb(live().outline))
                .overflow_y_scrollbar()
                .children(rows.iter().enumerate().map(|(index, row)| {
                    let path = row.path.clone();
                    let short = shorten_path(&row.path, 3);
                    div()
                        .id(("finding-place-row", index))
                        .w_full()
                        .h(px(40.0))
                        .px(px(8.0))
                        .rounded(px(CHIP_RADIUS))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.0))
                        .min_w_0()
                        .hover(|line| line.bg(rgb(live().card_hover)))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(1.0))
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(fs_sm()))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(live().ink))
                                        .child(row.label.clone()),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(fs_xs()))
                                        .text_color(rgb(live().faint))
                                        .child(short),
                                ),
                        )
                        .tooltip(move |window, cx| Tooltip::new(path.clone()).build(window, cx))
                }))
        })
}

/// The popover trigger: the summary line and a chevron, ink-colored while open.
#[derive(IntoElement)]
struct PlacesTrigger {
    label: SharedString,
    open: bool,
}

impl PlacesTrigger {
    /// A trigger showing `label`, closed to start.
    fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            open: false,
        }
    }
}

impl Selectable for PlacesTrigger {
    /// The popover's select protocol maps onto the open state.
    fn selected(self, selected: bool) -> Self {
        self.open(selected)
    }

    /// Whether the popover is open.
    fn is_selected(&self) -> bool {
        self.open
    }

    /// Set the open flag.
    fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Whether the popover is open.
    fn is_open(&self) -> bool {
        self.open
    }
}

impl RenderOnce for PlacesTrigger {
    /// The trigger row: summary text and a chevron, ink while the popover is open.
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .min_w_0()
            .cursor_pointer()
            .text_size(px(fs_sm()))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(if self.open { live().ink } else { live().muted }))
            .hover(|row| row.text_color(rgb(live().ink)))
            .child(div().truncate().min_w_0().child(self.label))
            .child(
                Icon::new(IconName::ChevronsUpDown)
                    .xsmall()
                    .text_color(rgb(live().faint)),
            )
    }
}
