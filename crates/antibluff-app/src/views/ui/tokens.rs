//! Design tokens: the type scale, layout constants, fonts, and pagination window.

use std::sync::RwLock;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};

use gpui_kit::SharedString;

/// Label face, shared with the website: short caps only — nav, chips, column
/// titles, and metadata.
pub const FONT_MONO: &str = "IBM Plex Mono";

/// Minimum user-selectable base font size in px.
pub const FONT_SIZE_MIN: f32 = 11.0;
/// Maximum user-selectable base font size in px.
pub const FONT_SIZE_MAX: f32 = 18.0;
/// Default base font size in px.
pub const FONT_SIZE_DEFAULT: f32 = 13.0;
/// Quick-pick font size presets shown in Settings.
pub const FONT_SIZE_PRESETS: [f32; 5] = [12.0, 13.0, 14.0, 15.0, 16.0];

/// User-selectable UI font family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FontChoice {
    IbmPlexSans = 0,
    Tektur = 1,
    IbmPlexMono = 2,
    System = 3,
}

impl FontChoice {
    /// All selectable UI fonts in Settings display order.
    pub const ALL: [Self; 4] = [
        Self::IbmPlexSans,
        Self::Tektur,
        Self::IbmPlexMono,
        Self::System,
    ];

    /// Persisted string key.
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::IbmPlexSans => "ibm_plex_sans",
            Self::Tektur => "tektur",
            Self::IbmPlexMono => "ibm_plex_mono",
            Self::System => "system",
        }
    }

    /// Parse a persisted key; unknown values fall back to IBM Plex Sans.
    pub fn from_key(value: &str) -> Self {
        match value {
            "tektur" => Self::Tektur,
            "ibm_plex_mono" => Self::IbmPlexMono,
            "system" => Self::System,
            _ => Self::IbmPlexSans,
        }
    }

    /// Human-readable label shown in Settings.
    pub const fn label(self) -> &'static str {
        match self {
            Self::IbmPlexSans => "IBM Plex Sans",
            Self::Tektur => "Tektur",
            Self::IbmPlexMono => "IBM Plex Mono",
            Self::System => "System UI",
        }
    }

    /// Raw GPUI font family name passed to `Theme` before system resolution.
    pub const fn gpui_family(self) -> &'static str {
        match self {
            Self::IbmPlexSans => "IBM Plex Sans",
            Self::Tektur => "Tektur",
            Self::IbmPlexMono => "IBM Plex Mono",
            Self::System => ".SystemUIFont",
        }
    }

    const fn from_u8(val: u8) -> Self {
        match val {
            1 => Self::Tektur,
            2 => Self::IbmPlexMono,
            3 => Self::System,
            _ => Self::IbmPlexSans,
        }
    }
}

static ACTIVE_FONT: AtomicU8 = AtomicU8::new(FontChoice::IbmPlexSans as u8);
static ACTIVE_FONT_SIZE_BITS: AtomicU32 = AtomicU32::new(FONT_SIZE_DEFAULT.to_bits());
static RESOLVED_SYSTEM_FONT: RwLock<Option<SharedString>> = RwLock::new(None);

/// Select the active UI font family.
pub fn set_ui_font(choice: FontChoice) {
    ACTIVE_FONT.store(choice as u8, Ordering::Relaxed);
}

/// Active UI font preference.
pub fn ui_font_choice() -> FontChoice {
    FontChoice::from_u8(ACTIVE_FONT.load(Ordering::Relaxed))
}

/// Record the installed system font family resolved by `gpui_kit::Theme`.
pub fn set_resolved_system_font(family: SharedString) {
    if let Ok(mut guard) = RESOLVED_SYSTEM_FONT.write() {
        *guard = Some(family);
    }
}

/// Clamp and store the active base font size in px.
pub fn set_base_font_size(size: f32) {
    let clamped = if size.is_finite() {
        size.clamp(FONT_SIZE_MIN, FONT_SIZE_MAX).round()
    } else {
        FONT_SIZE_DEFAULT
    };
    ACTIVE_FONT_SIZE_BITS.store(clamped.to_bits(), Ordering::Relaxed);
}

/// Active base font size in px.
pub fn base_font_size() -> f32 {
    f32::from_bits(ACTIVE_FONT_SIZE_BITS.load(Ordering::Relaxed))
}

/// Active reading UI font family.
pub fn font_ui() -> SharedString {
    match ui_font_choice() {
        FontChoice::IbmPlexSans => SharedString::new_static("IBM Plex Sans"),
        FontChoice::Tektur => SharedString::new_static("Tektur"),
        FontChoice::IbmPlexMono => SharedString::new_static("IBM Plex Mono"),
        FontChoice::System => RESOLVED_SYSTEM_FONT
            .read()
            .ok()
            .and_then(|g| g.clone())
            .unwrap_or_else(|| SharedString::new_static(".SystemUIFont")),
    }
}

/// Active display font family (follows the chosen UI font).
pub fn font_display() -> SharedString {
    font_ui()
}

/// Scale any base-13px pixel value proportionally to the active base font size.
pub fn scale_px(base_13: f32) -> f32 {
    (base_13 * (base_font_size() / FONT_SIZE_DEFAULT)).round()
}

