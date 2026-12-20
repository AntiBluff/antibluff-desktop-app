//! Every color in the app. Change a value here and every surface that uses
//! that role updates together.
//!
//! The palette is the website's, from its design system ("The Operator's Field
//! Manual"): warm Terminal Pitch panels (`#0B0A09`) and Warm Phosphor text
//! (`#EFE9DF`), punctuated by Safety Orange (`#FF7B00`) for primary actions and
//! Alert Vermilion (`#FF5A2E`) for high-risk findings. Every neutral step,
//! border, and muted tone is derived in `oklab` from Terminal Pitch and Warm
//! Phosphor without introducing cold grays.

/// Every color role the app paints with, as an `0xRRGGBB` value.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    // ── 60 %: the Terminal Pitch ramp, darkest to lightest ────────────────
    /// Navigation rail. Deepest warm pitch.
    pub sidebar: u32,
    /// Window background behind every card. Terminal Pitch (`#0B0A09`).
    pub canvas: u32,
    /// Primary card surface (`--ag-demo-well`: 5% Warm Phosphor in Pitch).
    pub card: u32,
    /// Nested surface inside a card (`--ag-demo-raised`: 11% Warm Phosphor).
    pub card_inner: u32,
    /// Hover / selected state on top of `card` or `card_inner` (16%).
    pub card_hover: u32,
    /// 1px separators and card borders (`--ag-panel-line`: 15% Warm Phosphor).
    pub hairline: u32,
    /// Stronger border for hovered / open controls (24% Warm Phosphor).
    pub outline: u32,

    // ── 30 %: text, the Warm Phosphor tiers ───────────────────────────────
    /// Primary text. Warm Phosphor (`#EFE9DF`).
    pub ink: u32,
    /// Secondary text: detail lines, values beside labels (84% in `oklab`).
    pub ink_soft: u32,
    /// Hints, captions, and quiet meta text (`--ag-panel-muted`: 64%).
    pub muted: u32,
    /// The quietest text: placeholders, disabled labels, blank-axis ticks (44%).
    pub faint: u32,

    // ── 10 %: neutral emphasis ──────────────────────────────────────────────
    /// Neutral emphasis: chart bars and the idle notice dot.
    pub accent: u32,
    /// Accent under the pointer.
    pub accent_hover: u32,
    /// Accent while pressed.
    pub accent_pressed: u32,
    /// Text and icons on an accent fill. Carbon Ink (`#0D0C0B`).
    pub on_accent: u32,

    // ── Signal: Safety Orange (`#FF7B00`) ─────────────────────────────────
    /// Lines, dots, active switches, and focus in Safety Orange.
    pub signal: u32,
    /// Signal lines and text while hovered.
    pub signal_hover: u32,
    /// Safety Orange surface that carries a label: primary CTA, checked switch.
    pub signal_fill: u32,
    /// Signal fill under the pointer (`82%` Orange mixed with Carbon Ink).
    pub signal_fill_hover: u32,
    /// Signal fill while pressed (`78%` Orange mixed with Carbon Ink).
    pub signal_fill_pressed: u32,
    /// Text and icons on a signal fill. Carbon Ink (`#0D0C0B`).
    pub on_signal: u32,

    // ── Semantic ───────────────────────────────────────────────────────────
    /// Clean verdicts, success states, and the LIVE dot.
    pub green: u32,
    /// High-risk findings, failures, and warnings: Alert Vermilion (`#FF5A2E`).
    pub red: u32,
}

use std::sync::atomic::{AtomicBool, Ordering};

/// User-selectable color theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemePreference {
    Dark,
    Light,
}

impl ThemePreference {
    /// Persisted string key.
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    /// Parse a persisted key; unknown values fall back to Dark.
    pub fn from_key(value: &str) -> Self {
        match value {
            "light" => Self::Light,
            _ => Self::Dark,
        }
    }

    /// Human-readable label shown in Settings.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

/// Active theme flag read lock-free by [`live`]. `true` = Dark, `false` = Light.
static DARK_MODE: AtomicBool = AtomicBool::new(true);

/// Switch the live palette to `mode`. Call [`super::apply_antibluff_theme`]
/// afterwards to sync `gpui_kit::Theme` and repaint open windows.
pub fn set_theme_mode(mode: ThemePreference) {
    DARK_MODE.store(mode == ThemePreference::Dark, Ordering::Relaxed);
}

/// Current live theme preference.
pub fn theme_mode() -> ThemePreference {
    if DARK_MODE.load(Ordering::Relaxed) {
        ThemePreference::Dark
    } else {
        ThemePreference::Light
    }
}

/// True when the dark palette is active.
pub fn is_dark_theme() -> bool {
    DARK_MODE.load(Ordering::Relaxed)
}

impl Palette {
    /// The dark palette ("The Operator's Field Manual"), matching `DESIGN.md`.
    pub const DEFAULT: Self = Self {
        sidebar: 0x070605,
        canvas: 0x0b0a09,
        card: 0x141211,
        card_inner: 0x1f1d1b,
        card_hover: 0x282724,
        hairline: 0x262523,
        outline: 0x383634,

        ink: 0xefe9df,
        ink_soft: 0xc5c0b8,
        muted: 0x938f89,
        faint: 0x64615c,

        accent: 0xefe9df,
        accent_hover: 0xcfcac1,
        accent_pressed: 0xb6b1a9,
        on_accent: 0x0d0c0b,

        signal: 0xff7b00,
        signal_hover: 0xff8a3a,
        signal_fill: 0xff7b00,
        signal_fill_hover: 0xce6514,
        signal_fill_pressed: 0xc46016,
        on_signal: 0x0d0c0b,

        green: 0x28c840,
        red: 0xff5a2e,
    };

