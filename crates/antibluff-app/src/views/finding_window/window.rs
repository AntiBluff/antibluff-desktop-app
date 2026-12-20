//! The finding-review window root, lifecycle, excerpt loading, and keyboard
//! navigation.

use gpui_kit::{
    App, AppContext as _, Bounds, Context, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Render, ScrollHandle, Styled as _, TitlebarOptions, Window,
    WindowBounds, WindowOptions, div, px, rgb, size,
};

use antibluff_ipc::{DiscoveredItem, DiscoveredKind};

use crate::open_finding::open_finding;
use crate::state::SharedAppState;
use crate::views::apply_antibluff_theme;
use crate::views::ui::{font_ui, fs_base, live, verdict_meta};

use super::places::unique_review_locations;
use super::vm::{
    CodeRequest, CodeState, ReviewFinding, ReviewLocation, arrow_delta, lead_index, stepped_index,
};

/// The window root for one package under review: its findings, the selected
/// row, and the notice line.
pub struct FindingReview {
    pub(super) state: SharedAppState,
    pub(super) kind: DiscoveredKind,
    pub(super) scan_spec: String,
    pub(super) name: String,
    pub(super) version: String,
    pub(super) locations: Vec<ReviewLocation>,
    pub(super) verdict_label: &'static str,
    pub(super) verdict_color: u32,
    pub(super) can_mark_safe: bool,
    pub(super) marked_safe: bool,
    pub(super) findings: Vec<ReviewFinding>,
    pub(super) selected: usize,
    pub(super) notice: Option<String>,
    /// Receives Up and Down for the whole window, including after a click in the list.
    pub(super) focus_handle: FocusHandle,
    /// Issue list. Rows are its direct children so Up and Down can scroll the current one into view.
    pub(super) list_scroll: ScrollHandle,
    pub(super) took_focus: bool,
}

/// Open the floating review window for one discovered item; an item with no
/// findings is skipped. A failure to open lands on the main status banner.
pub fn open_block_window(state: SharedAppState, item: DiscoveredItem, cx: &mut App) {
    if item.findings.is_empty() {
        return;
    }
    let title = format!("{} {}", item.name, item.version);
    let state_for_window = state.clone();
    let bounds = Bounds::centered(None, size(px(980.0), px(680.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(800.0), px(520.0))),
        titlebar: Some(TitlebarOptions {
            title: Some(title.clone().into()),
            ..Default::default()
        }),
        focus: true,
        show: true,
        is_resizable: true,
        is_minimizable: true,
        ..Default::default()
    };
    if let Err(err) = gpui_kit::open_window(options, cx, move |window, cx| {
        apply_antibluff_theme(cx);
        window.set_window_title(&title);
        cx.new(|cx| {
            let review = FindingReview::from_item(state_for_window, item, cx);
            review.list_scroll.scroll_to_item(review.selected);
            review.load_excerpts(cx);
            review
        })
    }) && let Ok(mut guard) = state.lock()
    {
        guard.status_banner = format!("Failed to open the finding window: {err}");
    }
}

impl FindingReview {
    /// Build the window state from one scanned item: verdict chip, deduplicated
    /// installs, the findings, and the lead row already selected.
    fn from_item(state: SharedAppState, item: DiscoveredItem, cx: &mut Context<Self>) -> Self {
        let (verdict_color, verdict_label) = match item.effective_verdict().as_deref() {
            Some(verdict) => verdict_meta(verdict),
            None => (live().faint, "Not scanned"),
        };
        let marked_safe = item.last_verdict.as_deref() == Some("MARKED_SAFE");
        let can_mark_safe = !marked_safe
            && item
                .content_hash
                .as_deref()
                .is_some_and(|hash| !hash.is_empty());
        let selected = lead_index(&item.findings);
        let findings: Vec<ReviewFinding> = item
            .findings
            .iter()
            .map(|finding| ReviewFinding::from_dto(&item.location_path, finding))
            .collect();
        let locations = unique_review_locations(&item);
        Self {
            state,
            kind: item.kind,
            scan_spec: item.scan_spec,
            name: item.name,
            version: item.version,
            locations,
            verdict_label,
            verdict_color,
            can_mark_safe,
            marked_safe,
            findings,
            selected,
            notice: None,
            focus_handle: cx.focus_handle(),
            list_scroll: ScrollHandle::new(),
            took_focus: false,
        }
    }

    /// Move the highlighted issue by `delta` rows. The list follows, and the
    /// detail pane is keyed on the selection so it opens at the top.
    fn move_selection(&mut self, delta: isize) -> bool {
        let Some(next) = stepped_index(self.selected, self.findings.len(), delta) else {
            return false;
        };
        self.selected = next;
        self.list_scroll.scroll_to_item(next);
        true
    }

    /// The finding the detail pane shows, when the list is not empty.
    pub(super) fn selected_finding(&self) -> Option<&ReviewFinding> {
        self.findings.get(self.selected)
    }

    /// Reads every excerpt off the UI thread, the selected finding first so
    /// the window opens on the lead issue and fills in from there.
    fn load_excerpts(&self, cx: &mut Context<Self>) {
        let selected = self.selected;
        let order = std::iter::once(selected)
            .chain((0..self.findings.len()).filter(move |index| *index != selected));
        let requests: Vec<(usize, CodeRequest)> = order
            .filter_map(|index| {
                self.findings
                    .get(index)
                    .map(|finding| (index, finding.request.clone()))
            })
            .collect();
        cx.spawn(async move |this, cx| {
            for (index, request) in requests {
                let loaded = cx
                    .background_executor()
                    .spawn(async move { request.load() })
                    .await;
                let alive = this.update(cx, |this, cx| {
                    if let Some(finding) = this.findings.get_mut(index) {
                        finding.code = CodeState::Ready(loaded);
                    }
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Open the selected finding's installed file at the reported line; the
    /// outcome (or the lack of a source path) becomes the notice line.
    pub(super) fn open_in_editor(&mut self) {
        let Some(finding) = self.selected_finding() else {
            return;
        };
        let Some(relative) = finding.relative_path.clone() else {
            self.notice = Some("This issue has no source line.".to_string());
            return;
        };
        let line = finding.start_line;
        let root = finding.source_root.clone();
        self.notice = Some(
            match open_finding(std::path::Path::new(&root), &relative, line) {
                Ok(opened) => format!("Opened {opened}"),
                Err(err) => err,
            },
        );
    }
}

impl Render for FindingReview {
    /// The window layout: header bar, the issue column when there is more than
    /// one finding, and the detail pane for the selected one.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.took_focus {
            self.took_focus = true;
            cx.on_next_frame(window, |this, window, cx| {
                this.focus_handle.focus(window, cx);
            });
        }

        div()
            .id("finding-review")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                let Some(delta) = arrow_delta(event) else {
                    return;
                };
                cx.stop_propagation();
                if this.move_selection(delta) {
                    cx.notify();
                }
            }))
            .font_family(font_ui())
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(live().canvas))
            .text_color(rgb(live().ink))
            .text_size(px(fs_base()))
            .child(self.render_header(cx))
            .child(self.render_body(cx))
    }
}