/// Dynamic type-scale getters tracking [`base_font_size`].
pub fn fs_xs() -> f32 {
    scale_px(FS_XS).max(9.0)
}
pub fn fs_sm() -> f32 {
    scale_px(FS_SM).max(10.0)
}
pub fn fs_base() -> f32 {
    base_font_size()
}
pub fn fs_md() -> f32 {
    scale_px(FS_MD)
}
pub fn fs_lg() -> f32 {
    scale_px(FS_LG)
}
pub fn fs_title() -> f32 {
    scale_px(FS_TITLE)
}
pub fn fs_stat() -> f32 {
    scale_px(FS_STAT)
}
/// Asset path of the brand mark, served by `AppAssets`.
pub const BRAND_MARK_PATH: &str = "brand/antibluff-mark.svg";
/// Asset path of the VS Code mark (the official "fish" silhouette, monochrome so the
/// row's text colour paints it), served by `AppAssets`.
pub const VSCODE_MARK_PATH: &str = "brand/vscode-mark.svg";
/// Asset path of the Cursor mark (the official arrow silhouette with the chevron fold,
/// monochrome so the row's text colour paints it), served by `AppAssets`.
pub const CURSOR_MARK_PATH: &str = "brand/cursor-mark.svg";
/// Asset paths of the remaining ecosystem brand marks, served by `AppAssets`.
pub const NPM_MARK_PATH: &str = "brand/npm-mark.svg";
pub const PYPI_MARK_PATH: &str = "brand/pypi-mark.svg";
pub const HOMEBREW_MARK_PATH: &str = "brand/homebrew-mark.svg";
pub const OBSIDIAN_MARK_PATH: &str = "brand/obsidian-mark.svg";
pub const ZSH_MARK_PATH: &str = "brand/zsh-mark.svg";
pub const INSOMNIA_MARK_PATH: &str = "brand/insomnia-mark.svg";
pub const FIGMA_MARK_PATH: &str = "brand/figma-mark.svg";
pub const RAYCAST_MARK_PATH: &str = "brand/raycast-mark.svg";
pub const NEOVIM_MARK_PATH: &str = "brand/neovim-mark.svg";
pub const COMFYUI_MARK_PATH: &str = "brand/comfyui-mark.svg";

// ── Type scale (px) ─────────────────────────────────────────────────────────
//
// Seven steps. Body copy sits at 13; anything smaller is a label, anything
// larger is a title or a figure. The face carries hierarchy: copy is Tektur,
// short labels are Share Tech Mono caps, titles and figures are Tektur heavy.

/// Labels, chips, captions.
pub const FS_XS: f32 = 11.0;
/// Secondary copy and sublines.
pub const FS_SM: f32 = 12.0;
/// Row titles, card titles.
pub const FS_MD: f32 = 14.0;
/// Hero sentence, identity name.
pub const FS_LG: f32 = 18.0;
/// Page titles and the greeting.
pub const FS_TITLE: f32 = 22.0;
/// Figures.
pub const FS_STAT: f32 = 26.0;

// ── Layout constants ────────────────────────────────────────────────────────
//
// Squarer, hardware-tooled geometry matching `DESIGN.md`: 12px cards, 8px
// interactive controls, and 6px inset chips and rows, separated by 1px
// hairlines rather than drop shadows.

/// Horizontal padding between the window's side edges and the page content.
pub const CONTENT_X: f32 = 28.0;
/// Vertical padding between the window's top edge and the page content.
pub const CONTENT_Y: f32 = 24.0;
/// Width the sidebar opens at; also `Pane::Sidebar`'s default.
pub const SIDEBAR_W: f32 = 220.0;
/// Vertical gap between the cards stacked on a page.
pub const SECTION_GAP: f32 = 14.0;
/// Corner radius of a card (`12px` per `DESIGN.md`); the theme's `radius_lg` follows it.
pub const CARD_RADIUS: f32 = 12.0;
/// Inner padding of a card, and the side padding of rows that run to its edges.
pub const CARD_PAD: f32 = 18.0;
/// Corner radius of a list row (`6px` inset).
pub const ROW_RADIUS: f32 = 6.0;
/// Corner radius of a control tile: buttons, icon wells, kind marks, chart bars (`8px`).
pub const CTRL_RADIUS: f32 = 8.0;
/// Corner radius of a chip (`6px` inset).
pub const CHIP_RADIUS: f32 = 6.0;

/// Rows painted for one page of a scrolling list. GPUI lays out every child
/// of the page scroller, so a few hundred rows makes wheel scrolling hitch.
pub const LIST_PAGE_SIZE: usize = 40;

/// One page of a windowed list: the page's index, how many pages the list
/// spans, and the half-open row range `start..end` to paint.
#[derive(Clone, Copy)]
pub struct PageWindow {
    pub page: usize,
    pub page_count: usize,
    pub start: usize,
    pub end: usize,
}

/// Row window for page `page` of a `len`-row list: the page index clamped
/// onto the last page, the page count (never zero), and the rows to paint.
pub fn page_window(len: usize, page: usize, page_size: usize) -> PageWindow {
    let page_size = page_size.max(1);
    let page_count = len.div_ceil(page_size).max(1);
    let page = page.min(page_count - 1);
    let start = page * page_size;
    PageWindow {
        page,
        page_count,
        start,
        end: (start + page_size).min(len),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_choice_round_trips_and_unknown_defaults_to_ibm_plex_sans() {
        for choice in FontChoice::ALL {
            assert_eq!(FontChoice::from_key(choice.as_key()), choice);
        }
        assert_eq!(FontChoice::from_key("unknown"), FontChoice::IbmPlexSans);
    }
}
