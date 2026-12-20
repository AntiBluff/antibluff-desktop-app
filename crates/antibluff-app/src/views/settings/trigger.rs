//! Models dropdown trigger button, popover wiring, and model pick handler.

use super::super::{AntiBluffMainWindow, ui::*};
use super::catalog::{ModelSlot, start_model_fetch};
use super::menu::{ModelsMenuContext, models_menu};
use gpui_kit::component::popover::{Popover, PopoverState};
use gpui_kit::component::{Icon, Selectable, Sizable as _};
use gpui_kit::{
    App, ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Styled as _, WeakEntity, Window, div, px, rgb,
};

impl AntiBluffMainWindow {
    /// The Models dropdown for one auditor: a trigger button opening a popover
    /// that lists the provider's models. Opening it starts a fetch when one is
    /// due — a key is present (or the endpoint is loopback) and the catalog on
    /// file was not fetched for this exact endpoint+key — and picking a model
    /// writes it into the form. The listing routes are derived from the
    /// configured base and the Jev protocol (see `models_candidate_urls`).
    pub(super) fn models_popover(&self, slot: ModelSlot, cx: &mut Context<Self>) -> Popover {
        let state = self.state.clone();
        let (protocol, url, key, current) = match slot {
            ModelSlot::Jev => (
                self.jev_protocol_val.trim().to_string(),
                self.jev_url_val.clone(),
                self.jev_key_val.clone(),
                self.jev_model_val.clone(),
            ),
            ModelSlot::Llm => (
                String::new(),
                self.llm_url_val.clone(),
                self.llm_key_val.clone(),
                self.llm_model_val.clone(),
            ),
        };
        // The key field's text as the auditors see it: blank is no key, and a
        // loopback endpoint without one is still askable.
        let key = Some(key).filter(|key: &String| !key.trim().is_empty());
        let view = cx.entity().downgrade();
        Popover::new(slot.popover_id())
            .appearance(false)
            .overlay_closable(true)
            .trigger(ModelsTrigger::new())
            .content(move |_, _, pop_cx| {
                let popover = pop_cx.entity().downgrade();
                // Opening the dropdown is the natural moment to ask the
                // provider for its list: the fetch runs on a background
                // thread and lands in the shared catalog this render reads.
                let (ids, status) = {
                    let Ok(mut guard) = state.lock() else {
                        return models_menu(ModelsMenuContext {
                            slot,
                            ids: Vec::new(),
                            status: Some("The app state is busy".to_string()),
                            protocol: protocol.clone(),
                            url: url.clone(),
                            key: key.clone(),
                            current: current.clone(),
                            state: state.clone(),
                            view: view.clone(),
                            popover: popover.clone(),
                        });
                    };
                    let catalog = slot.catalog(&mut guard);
                    start_model_fetch(catalog, &state, slot, &protocol, &url, &key, false);
                    (catalog.ids.clone(), catalog.status.clone())
                };
                models_menu(ModelsMenuContext {
                    slot,
                    ids,
                    status,
                    protocol: protocol.clone(),
                    url: url.clone(),
                    key: key.clone(),
                    current: current.clone(),
                    state: state.clone(),
                    view: view.clone(),
                    popover: popover.clone(),
                })
            })
    }
}

/// The Models button that opens one model dropdown. A plain div is not
/// enough: [`Popover::trigger`] requires a `Selectable` element it can toggle
/// and tint, the same contract the inventory filter headers implement.
#[derive(IntoElement)]
struct ModelsTrigger {
    open: bool,
}

impl ModelsTrigger {
    /// Creates the trigger with the popover closed; the popover sets the open flag.
    fn new() -> Self {
        Self { open: false }
    }
}

impl Selectable for ModelsTrigger {
    fn selected(self, selected: bool) -> Self {
        self.open(selected)
    }

    fn is_selected(&self) -> bool {
        self.open
    }

    fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    fn is_open(&self) -> bool {
        self.open
    }
}

impl RenderOnce for ModelsTrigger {
    /// A quiet small button: "Models" and a chevron, tinted while the dropdown
    /// is open. The same height as the input it sits beside, so the row
    /// stays flush.
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .h(px(BTN_H))
            .px(px(10.0))
            .rounded(px(CHIP_RADIUS))
            .border_1()
            .border_color(rgb(live().outline))
            .bg(rgb(if self.open {
                live().card_hover
            } else {
                live().card
            }))
            .cursor_pointer()
            .text_size(px(fs_sm()))
            .whitespace_nowrap()
            .text_color(rgb(if self.open {
                live().ink
            } else {
                live().ink_soft
            }))
            .hover(|row| row.bg(rgb(live().card_hover)).text_color(rgb(live().ink)))
            .child("Models")
            .child(Icon::new(IconName::ChevronDown).small())
    }
}

/// Writes one picked model into its form fields and dismisses the popover.
/// Runs through the main window's entity, like the inventory menu picks.
pub(super) fn pick_model(
    view: WeakEntity<AntiBluffMainWindow>,
    popover: WeakEntity<PopoverState>,
    slot: ModelSlot,
    model: String,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |_, window, cx| {
        if let Some(view) = view.upgrade() {
            view.update(cx, |this, cx| {
                match slot {
                    ModelSlot::Jev => {
                        this.jev_model_val = model.clone();
                        this.jev_model_input
                            .update(cx, |input, cx| input.set_value(model.clone(), window, cx));
                    }
                    ModelSlot::Llm => {
                        this.llm_model_val = model.clone();
                        this.llm_model_input
                            .update(cx, |input, cx| input.set_value(model.clone(), window, cx));
                    }
                }
                cx.notify();
            });
        }
        if let Some(popover) = popover.upgrade() {
            popover.update(cx, |state, cx| state.dismiss(window, cx));
        }
    }
}
