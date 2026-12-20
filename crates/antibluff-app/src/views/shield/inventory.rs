//! The Inventory section in Settings: a grid of ecosystem tiles with a
//! top-right selection badge so the user can choose which sources are tracked
//! in Inventory and included in full or scheduled scans.

use crate::discovery::INVENTORY_SOURCES;
use crate::state::{set_all_inventory_sources, set_inventory_source_enabled};
use crate::views::{AntiBluffMainWindow, ui::*};
use antibluff_ipc::DiscoveredKind;
use gpui_kit::component::Icon;
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px, rgb, rgba,
};

/// Minimum pane width for a 4-column tile grid.
const GRID_FOUR_UP_W: f32 = 720.0;
/// Minimum pane width for a 3-column tile grid.
const GRID_THREE_UP_W: f32 = 480.0;

impl AntiBluffMainWindow {
    /// Renders the Settings > Inventory pane: header with active-source chip
    /// and Select all / Clear all buttons, followed by the icon tile grid.
    pub(super) fn render_inventory_sources_pane(&self, cx: &mut Context<Self>) -> Div {
        let cache = self
            .shield_cache
            .as_ref()
            .expect("ensure_shield_cache populated the cache");
        let enabled = cache.source_enabled;
        let counts = cache.source_counts;
        let loaded = cache.source_loaded;
        let loading = cache.source_loading;
        let total = INVENTORY_SOURCES.len();
        let enabled_count = enabled.iter().filter(|&&on| on).count();

        let pane_w = self.rail_content_width(Pane::SettingsRail);
        let cols = if pane_w >= GRID_FOUR_UP_W {
            4
        } else if pane_w >= GRID_THREE_UP_W {
            3
        } else {
            2
        };

        let indices: Vec<usize> = (0..total).collect();
        let mut rows = Vec::new();
        for row_indices in indices.chunks(cols) {
            let mut row = div().flex().flex_row().gap(px(10.0)).w_full();
            for &index in row_indices {
                let (label, kind) = INVENTORY_SOURCES[index];
                row = row.child(self.render_source_tile(
                    index,
                    label,
                    kind,
                    enabled[index],
                    counts[index],
                    loaded[index],
                    loading[index],
                    cx,
                ));
            }
            for _ in row_indices.len()..cols {
                row = row.child(div().flex_1().min_w_0());
            }
            rows.push(row);
        }

        pane_group()
            .child(
                band_header()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .flex_1()
                            .min_w_0()
                            .child(card_title(IconName::Package, "Tracked sources"))
                            .child(status_chip(
                                if enabled_count > 0 {
                                    live().green
                                } else {
                                    live().faint
                                },
                                format!("{enabled_count} of {total} active"),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(BTN_GAP))
                            .flex_shrink_0()
                            .child(
                                Button::new("inv-sources-select-all")
                                    .label("Select all")
                                    .disabled(enabled_count == total)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.set_all_sources_tracked(true, cx);
                                    })),
                            )
                            .child(
                                Button::new("inv-sources-clear-all")
                                    .label("Clear all")
                                    .disabled(enabled_count == 0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.set_all_sources_tracked(false, cx);
                                    })),
                            ),
                    ),
            )
            .child(divider())
            .child(
                div()
                    .px(px(CARD_PAD))
                    .pt(px(14.0))
                    .pb(px(4.0))
                    .child(
                        muted(
                            "Checked ecosystems are discovered, tracked in Inventory, and \
                             included in full and daily scans. Unchecked ecosystems are skipped.",
                        )
                        .whitespace_normal(),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .w_full()
                    .px(px(CARD_PAD))
                    .py(px(14.0))
                    .children(rows),
            )
    }

    /// One bordered ecosystem tile with a top-right selection indicator.
    #[allow(clippy::too_many_arguments)]
    fn render_source_tile(
        &self,
        index: usize,
        name: &'static str,
        kind: DiscoveredKind,
        selected: bool,
        count: usize,
        loaded: bool,
        loading: bool,
        cx: &mut Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        let color = kind_color(kind);
        let (well_bg, well_border, glyph_color) = if selected {
            (
                rgba(with_alpha(color, 0x1f)),
                rgba(with_alpha(color, 0x48)),
                rgb(color),
            )
        } else {
            (
                rgba(with_alpha(color, 0x0e)),
                rgb(live().hairline),
                rgba(with_alpha(color, 0x80)),
            )
        };
        let subline = if !selected {
            "Not tracked".to_string()
        } else if loading {
            "Scanning…".to_string()
        } else if loaded {
            plural(count, "item", "items")
        } else {
            "Tracked".to_string()
        };

        div()
            .id(("settings-inv-source", index))
            .relative()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .px(px(12.0))
            .py(px(16.0))
            .rounded(px(CTRL_RADIUS))
            .border_1()
            .cursor_pointer()
            .bg(rgb(if selected {
                live().card_inner
            } else {
                live().canvas
            }))
            .border_color(rgb(if selected {
                live().signal
            } else {
                live().hairline
            }))
            .hover(move |style| {
                if selected {
                    style
                        .bg(rgb(live().card_hover))
                        .border_color(rgb(live().signal_hover))
                } else {
                    style
                        .bg(rgb(live().card_inner))
                        .border_color(rgb(live().outline))
                }
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.toggle_tracked_source(kind, !selected, cx);
            }))
            // Selected indicator on top right
            .child(
                div()
                    .absolute()
                    .top(px(8.0))
                    .right(px(8.0))
                    .size(px(18.0))
                    .rounded(px(5.0))
                    .border_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgb(if selected {
                        live().signal
                    } else {
                        live().card
                    }))
                    .border_color(rgb(if selected {
                        live().signal
                    } else {
                        live().outline
                    }))
                    .when(selected, |badge| {
                        badge.child(
                            Icon::new(IconName::Check)
                                .size(px(11.0))
                                .text_color(rgb(live().on_signal)),
                        )
                    }),
            )
            // Centered ecosystem icon well
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(38.0))
                    .rounded(px(CTRL_RADIUS))
                    .bg(well_bg)
                    .border_1()
                    .border_color(well_border)
                    .child(
                        Icon::new(kind_icon(kind))
                            .size(px(18.0))
                            .text_color(glyph_color),
                    ),
            )
            // Ecosystem name + live item count / state
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.0))
                    .w_full()
                    .min_w_0()
                    .child(
                        div()
                            .max_w_full()
                            .truncate()
                            .text_size(px(fs_base()))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(if selected {
                                live().ink
                            } else {
                                live().muted
                            }))
                            .child(name),
                    )
                    .child(
                        div()
                            .max_w_full()
                            .truncate()
                            .text_size(px(fs_xs()))
                            .text_color(rgb(if selected {
                                live().muted
                            } else {
                                live().faint
                            }))
                            .child(subline),
                    ),
            )
    }

    fn toggle_tracked_source(
        &mut self,
        kind: DiscoveredKind,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        set_inventory_source_enabled(&self.state, kind, enabled);
        self.shield_cache = None;
        self.inventory_cache = None;
        self.home_cache = None;
        cx.notify();
    }

    fn set_all_sources_tracked(&mut self, enabled: bool, cx: &mut Context<Self>) {
        set_all_inventory_sources(&self.state, enabled);
        self.shield_cache = None;
        self.inventory_cache = None;
        self.home_cache = None;
        cx.notify();
    }
}
