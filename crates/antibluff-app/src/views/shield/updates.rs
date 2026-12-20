//! The Application updates card in the Protection section.

use crate::views::{AntiBluffMainWindow, ui::*};
use gpui_kit::component::Icon;
use gpui_kit::{Context, Div, ParentElement as _, SharedString, Styled as _, div, px, rgb};

impl AntiBluffMainWindow {
    /// Application updates: manual check, automatic-updates switch, running
    /// version, optional available-release banner, and last error.
    pub(super) fn render_updates_card(
        &self,
        auto_update: bool,
        update_in_flight: bool,
        scanning: bool,
        available_update: Option<(SharedString, SharedString, String)>,
        update_error: SharedString,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut card = pane_group()
            .child(
                band_header()
                    .child(card_title(IconName::Download, "Application updates"))
                    .child(
                        Button::new("btn-update-check")
                            .label(if update_in_flight {
                                "Checking…"
                            } else {
                                "Check now"
                            })
                            .icon(Icon::new(IconName::RefreshCw))
                            .disabled(update_in_flight)
                            .on_click(cx.listener(|this, _, _, cx| {
                                crate::update_check::spawn_manual_check(this.state.clone());
                                cx.notify();
                            })),
                    ),
            )
            .child(divider())
            .child(
                self.setting_row(
                    IconName::ShieldCheck,
                    "Automatic updates",
                    "Checks daily and installs newer releases on its own",
                    Switch::new("sw-auto-update")
                        .checked(auto_update)
                        .on_change(cx.listener(|this, val, _, cx| {
                            if let Ok(mut guard) = this.state.lock() {
                                guard.config.auto_update_enabled = *val;
                                guard.save_config();
                            }
                            this.shield_cache = None;
                            cx.notify();
                        })),
                ),
            )
            .child(divider())
            .child(
                self.setting_row(
                    IconName::Package,
                    "Running version",
                    if auto_update {
                        "Checked at every open, and once a day"
                    } else {
                        "Automatic checks are off — use Check now"
                    },
                    div()
                        .w(px(110.0))
                        .flex()
                        .flex_row()
                        .justify_end()
                        .font_family(FONT_MONO)
                        .text_size(px(fs_sm()))
                        .text_color(rgb(live().ink))
                        .child(format!("v{}", crate::update_check::running_version())),
                ),
            );

        if let Some((version, notes, url)) = available_update {
            card = card.child(divider()).child(
                self.setting_row(
                    IconName::CloudDownload,
                    format!("Release {version} is available"),
                    notes,
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(BTN_GAP))
                        .child(
                            Button::new("btn-update-apply")
                                .primary()
                                .label(if update_in_flight {
                                    "Updating…"
                                } else {
                                    "Update & restart"
                                })
                                .icon(Icon::new(IconName::Download))
                                // A restart would park a running scan for resume
                                // after the relaunch; the button waits for it to
                                // finish instead.
                                .disabled(update_in_flight || scanning)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    crate::update_check::spawn_self_update(this.state.clone());
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("btn-update-view")
                                .ghost()
                                .label("View release")
                                .icon(Icon::new(IconName::ArrowUpRight))
                                .on_click(cx.listener(move |_, _, _, _| {
                                    let _ = open::that(&url);
                                })),
                        ),
                ),
            );
        }

        if !update_error.is_empty() {
            card = card.child(divider()).child(
                div()
                    .px(px(CARD_PAD))
                    .py(px(12.0))
                    .text_size(px(fs_sm()))
                    .text_color(rgb(live().red))
                    .child(update_error),
            );
        }

        card
    }
}
