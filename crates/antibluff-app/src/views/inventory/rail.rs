//! The left-hand ecosystem source rail in the Inventory tab.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px, rgb,
    transparent_black,
};

use crate::views::ActiveTab;
use crate::views::shield::SettingsSection;
use crate::views::ui::{
    CHIP_RADIUS, font_ui, fs_sm, fs_xs, fmt_count, kind_color, kind_icon, live, muted,
    section_label,
};

use super::model::SOURCES;

impl super::super::AntiBluffMainWindow {
    /// One ecosystem at a time. The first row is the default, so the table
    /// does not wait on every source.
    pub(super) fn render_source_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (counts, enabled, loaded, loading) = self
            .inventory_cache
            .as_ref()
            .map(|cache| {
                (
                    cache.source_counts,
                    cache.source_enabled,
                    cache.source_loaded,
                    cache.source_loading,
                )
            })
            .unwrap_or((
                [0; SOURCES.len()],
                [true; SOURCES.len()],
                [false; SOURCES.len()],
                [false; SOURCES.len()],
            ));
        let any_enabled = enabled.iter().any(|&on| on);
        let selected = self.discovery_filter;
        div()
            .id("inv-sources")
            .flex()
            .flex_col()
            .w_full()
            .h_full()
            .min_h_0()
            .px(px(10.0))
            .py(px(12.0))
            .gap(px(2.0))
            .overflow_y_scrollbar()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .pl(px(9.0))
                    .pr(px(4.5))
                    .pb(px(6.0))
                    .child(section_label("Sources").line_height(px(13.0)))
                    .child(
                        div()
                            .id("inv-sources-settings")
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(22.0))
                            .rounded(px(CHIP_RADIUS))
                            .border_1()
                            .border_color(transparent_black())
                            .cursor_pointer()
                            .text_color(rgb(live().muted))
                            .hover(|s| {
                                s.bg(rgb(live().card_inner))
                                    .border_color(rgb(live().hairline))
                                    .text_color(rgb(live().signal))
                            })
                            .tooltip(|window, cx| {
                                Tooltip::new("Configure tracked sources").build(window, cx)
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings_section = SettingsSection::Inventory;
                                this.go_to(ActiveTab::Shield, cx);
                            }))
                            .child(Icon::new(IconName::Settings).size(px(13.0))),
                    ),
            )
            .when(!any_enabled, |rail| {
                rail.child(muted("No sources tracked").px(px(8.0)).py(px(6.0)))
            })
            .children(
                SOURCES
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| enabled[*index])
                    .map(|(index, (label, kind))| {
                let kind = *kind;
                let active = selected == kind;
                div()
                    .id(("inv-source", index))
                    .h(px(32.0))
                    .w_full()
                    .px(px(8.0))
                    .flex_shrink_0()
                    .rounded(px(CHIP_RADIUS))
                    .border_1()
                    .border_color(if active {
                        rgb(live().hairline).into()
                    } else {
                        transparent_black()
                    })
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .font_family(font_ui())
                    .font_weight(FontWeight::MEDIUM)
                    .when(active, |row| row.bg(rgb(live().card_inner)))
                    .hover(move |row| {
                        if active {
                            row
                        } else {
                            row.bg(rgb(live().card_inner))
                        }
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.apply_inventory_source(kind, window, cx);
                    }))
                    .child(
                        Icon::new(kind_icon(kind))
                            .size(px(14.0))
                            .flex_shrink_0()
                            .text_color(rgb(kind_color(kind))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(fs_sm()))
                            .text_color(rgb(if active { live().ink } else { live().ink_soft }))
                            .child(*label),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(fs_xs()))
                            .text_color(rgb(if active {
                                live().ink_soft
                            } else {
                                live().faint
                            }))
                            .child(source_rail_count(
                                counts[index],
                                loaded[index],
                                loading[index],
                            )),
                    )
            }))
    }
}

/// Count shown beside a source in the rail: loading, loaded, or not yet read.
fn source_rail_count(count: usize, loaded: bool, loading: bool) -> String {
    if loading {
        "…".to_string()
    } else if loaded {
        fmt_count(count)
    } else {
        "–".to_string()
    }
}
