//! Top-level Prompts section layout and collapsible group container.

use super::super::{AntiBluffMainWindow, ui::*};
use super::catalog::{CONTEXT_FIELDS, LLM_FIELDS, PromptField};
use antibluff_llm::jev::questions::QUESTIONS;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    Context, Div, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px, rgb,
};

/// What one collapsible group on the Prompts pane is: its identity, its
/// presentation, and the counts its band shows.
struct PromptGroupSpec<'a> {
    open_key: &'a str,
    icon: IconName,
    title: &'static str,
    subtitle: &'static str,
    customized: usize,
    total: usize,
}

impl AntiBluffMainWindow {
    /// Whether a group, field, or question is expanded.
    pub(super) fn prompt_open_state(&self, key: &str) -> bool {
        self.prompt_open.contains(key)
    }

    /// Expand or collapse a group, field, or question.
    pub(super) fn toggle_prompt_open(&mut self, key: &str) {
        if !self.prompt_open.insert(key.to_string()) {
            self.prompt_open.remove(key);
        }
    }

    /// The Prompts section: a header band with the overall actions, then the
    /// three collapsible groups.
    pub(crate) fn render_prompts_section(&mut self, cx: &mut Context<Self>) -> Div {
        let fields: &[PromptField] = &self.prompt_fields;
        let customized = self.customized_prompt_count(cx);

        // ── Generative LLM ─────────────────────────────────────────────
        let llm_rows: Vec<Div> = fields[..LLM_FIELDS]
            .iter()
            .map(|field| self.prompt_field_row(field, cx))
            .collect();
        let llm_customized = fields[..LLM_FIELDS]
            .iter()
            .filter(|field| self.field_is_customized(&field.key, cx))
            .count();

        // ── Shared context ──────────────────────────────────────────────
        let context_rows: Vec<Div> = fields[LLM_FIELDS..LLM_FIELDS + CONTEXT_FIELDS]
            .iter()
            .map(|field| self.prompt_field_row(field, cx))
            .collect();
        let context_customized = fields[LLM_FIELDS..LLM_FIELDS + CONTEXT_FIELDS]
            .iter()
            .filter(|field| self.field_is_customized(&field.key, cx))
            .count();

        // ── Jev questioner ────────────────────────────────────────────
        let question_rows: Vec<Div> = self
            .prompt_questions
            .iter()
            .enumerate()
            .map(|(idx, slot)| self.prompt_question_row(idx, slot, cx))
            .collect();
        let jev_customized = self
            .prompt_questions
            .iter()
            .filter(|slot| self.slot_is_edited(slot, cx))
            .count();
        let removed_builtins: Vec<&'static str> = {
            let present: std::collections::BTreeSet<&str> = self
                .prompt_questions
                .iter()
                .map(|s| s.storage.as_str())
                .collect();
            QUESTIONS
                .iter()
                .map(|q| q.id)
                .filter(|id| !present.contains(id))
                .collect()
        };
        let jev_children: Vec<Div> = std::iter::once(self.jev_calibration_warning())
            .chain(std::iter::once(self.broad_question_warning()))
            .chain(question_rows)
            .chain(std::iter::once(
                self.jev_group_footer(&removed_builtins, cx),
            ))
            .collect();

        div()
            .flex()
            .flex_col()
            .w_full()
            .child(self.prompts_header_band(customized, cx))
            .child(divider())
            .child(self.prompt_group(
                PromptGroupSpec {
                    open_key: "g:llm",
                    icon: IconName::NotebookPen,
                    title: "Generative LLM",
                    subtitle: "Audit prompt pair and request templates",
                    customized: llm_customized,
                    total: LLM_FIELDS,
                },
                llm_rows,
                cx,
            ))
            .child(divider())
            .child(self.prompt_group(
                PromptGroupSpec {
                    open_key: "g:context",
                    icon: IconName::FileCode,
                    title: "Shared context",
                    subtitle: "Both auditors read these. Jev gets the trust model as `how_it_runs`.",
                    customized: context_customized,
                    total: CONTEXT_FIELDS,
                },
                context_rows,
                cx,
            ))
            .child(divider())
            .child(self.prompt_group(
                PromptGroupSpec {
                    open_key: "g:jev",
                    icon: IconName::Hexagon,
                    title: "Jev questioner",
                    subtitle: "The probability questions, answered per code part",
                    customized: jev_customized,
                    total: self.prompt_questions.len(),
                },
                jev_children,
                cx,
            ))
    }

    /// One collapsible group: a clickable band with its edited count, and the
    /// group's rows only when it is open.
    fn prompt_group(
        &self,
        spec: PromptGroupSpec<'_>,
        children: Vec<Div>,
        cx: &mut Context<Self>,
    ) -> Div {
        let PromptGroupSpec {
            open_key,
            icon,
            title,
            subtitle,
            customized,
            total,
        } = spec;
        let open = self.prompt_open_state(open_key);
        let open_key = open_key.to_string();

        pane_group()
            .child(
                div()
                    .id(SharedString::from(open_key.clone()))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .w_full()
                    .px(px(CARD_PAD))
                    .py(px(13.0))
                    .bg(rgb(live().canvas))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(live().card_inner)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_prompt_open(&open_key);
                        cx.notify();
                    }))
                    .child(
                        Icon::new(if open {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        })
                        .small()
                        .text_color(rgb(live().muted)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(12.0))
                            .min_w_0()
                            .flex_1()
                            .child(card_title(icon, title))
                            .child(muted(subtitle).truncate()),
                    )
                    .child(if customized > 0 {
                        status_chip(live().red, format!("{customized} customized"))
                    } else {
                        chip_quiet(fmt_count(total))
                    }),
            )
            .when(open, move |group| group.child(divider()).children(children))
    }
}
