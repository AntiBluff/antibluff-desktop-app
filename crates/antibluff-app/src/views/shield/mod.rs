//! The Settings page: a section rail (Usage, Protection, Model settings,
//! Prompts, Skills) beside the open section's pane. The Protection section
//! carries the pre-install guards, the daily audit, application updates, and
//! the watched folders with per-folder actions.

mod appearance;
mod cache;
mod folder_row;
mod folders;
mod inventory;
mod protection;
mod rail;
mod schedule;
mod updates;

pub(crate) use cache::ShieldViewCache;
pub(crate) use rail::SettingsSection;

use super::{AntiBluffMainWindow, ui::*};
use antibluff_ipc::APP_NAME;
use gpui_kit::base::InteractiveElementExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::{
    Context, Div, DragMoveEvent, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, div, prelude::FluentBuilder as _, px,
};
use rail::on_off;

impl AntiBluffMainWindow {
    /// The Settings page: a header with the shield's status chip, a rail of
    /// sections, and the open section's pane beside it.
    pub(crate) fn render_shield(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_shield_cache();
        // `ensure_shield_cache` above always leaves a cache in place; a `None` here
        // would be a bug in that method, not a condition to handle.
        let (shield_on, models_on, enabled_sources, total_sources) = {
            let cache = self
                .shield_cache
                .as_ref()
                .expect("ensure_shield_cache populated the cache");
            let enabled = cache.source_enabled.iter().filter(|&&on| on).count();
            (
                cache.cli_shims || cache.ext_guard,
                cache.models_on,
                enabled,
                cache.source_enabled.len(),
            )
        };

        // Same chip as the home page.
        let status_line: SharedString = if shield_on {
            "Shield live".into()
        } else {
            "Shield paused".into()
        };

        let section = self.settings_section;
        // Audits on record, beside Usage on the rail.
        let audits = self
            .state
            .lock()
            .map(|guard| guard.usage_totals.scans as usize)
            .unwrap_or(0);

        // Only the open section is built.
        let pane = match section {
            SettingsSection::Usage => div()
                .flex()
                .flex_col()
                .w_full()
                .child(self.render_usage_section())
                .child(divider()),
            SettingsSection::Protection => self.render_protection_pane(cx),
            SettingsSection::Inventory => div()
                .flex()
                .flex_col()
                .w_full()
                .child(self.render_inventory_sources_pane(cx))
                .child(divider()),
            SettingsSection::Appearance => self.render_appearance_pane(cx),
            SettingsSection::Models => div()
                .flex()
                .flex_col()
                .w_full()
                .child(self.render_model_settings(cx))
                .child(divider()),
            SettingsSection::Prompts => div()
                .flex()
                .flex_col()
                .w_full()
                .child(self.render_prompts_section(cx))
                .child(divider()),
            SettingsSection::Skills => div()
                .flex()
                .flex_col()
                .w_full()
                // No trailing rule here: the pane's pinned footnote
                // (skills::skills_footnote) carries its own.
                .child(self.render_skills_section(cx)),
        };

        // Same shell as the inventory: one card, sections on a rail, and the
        // open section scrolling beside it while the header and rail stay put.
        card_flush()
            .flex_1()
            .min_h_0()
            .h_full()
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(CARD_PAD))
                    .pt(px(18.0))
                    .pb(px(16.0))
                    .child(
                        page_header(
                            "Settings",
                            Some(
                                format!("{APP_NAME} checks every install before the install runs.")
                                    .into(),
                            ),
                        )
                        .child(status_chip(
                            if shield_on {
                                live().green
                            } else {
                                live().faint
                            },
                            status_line,
                        )),
                    ),
            )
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
                            .w(px(self.pane_width(Pane::SettingsRail)))
                            .h_full()
                            .min_h_0()
                            .on_drag_move(cx.listener(
                                |this, event: &DragMoveEvent<PaneDrag>, _, cx| {
                                    this.resize_pane(Pane::SettingsRail, event, cx)
                                },
                            ))
                            .child(self.render_settings_rail(
                                [
                                    fmt_count(audits).into(),
                                    on_off(shield_on),
                                    format!("{enabled_sources}/{total_sources}").into(),
                                    super::colors::theme_mode().label().into(),
                                    on_off(models_on),
                                    fmt_count(self.customized_prompt_count(cx)).into(),
                                    // Active detection skills — the disabled
                                    // opt-outs in the config do not count.
                                    fmt_count(self.active_skills_count()).into(),
                                ],
                                cx,
                            ))
                            .child(
                                pane_edge("settings-rail-edge", Pane::SettingsRail)
                                    .on_double_click(cx.listener(|this, _, _, cx| {
                                        this.reset_pane(Pane::SettingsRail, cx)
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .flex()
                                    .flex_col()
                                    .child(pane)
                                    .overflow_y_scrollbar()
                                    // A new section, or a new page of folders, starts at the top.
                                    .id((
                                        ElementId::from(("settings-pane", section.index())),
                                        SharedString::from(format!("folders-{}", self.folder_page)),
                                    )),
                            )
                            // The Skills section closes on its footnote, pinned
                            // at the pane's very bottom while its list scrolls.
                            .when(section == SettingsSection::Skills, |col| {
                                col.child(super::skills::skills_footnote())
                            }),
                    ),
            )
    }

    /// One setting: icon, name, a few words of scope, and its control on the
    /// right. The name carries the row; the scope line stays one line.
    fn setting_row(
        &self,
        icon: IconName,
        title: impl Into<SharedString>,
        scope: impl Into<SharedString>,
        control: impl IntoElement,
    ) -> Div {
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(24.0))
            .px(px(CARD_PAD))
            .py(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(14.0))
                    .min_w_0()
                    .flex_1()
                    .child(icon_well(icon, 36.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .min_w_0()
                            .flex_1()
                            .child(row_title(title))
                            .child(muted(scope).truncate()),
                    ),
            )
            .child(div().flex_shrink_0().child(control))
    }
}
