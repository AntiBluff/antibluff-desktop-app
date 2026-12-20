//! Inventory page header bar: subtitle, "Find libraries", and the filtered
//! batch-scan confirmation flow.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{Context, IntoElement, ParentElement as _, SharedString, Styled as _, div, px};

use antibluff_ipc::APP_NAME;

use crate::state::{spawn_discover_environment, spawn_scan_queue};
use crate::views::ui::{BTN_GAP, Button, CARD_PAD, Confirm, confirm, page_header, plural};

impl super::super::AntiBluffMainWindow {
    /// Renders the Inventory header bar with discovery and batch-scan actions.
    pub(super) fn render_inventory_toolbar(
        &self,
        subtitle: SharedString,
        scan_label: SharedString,
        scanning: bool,
        filtered_count: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex_shrink_0()
            .px(px(CARD_PAD))
            .pt(px(18.0))
            .pb(px(16.0))
            .child(
                page_header("Inventory", Some(subtitle)).child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(BTN_GAP))
                        .flex_shrink_0()
                        .child(
                            Button::new("btn-rescan-env")
                                .label("Find libraries")
                                .icon(Icon::new(IconName::RefreshCw))
                                .disabled(scanning)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    spawn_discover_environment(this.state.clone(), true);
                                    this.inventory_page = 0;
                                    this.reset_inventory_scroll();
                                    this.persist_view();
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("btn-scan-batch")
                                .primary()
                                .label(if scanning {
                                    SharedString::from("Scanning…")
                                } else {
                                    scan_label
                                })
                                .icon(Icon::new(IconName::FileScan))
                                .loading(scanning)
                                .disabled(scanning || filtered_count == 0)
                                .on_click(cx.listener(move |_, _, window, cx| {
                                    let view = cx.entity().downgrade();
                                    confirm(
                                        window,
                                        cx,
                                        Confirm {
                                            icon: IconName::FileScan,
                                            title: format!(
                                                "Scan {}?",
                                                plural(filtered_count, "package", "packages")
                                            )
                                            .into(),
                                            body: format!(
                                                "The {APP_NAME} engine scans each \
                                                 package matching the current \
                                                 filters right here on your Mac. \
                                                 No upload, no service. A large \
                                                 selection takes a while."
                                            )
                                            .into(),
                                            action: "Start scan".into(),
                                        },
                                        move |_, cx| {
                                            let Some(view) = view.upgrade() else {
                                                return;
                                            };
                                            view.update(cx, |this, cx| {
                                                let batch: Vec<String> = {
                                                    let g = this
                                                        .state
                                                        .lock()
                                                        .unwrap_or_else(|err| err.into_inner());
                                                    g.discovered_items
                                                        .iter()
                                                        .filter(|i| this.inventory_matches(i))
                                                        .map(crate::scan_runtime::on_device_target)
                                                        .filter(|spec| !spec.is_empty())
                                                        .collect()
                                                };
                                                spawn_scan_queue(
                                                    this.state.clone(),
                                                    batch,
                                                    "inventory_batch".to_string(),
                                                );
                                                cx.notify();
                                            });
                                        },
                                    );
                                })),
                        ),
                ),
            )
    }
}
