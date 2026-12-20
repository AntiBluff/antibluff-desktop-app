//! The Settings page's section rail and section enum.

use crate::views::{AntiBluffMainWindow, ui::*};
use gpui_kit::component::Icon;
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px, rgb,
};

/// The Settings page shows one section at a time, picked on its rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsSection {
    /// What the audits have cost: the ledger's totals and charts.
    Usage,
    /// Pre-install checks, the daily audit, and the watched folders.
    Protection,
    /// Which ecosystems are discovered, tracked in Inventory, and scanned.
    Inventory,
    /// Theme mode, UI font family, and font size.
    Appearance,
    /// The Stage-4 auditors: Jev and the generative model.
    Models,
    /// The Prompt manager: every Stage-4 prompt text, editable in one place.
    Prompts,
    /// The detection skills: what the engine consults from the skills folder.
    Skills,
}

impl SettingsSection {
    /// The section's slot, used to key its pane's scroll state.
    pub(super) fn index(self) -> usize {
        match self {
            Self::Usage => 0,
            Self::Protection => 1,
            Self::Inventory => 2,
            Self::Appearance => 3,
            Self::Models => 4,
            Self::Prompts => 5,
            Self::Skills => 6,
        }
    }
}

/// Rail order, with each section's label and icon.
pub(super) const SECTIONS: [(&str, IconName, SettingsSection); 7] = [
    ("Usage", IconName::Activity, SettingsSection::Usage),
    ("Protection", IconName::Shield, SettingsSection::Protection),
    ("Inventory", IconName::Package, SettingsSection::Inventory),
    ("Appearance", IconName::Palette, SettingsSection::Appearance),
    (
        "Model settings",
        IconName::FileScan,
        SettingsSection::Models,
    ),
    ("Prompts", IconName::ScrollText, SettingsSection::Prompts),
    ("Skills", IconName::Sparkles, SettingsSection::Skills),
];

/// `ON` or `OFF` for the rail's trailing column.
pub(super) fn on_off(on: bool) -> SharedString {
    if on { "ON" } else { "OFF" }.into()
}

impl AntiBluffMainWindow {
    /// The section list. Same rows as the inventory's source rail; the figure
    /// on the right says what the section holds without opening it.
    pub(super) fn render_settings_rail(
        &self,
        trailing: [SharedString; SECTIONS.len()],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let selected = self.settings_section;
        div()
            .flex()
            .flex_col()
            .w_full()
            .h_full()
            .min_h_0()
            .px(px(10.0))
            .py(px(12.0))
            .gap(px(2.0))
            .child(section_label("Sections").px(px(8.0)).pb(px(6.0)))
            .children(SECTIONS.iter().zip(trailing).enumerate().map(
                |(index, ((label, icon, section), trailing))| {
                    let section = *section;
                    let active = selected == section;
                    div()
                        .id(("settings-section", index))
                        .h(px(32.0))
                        .w_full()
                        .px(px(8.0))
                        .flex_shrink_0()
                        .rounded(px(CHIP_RADIUS))
                        .border_1()
                        .border_color(if active {
                            rgb(live().hairline).into()
                        } else {
                            gpui_kit::transparent_black()
                        })
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .cursor_pointer()
                        .font_family(font_ui())
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .when(active, |row| row.bg(rgb(live().card_inner)))
                        .hover(move |row| {
                            if active {
                                row
                            } else {
                                row.bg(rgb(live().card_inner))
                            }
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.settings_section = section;
                            cx.notify();
                        }))
                        .child(
                            Icon::new(*icon)
                                .size(px(14.0))
                                .flex_shrink_0()
                                .text_color(rgb(if active { live().signal } else { live().muted })),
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
                                .child(trailing),
                        )
                },
            ))
    }
}
