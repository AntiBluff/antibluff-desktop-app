//! AntiBluff theme: the website's Operator's Field Manual palette — Terminal
//! Pitch panels cut by Safety Orange (or the warm paper Light palette) — applied
//! to the GPUI Kit theme. Squarer 8px/12px hardware-tooled corners, no shadows;
//! hairlines carry every boundary.

use antibluff_ipc::PersistedUi;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, SharedString, px, rgb};

use super::colors::{ThemePreference, set_theme_mode, theme_mode};
use super::ui::{
    CARD_RADIUS, CTRL_RADIUS, FONT_MONO, FontChoice, fs_base, live, set_base_font_size,
    set_resolved_system_font, set_ui_font, ui_font_choice,
};

/// Seed the live theme, font family, and font size from persisted UI state
/// before opening or painting windows.
pub fn init_appearance_from_ui(ui: &PersistedUi) {
    set_theme_mode(ThemePreference::from_key(&ui.theme_mode));
    set_ui_font(FontChoice::from_key(&ui.font_family));
    set_base_font_size(ui.font_size);
}

/// Apply the current live theme mode, font family, and font size to GPUI Kit
/// and repaint all open windows.
pub fn apply_antibluff_theme(cx: &mut App) {
    let mode = match theme_mode() {
        ThemePreference::Dark => ThemeMode::Dark,
        ThemePreference::Light => ThemeMode::Light,
    };
    Theme::change(mode, None, cx);
    paint_theme(cx);
    if ui_font_choice() == FontChoice::System {
        let resolved = Theme::global(cx).font_family.clone();
        set_resolved_system_font(resolved);
    }
}

/// Maps the palette onto the GPUI Kit theme tokens its components read.
fn paint_theme(cx: &mut App) {
    let p = live();
    let chosen_font = ui_font_choice();
    let chosen_size = fs_base();
    Theme::update(cx, |t| {
        t.font_family = SharedString::from(chosen_font.gpui_family());
        t.font_size = px(chosen_size);
        t.mono_font_family = SharedString::from(FONT_MONO);
        t.mono_font_size = px(chosen_size);
        t.radius = px(CTRL_RADIUS);
        t.radius_lg = px(CARD_RADIUS);
        t.shadow = false;
        t.focus_ring = false;

        t.background = rgb(p.canvas).into();
        t.foreground = rgb(p.ink).into();
        t.border = rgb(p.hairline).into();
        // Input border, and (at 70%) the input fill.
        t.input = rgb(p.outline).into();
        t.muted = rgb(p.card_inner).into();
        t.muted_foreground = rgb(p.muted).into();
        t.ring = rgb(p.signal).into();
        t.caret = rgb(p.signal).into();
        t.selection = rgb(p.card_hover).into();

        t.primary = rgb(p.signal_fill).into();
        t.primary_hover = rgb(p.signal_fill_hover).into();
        t.primary_active = rgb(p.signal_fill_pressed).into();
        t.primary_foreground = rgb(p.on_signal).into();

        t.button = rgb(p.card_inner).into();
        t.button_hover = rgb(p.card_hover).into();
        t.button_active = rgb(p.card_hover).into();
        t.button_foreground = rgb(p.ink).into();

        t.button_primary = rgb(p.signal_fill).into();
        t.button_primary_hover = rgb(p.signal_fill_hover).into();
        t.button_primary_active = rgb(p.signal_fill_pressed).into();
        t.button_primary_foreground = rgb(p.on_signal).into();

        t.secondary = rgb(p.card_inner).into();
        t.secondary_hover = rgb(p.card_hover).into();
        t.secondary_active = rgb(p.card_hover).into();
        t.secondary_foreground = rgb(p.ink).into();

        t.button_secondary = rgb(p.card_inner).into();
        t.button_secondary_hover = rgb(p.card_hover).into();
        t.button_secondary_active = rgb(p.card_hover).into();
        t.button_secondary_foreground = rgb(p.ink).into();

        t.accent = rgb(p.card_hover).into();
        t.accent_foreground = rgb(p.ink).into();

        t.sidebar = rgb(p.card).into();
        t.sidebar_border = rgb(p.hairline).into();
        t.sidebar_foreground = rgb(p.ink).into();
        t.sidebar_accent = rgb(p.card_hover).into();
        t.sidebar_accent_foreground = rgb(p.ink).into();
        t.sidebar_primary = rgb(p.signal_fill).into();
        t.sidebar_primary_foreground = rgb(p.on_signal).into();

        t.popover = rgb(p.card_inner).into();
        t.popover_foreground = rgb(p.ink).into();
        t.list_hover = rgb(p.card_hover).into();
        t.list_active = rgb(p.card_inner).into();

        t.link = rgb(p.ink).into();
        t.link_hover = rgb(p.signal).into();
        t.success = rgb(p.green).into();
        t.danger = rgb(p.red).into();
        // Caution red is the app's only "review this" hue, so the kit's
        // warning token shares it.
        t.warning = rgb(p.red).into();

        // The checked track is `primary` (the hazard fill), so the thumb is
        // `on_signal`, black — the colour for anything drawn on that fill.
        // The unchecked track is `faint`, mid-grey, dark enough that the
        // same black thumb still reads on it while the track shows against
        // a card.
        t.switch = rgb(p.faint).into();
        t.switch_thumb = rgb(p.on_signal).into();
        t.progress_bar = rgb(p.signal).into();
        t.slider_bar = rgb(p.signal).into();
        t.slider_thumb = rgb(p.ink).into();

        // Chart series, in the order a chart reaches for them when it is not
        // given a colour: the neutral tiers first, then the alarm and the
        // status hues — all from the closed palette.
        t.chart_1 = rgb(p.ink_soft).into();
        t.chart_2 = rgb(p.accent).into();
        t.chart_3 = rgb(p.signal).into();
        t.chart_4 = rgb(p.green).into();
        t.chart_5 = rgb(p.red).into();
        t.chart_grid = rgb(p.hairline).into();

        t.title_bar = rgb(p.sidebar).into();
        t.status_bar = rgb(p.sidebar).into();

        t.scrollbar = gpui_kit::transparent_black();
        t.scrollbar_thumb = rgb(p.muted).into();
        t.scrollbar_thumb_hover = rgb(p.ink_soft).into();
    });
}
