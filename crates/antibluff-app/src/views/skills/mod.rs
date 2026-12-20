//! The Settings page's Skills section: the detection-skills folder the engine
//! consults, as the card sees it.
//!
//! The folder on disk is the source of truth — writing a skill is the act of
//! enabling it, and nothing here edits one. The card lists what the engine's
//! loader found (each row: an icon tile, its payload badges, and the config's
//! opt-out switch), surfaces the loader's warnings verbatim, opens the
//! folder in Finder — the skills directory from the row that shows its path,
//! and one skill's own folder from its row — writes a
//! documented example skill, and re-applies the engine so a change is live
//! for the next scan without a restart. The calibration caveat never
//! scrolls with the list: [`skills_footnote`] is the pane's pinned footer.
//!
//! The card never touches the disk on the UI thread: every folder read —
//! the reload, the apply a toggle triggers, the example write — happens on a
//! background thread through [`crate::state::refresh_skills_snapshot`] and
//! [`antibluff_local::install_runner`], and the poll loop repaints when the
//! snapshot's stamp digest moves.

mod actions;
mod components;
mod example;
mod row;

pub(crate) use components::skills_footnote;

use super::{AntiBluffMainWindow, ui::*};
use components::{skill_warning_row, skills_empty_state, skills_folder_row};
use gpui_kit::component::Icon;
use gpui_kit::{
    Context, Div, ParentElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};

impl AntiBluffMainWindow {
    /// How many detection skills the next scan consults — the rail's figure.
    /// Disabled opt-outs do not count.
    pub(crate) fn active_skills_count(&self) -> usize {
        self.state
            .lock()
            .map(|guard| {
                guard
                    .skills_snapshot
                    .as_ref()
                    .map(|skills| {
                        skills
                            .entries
                            .iter()
                            .filter(|entry| !entry.disabled)
                            .count()
                    })
                    .unwrap_or(0)
            })
            .unwrap_or(0)
    }

    /// The Skills section: the folder path, the loader's warnings, one row per
    /// skill with its icon tile, payload badges and the enable switch, and the
    /// actions that never require a restart. The calibration caveat does not
    /// live here — the Settings pane pins it below the scroller as its footer
    /// ([`skills_footnote`]).
    pub(crate) fn render_skills_section(&mut self, cx: &mut Context<Self>) -> Div {
        // One lock read: the snapshot the background threads keep current.
        let (entries, warnings, digest) = {
            let guard = self.state.lock().unwrap_or_else(|err| err.into_inner());
            match &guard.skills_snapshot {
                Some(skills) => (
                    Some(skills.entries.clone()),
                    skills.warnings.clone(),
                    skills.digest[..8.min(skills.digest.len())].to_string(),
                ),
                None => (None, Vec::new(), String::new()),
            }
        };
        let skills_path = antibluff_ipc::antibluff_skills_dir();
        let active = self.active_skills_count();
        // The list is known-empty only once the snapshot has landed; until
        // then the header keeps its Create example button.
        let entries_empty = entries.as_ref().is_some_and(|list| list.is_empty());

        let reload = Button::new("btn-skills-reload")
            .primary()
            .label("Reload")
            .icon(Icon::new(IconName::RefreshCw))
            .tooltip(
                "Re-read the folder and rebuild the engine so the next scan uses the current skills",
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.apply_skills_settings(cx);
            }));

        let mut section = div().flex().flex_col().w_full().child(
            pane_group()
                .child(
                    band_header()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(12.0))
                                .flex_1()
                                .min_w_0()
                                .child(card_title(IconName::Sparkles, "Detection skills"))
                                .child(muted("Guidance the LLM agent consults").truncate())
                                // The state chip is a label, so it lives with
                                // the titles — the action row holds buttons
                                // only, all one size.
                                .child(status_chip(
                                    if active > 0 {
                                        live().green
                                    } else {
                                        live().faint
                                    },
                                    if active > 0 {
                                        format!("{active} active")
                                    } else {
                                        "none".to_string()
                                    },
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(BTN_GAP))
                                .flex_shrink_0()
                                // With an empty list the Create example
                                // action lives in the empty state itself.
                                .when(!entries_empty, |controls| {
                                    controls.child(
                                        Button::new("btn-skills-example")
                                            .label("Create example")
                                            .icon(Icon::new(IconName::Plus))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.create_example_skill(cx);
                                            })),
                                    )
                                })
                                .child(reload),
                        ),
                )
                .child(divider())
                // Where skills live, and the one action that needs no list:
                // the folder opens from its own row, beside its digest epoch.
                .child(skills_folder_row(&skills_path, &digest, cx)),
        );

        // The snapshot has not landed yet (startup refresh in flight): the
        // folder row above still explains where skills go.
        let Some(entries) = entries else {
            return section;
        };

        section = section.child(divider());
        if entries.is_empty() {
            section = section.child(skills_empty_state(cx));
        } else {
            section = section.children(
                entries
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| self.skill_row(idx, entry, cx)),
            );
        }

        // The loader's warnings, verbatim: a skipped skill is a visible skip.
        section = section.children(
            warnings
                .into_iter()
                .enumerate()
                .map(|(idx, warning)| skill_warning_row(idx, warning)),
        );

        section
    }
}
