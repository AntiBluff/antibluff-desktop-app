//! One skill row in the Skills section: icon tile, identity, payload badges,
//! and enable switch.

use crate::state::SkillsSnapshotEntry;
use crate::views::{AntiBluffMainWindow, ui::*};
use gpui_kit::{
    Context, Div, InteractiveElement as _, ParentElement as _, Stateful,
    StatefulInteractiveElement as _, Styled as _, div, px, rgb,
};

impl AntiBluffMainWindow {
    /// One skill row: the icon tile, name with its id, the one-line
    /// description, the payload badges, and the enable switch on the right.
    pub(super) fn skill_row(
        &self,
        idx: usize,
        entry: &SkillsSnapshotEntry,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let id_for_toggle = entry.id.clone();
        let badges = skill_badges(entry);

        // A disabled skill stays listed but reads dimmed, like every
        // off-state row in the app.
        let (tile_color, name_color, id_color, desc_color) = if entry.disabled {
            (live().faint, live().muted, live().faint, live().faint)
        } else {
            (live().ink_soft, live().ink, live().muted, live().ink_soft)
        };

        // Clicking a skill's identity opens the folder that defines it: the
        // row is the one place the skill exists on disk. The toggle and the
        // badges sit outside this hit area, so flipping the switch never
        // opens a Finder window.
        let open_path = antibluff_ipc::antibluff_skills_dir().join(&entry.id);

        list_row()
            .id(("skill-row", idx))
            .group("skill-row")
            .h(px(58.0))
            .py(px(0.0))
            .hover(|s| s.bg(rgb(live().card_inner)))
            .child(
                div()
                    .id(("skill-open", idx))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .min_w_0()
                    .flex_1()
                    .cursor_pointer()
                    .child(icon_well(IconName::Sparkles, 28.0).text_color(rgb(tile_color)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .gap(px(2.0))
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(fs_base()))
                                            .text_color(rgb(name_color))
                                            .child(entry.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(px(fs_sm()))
                                            .text_color(rgb(id_color))
                                            .child(entry.id.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(fs_sm()))
                                    .text_color(rgb(desc_color))
                                    .child(entry.description.clone()),
                            ),
                    )
                    .on_click(cx.listener(move |_, _, _, _| {
                        if let Err(err) = open::that(&open_path) {
                            tracing::warn!("could not open the skill folder: {err:#}");
                        }
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(BTN_GAP))
                    .flex_shrink_0()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .children(badges),
                    )
                    .child(
                        Switch::new(("sw-skill", idx))
                            .checked(!entry.disabled)
                            .on_change(cx.listener(move |this, val, _, cx| {
                                this.set_skill_enabled(id_for_toggle.clone(), *val, cx);
                            })),
                    ),
            )
    }
}

/// Payload badges: the ecosystems the skill names, then what its folder
/// carries. Counts read as counts, not ids.
fn skill_badges(entry: &SkillsSnapshotEntry) -> Vec<Div> {
    let mut badges: Vec<Div> = entry
        .ecosystems
        .iter()
        .map(|eco| chip_quiet(eco.clone()))
        .collect();
    if entry.has_questions {
        badges.push(chip_quiet("questions"));
    }
    if entry.has_context {
        badges.push(chip_quiet("context"));
    }
    if entry.rule_files > 0 {
        badges.push(chip_quiet(plural(entry.rule_files, "rule", "rules")));
    }
    badges
}
