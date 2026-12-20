//! Visible row rendering for the virtualized inventory table.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    AnimationExt as _, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SpringAnimation, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::state::spawn_remote_scan;
use crate::views::ui::{Button, fs_md, fs_sm, divider, kind_mark_icon, live, status_chip};

use super::layout::{
    InventoryColumns, ROW_H, ROW_WASH, action_slot, inventory_line, location_slot, package_slot,
    scanned_slot, status_slot,
};
use super::model::InventoryRowVm;

impl super::super::AntiBluffMainWindow {
    /// Builds only the rows the list's visible window asks for, from the cached page.
    pub(super) fn render_inventory_visible_rows(
        &mut self,
        visible_range: Range<usize>,
        cols: InventoryColumns,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(cache) = self.inventory_cache.as_ref() else {
            return Vec::new();
        };
        let end = visible_range.end.min(cache.rows.len());
        let start = visible_range.start.min(end);
        let slice = &cache.rows[start..end];
        let mut out = Vec::with_capacity(slice.len());
        let hovered_index = self.inventory_hovered;
        for (offset, row_vm) in slice.iter().enumerate() {
            let first_on_page = start + offset == 0;
            out.push(
                Self::render_inventory_item(
                    row_vm,
                    cols,
                    first_on_page,
                    hovered_index == Some(row_vm.index),
                    cx,
                )
                .into_any_element(),
            );
        }
        out
    }

    /// Renders one package row; a row with findings opens the finding window on click.
    fn render_inventory_item(
        item: &InventoryRowVm,
        cols: InventoryColumns,
        first_on_page: bool,
        hovered: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let index = item.index;
        let target_to_scan = item.scan_target.clone();
        let spec_for_open = item.scan_spec.clone();
        let has_findings = item.has_findings;
        let location_tip = item.location_tip.clone();
        let last_scanned_tip = item.last_scanned_tip.clone();

        div()
            .w_full()
            .h(px(ROW_H))
            .flex()
            .flex_col()
            .when(!first_on_page, |d| d.child(divider()))
            .child(
                div()
                    .id(("inv-row", index))
                    .relative()
                    .flex_1()
                    .w_full()
                    .min_h_0()
                    .on_hover(cx.listener(move |this, is_hovered, _, cx| {
                        let next = if *is_hovered { Some(index) } else { None };
                        let changed = if *is_hovered {
                            this.inventory_hovered != Some(index)
                        } else {
                            this.inventory_hovered == Some(index)
                        };
                        if changed {
                            this.inventory_hovered = next;
                            cx.notify();
                        }
                    }))
                    .when(has_findings, |row| {
                        row.cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_inventory_finding(spec_for_open.as_ref(), cx);
                            }))
                    })
                    .child(row_wash(index, hovered))
                    .child(
                        inventory_line(cols)
                            .flex_1()
                            .h_full()
                            .child(
                                package_slot()
                                    .h_full()
                                    .child(kind_mark_icon(
                                        item.kind,
                                        item.scan_phase,
                                        ("inv-mark", index),
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_baseline()
                                            .gap(px(8.0))
                                            .min_w_0()
                                            .flex_1()
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .truncate()
                                                    .text_size(px(fs_md()))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(live().ink))
                                                    .child(item.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .text_size(px(fs_sm()))
                                                    .text_color(rgb(live().muted))
                                                    .child(item.version.clone()),
                                            ),
                                    ),
                            )
                            .child(
                                location_slot().child(
                                    div()
                                        .id(("inv-where", index))
                                        .truncate()
                                        .min_w_0()
                                        .text_size(px(fs_sm()))
                                        .text_color(rgb(live().muted))
                                        .child(item.subline.clone())
                                        .when(!location_tip.is_empty(), |line| {
                                            line.tooltip(move |window, cx| {
                                                Tooltip::new(location_tip.clone()).build(window, cx)
                                            })
                                        }),
                                ),
                            )
                            .child(
                                status_slot(cols)
                                    .child(status_chip(item.verdict_color, item.verdict_label))
                                    .when(item.known_cve && cols.status_w >= 200.0, |slot| {
                                        slot.child(status_chip(live().red, "Known CVE"))
                                    }),
                            )
                            .when(cols.show_scanned, |line| {
                                line.child(
                                    scanned_slot(cols).child(
                                        div()
                                            .id(("inv-scanned", index))
                                            .truncate()
                                            .min_w_0()
                                            .text_size(px(fs_sm()))
                                            .text_color(rgb(if item.last_scanned_muted {
                                                live().faint
                                            } else {
                                                live().muted
                                            }))
                                            .child(item.last_scanned.clone())
                                            .when(!last_scanned_tip.is_empty(), |cell| {
                                                cell.tooltip(move |window, cx| {
                                                    Tooltip::new(last_scanned_tip.clone())
                                                        .build(window, cx)
                                                })
                                            }),
                                    ),
                                )
                            })
                            .child(
                                action_slot(cols).child(
                                    Button::new(("scan-item", index))
                                        .ghost()
                                        .label("Scan")
                                        .icon(Icon::new(IconName::FileScan))
                                        .tooltip("Scan this copy on your Mac, even while another scan is in progress")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            // The row behind this button opens the finding window.
                                            cx.stop_propagation();
                                            spawn_remote_scan(
                                                this.state.clone(),
                                                vec![target_to_scan.to_string()],
                                                "detected_item".to_string(),
                                            );
                                            cx.notify();
                                        })),
                                ),
                            ),
                    ),
            )
    }
}

/// Full-row wash. Opacity follows the pointer so the list repaints on hover,
/// not on the next click, and the change eases instead of snapping.
fn row_wash(index: usize, hovered: bool) -> impl IntoElement {
    div()
        .absolute()
        .inset_0()
        .bg(rgb(live().card_inner))
        .with_spring(
            ("inv-row-wash", index),
            SpringAnimation::new(ROW_WASH)
                .to(if hovered { 1.0 } else { 0.0 })
                .from(0.0)
                .with_epsilon(0.02),
            |wash, t| wash.opacity(t.clamp(0.0, 1.0)),
        )
}
