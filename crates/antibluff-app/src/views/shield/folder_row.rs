//! One watched-folder row and its per-folder scan / remove actions.

use crate::state::{spawn_discover_environment, spawn_scan_queue};
use crate::views::{AntiBluffMainWindow, ui::*};
use antibluff_ipc::APP_NAME;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    Context, Div, InteractiveElement as _, ParentElement as _, SharedString, Styled as _, Window,
    div, px, rgb,
};

impl AntiBluffMainWindow {
    /// One watched folder: path with hover-revealed scan and stop-watching actions.
    pub(super) fn render_folder_row(
        &self,
        idx: usize,
        folder: SharedString,
        scanning: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let folder_for_scan = folder.clone();
        let folder_for_remove = folder.clone();
        div().w_full().child(divider()).child(
            list_row()
                .id(("fld-row", idx))
                .group("fld-row")
                .h(px(46.0))
                .py(px(0.0))
                .hover(|s| s.bg(rgb(live().card_inner)))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.0))
                        .min_w_0()
                        .flex_1()
                        .child(
                            Icon::new(IconName::Folder)
                                .small()
                                .text_color(rgb(live().muted)),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(fs_base()))
                                .text_color(rgb(live().ink))
                                .child(folder),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(BTN_GAP))
                        .flex_shrink_0()
                        .opacity(0.0)
                        .group_hover("fld-row", |s| s.opacity(1.0))
                        .child(
                            Button::new(("scan-fld", idx))
                                .ghost()
                                .icon(Icon::new(IconName::FileScan))
                                .tooltip("Scan the packages found in this folder")
                                .disabled(scanning)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.confirm_folder_scan(&folder_for_scan, window, cx);
                                })),
                        )
                        .child(
                            Button::new(("rem-fld", idx))
                                .ghost()
                                .icon(Icon::new(IconName::X))
                                .tooltip("Stop watching")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.remove_watched_folder(folder_for_remove.as_ref(), cx);
                                })),
                        ),
                ),
        )
    }

    /// Prompts to confirm scanning every package discovered under `folder`.
    fn confirm_folder_scan(
        &self,
        folder: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.entity().downgrade();
        let folder = folder.clone();
        // A watched folder is a place to look for items: the scan covers the
        // packages discovered inside it, never the folder itself.
        let count = {
            let g = self.state.lock().unwrap_or_else(|err| err.into_inner());
            crate::scan_runtime::targets_under_folder(&g.discovered_items, folder.as_ref()).len()
        };
        let (title, body, action) = if count == 0 {
            (
                "No packages found".to_string(),
                format!(
                    "{APP_NAME} scans the packages discovered inside a watched folder, and \
                     none were found under {} yet. Try Rediscovering first.",
                    shorten_path(&folder, 3)
                ),
                "OK".to_string(),
            )
        } else {
            (
                format!("Scan {}?", plural(count, "package", "packages")),
                format!(
                    "The {APP_NAME} engine scans each package found under {} right here on \
                     your Mac. No upload, no service. A large folder takes a while.",
                    shorten_path(&folder, 3)
                ),
                "Start scan".to_string(),
            )
        };
        confirm(
            window,
            cx,
            Confirm {
                icon: IconName::FolderOpen,
                title: title.into(),
                body: body.into(),
                action: action.into(),
            },
            move |_, cx| {
                let Some(view) = view.upgrade() else {
                    return;
                };
                let folder = folder.clone();
                view.update(cx, |this, cx| {
                    // Re-read the inventory at commit time; it may have changed
                    // since the dialog opened.
                    let targets = {
                        let g = this.state.lock().unwrap_or_else(|err| err.into_inner());
                        crate::scan_runtime::targets_under_folder(
                            &g.discovered_items,
                            folder.as_ref(),
                        )
                    };
                    spawn_scan_queue(this.state.clone(), targets, "folder_scan".to_string());
                    cx.notify();
                });
            },
        );
    }

    /// Removes `folder` from watched folders and triggers rediscovery when it
    /// was present.
    fn remove_watched_folder(&self, folder: &str, cx: &mut Context<Self>) {
        let removed = if let Ok(mut g) = self.state.lock() {
            let before = g.config.watched_folders.len();
            g.config.watched_folders.retain(|f| f.as_str() != folder);
            let changed = g.config.watched_folders.len() != before;
            if changed {
                g.save_config();
            }
            changed
        } else {
            false
        };
        if removed {
            spawn_discover_environment(self.state.clone(), true);
        }
        cx.notify();
    }
}
