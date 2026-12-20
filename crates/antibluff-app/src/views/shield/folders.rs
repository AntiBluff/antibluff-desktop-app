//! The Watched folders card in the Protection section: header, add-folder
//! input, paged list, and pager.

use crate::state::spawn_discover_environment;
use crate::views::{AntiBluffMainWindow, PagerFacts, ui::*};
use gpui_kit::component::{Icon, input::Input};
use gpui_kit::{
    Context, Div, ParentElement as _, SharedString, Styled as _, div, prelude::FluentBuilder as _,
    px,
};

impl AntiBluffMainWindow {
    /// Watched folders: discover button, add-folder form, paged folder rows,
    /// and pager.
    pub(super) fn render_watched_folders_card(
        &self,
        scanning: bool,
        folders_total: usize,
        folders_window: PageWindow,
        watched_folders: &[SharedString],
        cx: &mut Context<Self>,
    ) -> Div {
        pane_group()
            .child(
                band_header()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .child(card_title(IconName::Folder, "Watched folders"))
                            .when(folders_total > 0, |h| {
                                h.child(chip_quiet(fmt_count(folders_total)))
                            }),
                    )
                    .child(
                        Button::new("settings-discover")
                            .label(if scanning {
                                "Scanning…"
                            } else {
                                "Find libraries"
                            })
                            .icon(Icon::new(IconName::RefreshCw))
                            .disabled(scanning)
                            .on_click(cx.listener(|this, _, _, cx| {
                                spawn_discover_environment(this.state.clone(), true);
                                cx.notify();
                            })),
                    ),
            )
            .child(divider())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(BTN_GAP))
                    .px(px(CARD_PAD))
                    .py(px(12.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.add_folder_input)),
                    )
                    .child(
                        Button::new("btn-add-folder")
                            .primary()
                            .label("Add folder")
                            .icon(Icon::new(IconName::Plus))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.add_watched_folder(cx);
                            })),
                    ),
            )
            .when(watched_folders.is_empty(), |d| {
                d.child(divider())
                    .child(empty_state(IconName::FolderOpen, "No watched folders yet"))
            })
            .children(watched_folders.iter().enumerate().map(|(offset, folder)| {
                let idx = folders_window.start + offset;
                self.render_folder_row(idx, folder.clone(), scanning, cx)
            }))
            .when(folders_window.page_count > 1, |d| {
                d.child(divider())
                    .child(div().px(px(CARD_PAD)).py(px(10.0)).child(self.list_pager(
                        PagerFacts {
                            id_base: "folder-page",
                            page: folders_window.page,
                            page_count: folders_window.page_count,
                            range_start: folders_window.start,
                            range_end: folders_window.end,
                            total: folders_total,
                        },
                        cx,
                        set_folder_page,
                    )))
            })
    }

    /// Appends the trimmed path from the add-folder input to watched folders
    /// and triggers rediscovery when new.
    fn add_watched_folder(&mut self, cx: &mut Context<Self>) {
        let folder = self.add_folder_val.trim().to_string();
        if folder.is_empty() {
            return;
        }
        let added = if let Ok(mut g) = self.state.lock() {
            if g.config.watched_folders.contains(&folder) {
                false
            } else {
                g.status_banner = format!("Added {folder}. Finding packages…");
                g.config.watched_folders.push(folder);
                g.save_config();
                self.folder_page = usize::MAX;
                true
            }
        } else {
            false
        };
        if added {
            self.persist_view();
            spawn_discover_environment(self.state.clone(), true);
        }
        cx.notify();
    }
}

/// Applies a pager click to the watched-folders list and persists the page.
fn set_folder_page(this: &mut AntiBluffMainWindow, page: usize) {
    this.folder_page = page;
    this.persist_view();
}
