//! The Appearance section in Settings: Light/Dark theme, UI font family, and font size.

use crate::views::colors::{ThemePreference, set_theme_mode, theme_mode};
use crate::views::{AntiBluffMainWindow, apply_antibluff_theme, ui::*};
use gpui_kit::component::Icon;
use gpui_kit::{Context, Div, ParentElement as _, SharedString, Styled as _, div, px, rgb};

impl AntiBluffMainWindow {
    /// Applies a theme change, invalidates cached page colors, persists, and repaints.
    fn apply_theme_choice(&mut self, mode: ThemePreference, cx: &mut Context<Self>) {
        if theme_mode() == mode {
            return;
        }
        set_theme_mode(mode);
        self.invalidate_appearance_caches();
        self.persist_view();
        apply_antibluff_theme(cx);
        cx.notify();
    }

    /// Applies a UI font family change, invalidates caches, persists, and repaints.
    fn apply_font_choice(&mut self, choice: FontChoice, cx: &mut Context<Self>) {
        if ui_font_choice() == choice {
            return;
        }
        set_ui_font(choice);
        self.invalidate_appearance_caches();
        self.persist_view();
        apply_antibluff_theme(cx);
        cx.notify();
    }

    /// Applies a base font size change (clamped to [`FONT_SIZE_MIN`]..=[`FONT_SIZE_MAX`]),
    /// persists, and repaints.
    fn apply_font_size(&mut self, size: f32, cx: &mut Context<Self>) {
        let clamped = size.clamp(FONT_SIZE_MIN, FONT_SIZE_MAX).round();
        if (base_font_size() - clamped).abs() < f32::EPSILON {
            return;
        }
        set_base_font_size(clamped);
        self.invalidate_appearance_caches();
        self.persist_view();
        apply_antibluff_theme(cx);
        cx.notify();
    }

    /// Resets typography (font family and base font size) back to shipped defaults.
    fn reset_typography(&mut self, cx: &mut Context<Self>) {
        set_ui_font(FontChoice::IbmPlexSans);
        set_base_font_size(FONT_SIZE_DEFAULT);
        self.invalidate_appearance_caches();
        self.persist_view();
        apply_antibluff_theme(cx);
        cx.notify();
    }

    /// Drops cached page snapshots so colors and sizes re-resolve cleanly.
    fn invalidate_appearance_caches(&mut self) {
        self.home_cache = None;
        self.inventory_cache = None;
        self.shield_cache = None;
    }

    /// Assembles the Appearance section: Theme card and Typography card.
    pub(super) fn render_appearance_pane(&self, cx: &mut Context<Self>) -> Div {
        let mode = theme_mode();
        let font = ui_font_choice();
        let size = base_font_size();
        let is_default_type =
            font == FontChoice::IbmPlexSans && (size - FONT_SIZE_DEFAULT).abs() < f32::EPSILON;

        div()
            .flex()
            .flex_col()
            .w_full()
            .child(self.render_theme_card(mode, cx))
            .child(divider())
            .child(self.render_typography_card(font, size, is_default_type, cx))
            .child(divider())
    }

