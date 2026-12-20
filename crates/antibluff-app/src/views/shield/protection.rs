//! The Protection section's top cards (Guards and Daily audit) and the
//! assembled Protection pane.

use super::schedule::audit_time_arrow;
use crate::views::{AntiBluffMainWindow, ui::*};
use gpui_kit::component::input::Input;
use gpui_kit::{
    Context, Div, InteractiveElement as _, KeyDownEvent, ParentElement as _, SharedString,
    Styled as _, div, prelude::FluentBuilder as _, px, rgb,
};

impl AntiBluffMainWindow {
    /// Assembles the Protection section: Guards, Daily audit, Application
    /// updates, and Watched folders.
    pub(super) fn render_protection_pane(&self, cx: &mut Context<Self>) -> Div {
        let cache = self
            .shield_cache
            .as_ref()
            .expect("ensure_shield_cache populated the cache");

        div()
            .flex()
            .flex_col()
            .w_full()
            .child(self.render_guards_card(cache.cli_shims, cache.ext_guard, cx))
            .child(divider())
            .child(self.render_daily_audit_card(cache.audit_enabled, cache.audit_error.clone(), cx))
            .child(divider())
            .child(self.render_updates_card(
                cache.auto_update,
                cache.update_in_flight,
                cache.scanning,
                cache.available_update.clone(),
                cache.update_error.clone(),
                cx,
            ))
            .child(divider())
            .child(self.render_watched_folders_card(
                cache.scanning,
                cache.folders_total,
                cache.folders_window,
                &cache.watched_folders,
                cx,
            ))
            .child(divider())
    }

    /// Pre-install guards: CLI shims and browser extension guard.
    fn render_guards_card(&self, cli_shims: bool, ext_guard: bool, cx: &mut Context<Self>) -> Div {
        pane_group()
            .child(
                band_header()
                    .child(card_title(IconName::Shield, "Guards"))
                    .child(label(format!(
                        "{} of 2 on",
                        cli_shims as usize + ext_guard as usize
                    ))),
            )
            .child(divider())
            .child(
                self.setting_row(
                    IconName::SquareTerminal,
                    "Package manager installs",
                    "npm · yarn · pnpm · pip · uv · brew",
                    Switch::new("sw-cli-shims")
                        .checked(cli_shims)
                        .on_change(cx.listener(|this, _, _, cx| {
                            this.toggle_cli_shims_state();
                            cx.notify();
                        })),
                ),
            )
            .child(divider())
            .child(
                self.setting_row(
                    IconName::Puzzle,
                    "Browser extensions",
                    "Chrome · Brave · Edge",
                    Switch::new("sw-ext-guard")
                        .checked(ext_guard)
                        .on_change(cx.listener(|this, val, _, cx| {
                            if let Ok(mut g) = this.state.lock() {
                                g.config.browser_ext_guard_enabled = *val;
                                g.save_config();
                            }
                            cx.notify();
                        })),
                ),
            )
    }

    /// Daily audit toggle, run-time input with arrow-key nudging, and schedule error.
    fn render_daily_audit_card(
        &self,
        audit_enabled: bool,
        audit_error: SharedString,
        cx: &mut Context<Self>,
    ) -> Div {
        pane_group()
            .child(
                band_header()
                    .child(card_title(IconName::Activity, "Daily audit"))
                    .child(
                        Switch::new("sw-daily-audit")
                            .checked(audit_enabled)
                            .on_change(cx.listener(|this, val, _, cx| {
                                this.set_scheduled_audit(*val, cx);
                            })),
                    ),
            )
            .child(divider())
            .child(
                self.setting_row(
                    IconName::Clock,
                    "Run time",
                    "Catches up after sleep or shutdown",
                    div()
                        .w(px(148.0))
                        .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            let Some(delta) = audit_time_arrow(event) else {
                                return;
                            };
                            cx.stop_propagation();
                            this.nudge_audit_time(delta, window, cx);
                        }))
                        .child(Input::new(&self.audit_time_input)),
                )
                // The time only matters while the audit is on.
                .when(!audit_enabled, |row| row.opacity(0.5)),
            )
            .when(!audit_error.is_empty(), |card| {
                card.child(divider()).child(
                    div()
                        .px(px(CARD_PAD))
                        .py(px(12.0))
                        .text_size(px(fs_sm()))
                        .text_color(rgb(live().red))
                        .child(audit_error),
                )
            })
    }
}