    /// Warm light paper palette ("Daylight Field Manual") with WCAG-verified contrast.
    pub const LIGHT: Self = Self {
        sidebar: 0xfaf7f0,
        canvas: 0xf4f0e8,
        card: 0xfcfaf6,
        card_inner: 0xeee9df,
        card_hover: 0xe4ded2,
        hairline: 0xd8d0c3,
        outline: 0xbdb4a5,

        ink: 0x141210,
        ink_soft: 0x38342f,
        muted: 0x5c574f,
        faint: 0x8a8379,

        accent: 0x141210,
        accent_hover: 0x2c2824,
        accent_pressed: 0x3d3832,
        on_accent: 0xfaf8f4,

        signal: 0xc85500,
        signal_hover: 0xa84500,
        signal_fill: 0xff7b00,
        signal_fill_hover: 0xe66e00,
        signal_fill_pressed: 0xcc6100,
        on_signal: 0x0d0c0b,

        green: 0x147a38,
        red: 0xc83714,
    };
}

/// The palette every surface reads at render time.
pub fn live() -> Palette {
    if is_dark_theme() {
        Palette::DEFAULT
    } else {
        Palette::LIGHT
    }
}

/// `color` with an 8-bit alpha appended, for tinted chip backgrounds.
pub const fn with_alpha(color: u32, alpha: u8) -> u32 {
    (color << 8) | alpha as u32
}

#[cfg(test)]
mod tests {
    use super::Palette;

    /// WCAG relative luminance of an `0xRRGGBB` color.
    fn luminance(c: u32) -> f64 {
        let ch = |v: u32| {
            let v = v as f64 / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c >> 16 & 0xff) + 0.7152 * ch(c >> 8 & 0xff) + 0.0722 * ch(c & 0xff)
    }

    /// WCAG contrast ratio between two colors.
    fn contrast(a: u32, b: u32) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn surfaces_step_from_dark_to_light() {
        let p = Palette::DEFAULT;
        let steps = [p.sidebar, p.canvas, p.card, p.card_inner, p.card_hover];
        for w in steps.windows(2) {
            assert!(luminance(w[0]) < luminance(w[1]));
        }
    }

    /// WCAG AAA (7:1) for body text, AA (4.5:1) for muted text and for
    /// labels on the accent fill, on every surface text is painted over.
    #[test]
    fn text_is_legible_on_every_surface() {
        let p = Palette::DEFAULT;
        for surface in [p.canvas, p.card, p.card_inner, p.card_hover] {
            assert!(contrast(p.ink, surface) >= 7.0, "ink on {surface:06x}");
            assert!(
                contrast(p.ink_soft, surface) >= 7.0,
                "ink_soft on {surface:06x}"
            );
            assert!(contrast(p.muted, surface) >= 4.5, "muted on {surface:06x}");
        }
        for fill in [p.accent, p.accent_hover, p.accent_pressed] {
            assert!(
                contrast(p.on_accent, fill) >= 4.5,
                "on_accent on {fill:06x}"
            );
        }
        for fill in [p.signal_fill, p.signal_fill_hover, p.signal_fill_pressed] {
            assert!(
                contrast(p.on_signal, fill) >= 4.5,
                "on_signal on {fill:06x}"
            );
        }
        assert!(contrast(p.accent, p.canvas) >= 4.5);
    }

    /// Carbon Ink sits on Safety Orange at 7.5:1, and Alert Vermilion clears AA
    /// on Terminal Pitch and raised cards.
    #[test]
    fn the_alarm_and_caution_contrasts_match_the_style_guide() {
        let p = Palette::DEFAULT;
        let ink_on_orange = contrast(p.on_signal, p.signal_fill);
        assert!(ink_on_orange >= 7.0, "{ink_on_orange}");
        let red_on_pitch = contrast(p.red, p.canvas);
        assert!(red_on_pitch >= 4.5, "{red_on_pitch}");
        let red_on_card = contrast(p.red, p.card);
        assert!(red_on_card >= 4.5, "{red_on_card}");
    }

    #[test]
    fn light_palette_surfaces_and_contrasts_are_legible() {
        let p = Palette::LIGHT;
        assert!(luminance(p.card) > luminance(p.canvas));
        assert!(luminance(p.canvas) > luminance(p.card_inner));
        assert!(luminance(p.card_inner) > luminance(p.card_hover));

        for surface in [p.canvas, p.card, p.card_inner, p.card_hover] {
            assert!(contrast(p.ink, surface) >= 7.0, "ink on {surface:06x}");
            assert!(
                contrast(p.ink_soft, surface) >= 7.0,
                "ink_soft on {surface:06x}"
            );
            assert!(contrast(p.muted, surface) >= 4.5, "muted on {surface:06x}");
        }
        for fill in [p.accent, p.accent_hover, p.accent_pressed] {
            assert!(
                contrast(p.on_accent, fill) >= 4.5,
                "on_accent on {fill:06x}"
            );
        }
        for fill in [p.signal_fill, p.signal_fill_hover, p.signal_fill_pressed] {
            assert!(
                contrast(p.on_signal, fill) >= 4.5,
                "on_signal on {fill:06x}"
            );
        }
        assert!(contrast(p.red, p.canvas) >= 4.5);
        assert!(contrast(p.red, p.card) >= 4.5);
        assert!(contrast(p.green, p.canvas) >= 4.5);
    }
}