    /// Light / Dark theme selector card.
    fn render_theme_card(&self, mode: ThemePreference, cx: &mut Context<Self>) -> Div {
        let theme_controls = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(BTN_GAP))
            .child({
                let mut btn = Button::new("btn-theme-dark")
                    .label("Dark")
                    .icon(Icon::new(IconName::Moon))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.apply_theme_choice(ThemePreference::Dark, cx);
                    }));
                if mode == ThemePreference::Dark {
                    btn = btn.selected();
                }
                btn
            })
            .child({
                let mut btn = Button::new("btn-theme-light")
                    .label("Light")
                    .icon(Icon::new(IconName::Sun))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.apply_theme_choice(ThemePreference::Light, cx);
                    }));
                if mode == ThemePreference::Light {
                    btn = btn.selected();
                }
                btn
            });

        pane_group()
            .child(
                band_header()
                    .child(card_title(IconName::Palette, "Theme"))
                    .child(label(mode.label())),
            )
            .child(divider())
            .child(self.setting_row(
                if mode == ThemePreference::Dark {
                    IconName::Moon
                } else {
                    IconName::Sun
                },
                "Color theme",
                "Switch between dark Terminal Pitch and warm Light paper",
                theme_controls,
            ))
    }

    /// Font family and font size controls with a live specimen preview.
    fn render_typography_card(
        &self,
        font: FontChoice,
        size: f32,
        is_default_type: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut font_buttons = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(BTN_GAP));
        for (idx, choice) in FontChoice::ALL.iter().enumerate() {
            let choice = *choice;
            let mut btn = Button::new(("btn-font-family", idx))
                .label(choice.label())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.apply_font_choice(choice, cx);
                }));
            if font == choice {
                btn = btn.selected();
            }
            font_buttons = font_buttons.child(btn);
        }

        let mut size_presets = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(BTN_GAP));
        for (idx, preset) in FONT_SIZE_PRESETS.iter().enumerate() {
            let preset = *preset;
            let active = (size - preset).abs() < 0.1;
            let mut btn = Button::new(("btn-font-size-preset", idx))
                .label(format!("{}px", preset as u32))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.apply_font_size(preset, cx);
                }));
            if active {
                btn = btn.selected();
            }
            size_presets = size_presets.child(btn);
        }

        let can_shrink = size > FONT_SIZE_MIN + 0.1;
        let can_grow = size < FONT_SIZE_MAX - 0.1;
        let stepper = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(
                Button::new("btn-font-smaller")
                    .icon(Icon::new(IconName::Minus))
                    .tooltip("Decrease font size")
                    .disabled(!can_shrink)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.apply_font_size(size - 1.0, cx);
                    })),
            )
            .child(
                div()
                    .min_w(px(48.0))
                    .text_center()
                    .font_family(FONT_MONO)
                    .text_size(px(fs_sm()))
                    .text_color(rgb(live().ink))
                    .child(SharedString::from(format!("{} px", size as u32))),
            )
            .child(
                Button::new("btn-font-larger")
                    .icon(Icon::new(IconName::Plus))
                    .tooltip("Increase font size")
                    .disabled(!can_grow)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.apply_font_size(size + 1.0, cx);
                    })),
            );

        let size_controls = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(BTN_GAP))
            .w_full()
            .child(size_presets)
            .child(stepper);

        pane_group()
            .child(
                band_header()
                    .child(card_title(IconName::ALargeSmall, "Typography"))
                    .child(
                        Button::new("btn-appearance-reset")
                            .ghost()
                            .label("Reset defaults")
                            .disabled(is_default_type)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.reset_typography(cx);
                            })),
                    ),
            )
            .child(divider())
            .child(setting_block(
                IconName::CaseSensitive,
                "Font family",
                "Applied across navigation, cards, tables, and review windows",
                font_buttons,
            ))
            .child(divider())
            .child(setting_block(
                IconName::ALargeSmall,
                "Font size",
                "Scales headings, labels, buttons, and body text proportionally",
                size_controls,
            ))
            .child(divider())
            .child(render_type_preview(font, size))
    }
}

/// Settings row variant whose control strip sits cleanly beneath its title and
/// scope, so multi-button groups wrap without squeezing labels at narrow widths.
fn setting_block(
    icon: IconName,
    title: impl Into<SharedString>,
    scope: impl Into<SharedString>,
    controls: Div,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .px(px(CARD_PAD))
        .py(px(14.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(14.0))
                .min_w_0()
                .child(icon_well(icon, 36.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .min_w_0()
                        .flex_1()
                        .child(row_title(title))
                        .child(muted(scope).truncate()),
                ),
        )
        .child(div().pl(px(50.0)).child(controls))
}

/// Live specimen showing the active font family, size scale, and palette.
fn render_type_preview(font: FontChoice, size: f32) -> Div {
    div()
        .px(px(CARD_PAD))
        .py(px(14.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .p(px(14.0))
                .rounded(px(ROW_RADIUS))
                .bg(rgb(live().canvas))
                .border_1()
                .border_color(rgb(live().hairline))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(label("Preview"))
                        .child(chip_quiet(format!("{} · {}px", font.label(), size as u32))),
                )
                .child(heading("Package audit summary").text_size(px(fs_md())))
                .child(
                    div()
                        .text_size(px(fs_base()))
                        .text_color(rgb(live().ink_soft))
                        .child("AntiBluff inspects install scripts, network calls, and dependency changes before execution."),
                ),
        )
}
