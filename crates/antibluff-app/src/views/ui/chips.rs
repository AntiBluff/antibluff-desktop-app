//! Chips, dots, monograms, and the ecosystem icon map.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, IconNamed};
use gpui_kit::{
    Animation, AnimationExt as _, Div, ElementId, IntoElement, ParentElement as _, SharedString,
    SpringAnimation, SpringConfig, Styled as _, Transformation, div, ease_in_out, percentage, px,
    rgb, rgba,
};

use crate::scan_runtime::ScanTargetPhase;
use crate::views::colors::{live, with_alpha};

use super::text::{caps, title_case};
use super::tokens::{
    CHIP_RADIUS, COMFYUI_MARK_PATH, CTRL_RADIUS, CURSOR_MARK_PATH, FIGMA_MARK_PATH, FONT_MONO,
    HOMEBREW_MARK_PATH, INSOMNIA_MARK_PATH, NEOVIM_MARK_PATH, NPM_MARK_PATH, OBSIDIAN_MARK_PATH,
    PYPI_MARK_PATH, RAYCAST_MARK_PATH, VSCODE_MARK_PATH, ZSH_MARK_PATH, fs_xs,
};
use super::vocab::{severity_color, verdict_meta};

/// Small coloured dot used for status.
pub fn dot(color: u32) -> Div {
    div()
        .flex_shrink_0()
        .size(px(7.0))
        .rounded_full()
        .bg(rgb(color))
}

/// The one label in the app: coloured dot and short caps in a neutral 1px
/// box. Status, severity, and category all use it. Colour lives in the dot
/// only; a filled or coloured box is a button, never a label.
pub fn status_chip(color: u32, label: impl Into<gpui_kit::SharedString>) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(7.0))
        .flex_shrink_0()
        .h(px(24.0))
        .px(px(9.0))
        .rounded(px(CHIP_RADIUS))
        .border_1()
        .border_color(rgb(live().outline))
        .font_family(FONT_MONO)
        .text_size(px(fs_xs()))
        .text_color(rgb(live().ink_soft))
        .whitespace_nowrap()
        .child(dot(color))
        .child(caps(label))
}

/// Neutral chip for a bare count: muted caps, no dot. Same box as
/// [`status_chip`], so the two can sit in one row.
pub fn chip_quiet(label: impl Into<gpui_kit::SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .h(px(24.0))
        .px(px(9.0))
        .rounded(px(CHIP_RADIUS))
        .border_1()
        .border_color(rgb(live().outline))
        .font_family(FONT_MONO)
        .text_size(px(fs_xs()))
        .text_color(rgb(live().muted))
        .whitespace_nowrap()
        .child(caps(label))
}

/// Row icon for an inventory source: each named ecosystem uses its embedded
/// brand silhouette (`brand/*-mark.svg` in [`crate::assets::AppAssets`]), while
/// multi-browser Extensions uses Lucide's `Puzzle`. Every icon is painted with
/// its brand colour from [`kind_color`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KindIcon {
    /// A glyph from the shared Lucide icon set.
    Icon(IconName),
    /// Embedded monochrome brand mark SVG path.
    Brand(&'static str),
}

impl IconNamed for KindIcon {
    /// The glyph's SVG path, or the embedded brand mark's.
    fn path(self) -> SharedString {
        match self {
            KindIcon::Icon(name) => name.path(),
            KindIcon::Brand(path) => path.into(),
        }
    }
}

/// Icon for an ecosystem. One brand mark always means one source.
pub fn kind_icon(kind: antibluff_ipc::DiscoveredKind) -> KindIcon {
    use antibluff_ipc::DiscoveredKind;
    match kind {
        DiscoveredKind::NpmPackage => KindIcon::Brand(NPM_MARK_PATH),
        DiscoveredKind::PyPiPackage => KindIcon::Brand(PYPI_MARK_PATH),
        DiscoveredKind::BrowserExtension => KindIcon::Icon(IconName::Puzzle),
        DiscoveredKind::HomebrewPackage => KindIcon::Brand(HOMEBREW_MARK_PATH),
        DiscoveredKind::ObsidianPlugin => KindIcon::Brand(OBSIDIAN_MARK_PATH),
        DiscoveredKind::OhMyZshPlugin => KindIcon::Brand(ZSH_MARK_PATH),
        DiscoveredKind::InsomniaPlugin => KindIcon::Brand(INSOMNIA_MARK_PATH),
        DiscoveredKind::FigmaPlugin => KindIcon::Brand(FIGMA_MARK_PATH),
        DiscoveredKind::VscodeExtension => KindIcon::Brand(VSCODE_MARK_PATH),
        DiscoveredKind::CursorPlugin => KindIcon::Brand(CURSOR_MARK_PATH),
        DiscoveredKind::RaycastExtension => KindIcon::Brand(RAYCAST_MARK_PATH),
        DiscoveredKind::NeovimPlugin => KindIcon::Brand(NEOVIM_MARK_PATH),
        DiscoveredKind::ComfyUiPlugin => KindIcon::Brand(COMFYUI_MARK_PATH),
    }
}

/// Brand colour for an ecosystem icon or tile, tuned for crisp contrast on the active surface.
pub fn kind_color(kind: antibluff_ipc::DiscoveredKind) -> u32 {
    use antibluff_ipc::DiscoveredKind;
    if crate::views::colors::is_dark_theme() {
        match kind {
            DiscoveredKind::NpmPackage => 0xcb3837,
            DiscoveredKind::PyPiPackage => 0x4b9ce2,
            DiscoveredKind::BrowserExtension => 0x4285f4,
            DiscoveredKind::HomebrewPackage => 0xfbb040,
            DiscoveredKind::ObsidianPlugin => 0x9361ff,
            DiscoveredKind::OhMyZshPlugin => 0xf15a24,
            DiscoveredKind::InsomniaPlugin => 0x7b5cff,
            DiscoveredKind::FigmaPlugin => 0xf24e1e,
            DiscoveredKind::VscodeExtension => 0x1f9cf0,
            DiscoveredKind::CursorPlugin => 0xe2e8f0,
            DiscoveredKind::RaycastExtension => 0xff6363,
            DiscoveredKind::NeovimPlugin => 0x57a143,
            DiscoveredKind::ComfyUiPlugin => 0xf2ff59,
        }
    } else {
        match kind {
            DiscoveredKind::NpmPackage => 0xb52b2a,
            DiscoveredKind::PyPiPackage => 0x246eb9,
            DiscoveredKind::BrowserExtension => 0x1d63d4,
            DiscoveredKind::HomebrewPackage => 0xb86d00,
            DiscoveredKind::ObsidianPlugin => 0x6c3ce0,
            DiscoveredKind::OhMyZshPlugin => 0xc94212,
            DiscoveredKind::InsomniaPlugin => 0x5b3ce0,
            DiscoveredKind::FigmaPlugin => 0xc73610,
            DiscoveredKind::VscodeExtension => 0x0b74ba,
            DiscoveredKind::CursorPlugin => 0x334155,
            DiscoveredKind::RaycastExtension => 0xd13636,
            DiscoveredKind::NeovimPlugin => 0x3b7a2a,
            DiscoveredKind::ComfyUiPlugin => 0x6f7a00,
        }
    }
}

/// Static coloured ecosystem icon tile, used in Home attention rows and the
/// finding-review window header.
pub fn kind_icon_tile(kind: antibluff_ipc::DiscoveredKind, box_size: f32) -> Div {
    let color = kind_color(kind);
    let glyph_size = (box_size * 0.5).round();
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(px(box_size))
        .rounded(px(CTRL_RADIUS))
        .bg(rgba(with_alpha(color, 0x1a)))
        .border_1()
        .border_color(rgba(with_alpha(color, 0x38)))
        .text_color(rgb(color))
        .child(Icon::new(kind_icon(kind)).size(px(glyph_size)))
}

/// Critically damped, a touch quicker than the row wash, so a mark eases
/// between its glyph and the rotating loader without a bounce.
const MARK_FADE: SpringConfig = SpringConfig::new(500.0, 45.0, 1.0);

/// One full turn of the rotating loader, the component spinner's pace.
const MARK_SPIN: Duration = Duration::from_millis(800);

/// Coloured ecosystem icon tile shown at the start of a package row. While a
/// scan covers the row, the glyph crossfades into a rotating loader (grey while
/// queued, green while actively scanning) and eases back once done. `id` keys
/// the crossfade per row.
pub fn kind_mark_icon(
    kind: antibluff_ipc::DiscoveredKind,
    scan: ScanTargetPhase,
    id: impl Into<ElementId>,
) -> impl IntoElement {
    let icon = kind_icon(kind);
    let color = kind_color(kind);
    let (tile_bg, tile_border) = if scan == ScanTargetPhase::Idle {
        (
            rgba(with_alpha(color, 0x1a)),
            rgba(with_alpha(color, 0x38)),
        )
    } else {
        (rgb(live().card_inner), rgb(live().hairline))
    };
    div()
        .relative()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded(px(CTRL_RADIUS))
        .bg(tile_bg)
        .border_1()
        .border_color(tile_border)
        .with_spring(
            id,
            SpringAnimation::new(MARK_FADE)
                .to(if scan == ScanTargetPhase::Idle {
                    1.0
                } else {
                    0.0
                })
                .from(1.0)
                .with_epsilon(0.01),
            move |tile, t| {
                // `t` rests at 1.0 — the ecosystem glyph alone. A scan pulls
                // it toward 0.0, where the rotating loader takes over; both
                // stay mounted in between so the swap is a crossfade.
                let glyph = t.clamp(0.0, 1.0);
                let loader = 1.0 - glyph;
                let mut tile = tile.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .opacity(glyph)
                        .text_color(rgb(color))
                        .child(Icon::new(icon).size(px(14.0))),
                );
                if loader > 0.01 {
                    tile = tile.child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .opacity(loader)
                            .child(scan_loader(scan)),
                    );
                }
                tile
            },
        )
}

/// The rotating glyph a mark shows while a scan covers the row: grey while
/// its job is still queued, green while it is the one being scanned.
fn scan_loader(scan: ScanTargetPhase) -> impl IntoElement {
    let color = match scan {
        ScanTargetPhase::Scanning => live().green,
        // A row settling back to idle fades out through grey — the colour of
        // waiting — so the green goes dark exactly when that row is done.
        _ => live().muted,
    };
    Icon::new(IconName::LoaderCircle)
        .size(px(14.0))
        .text_color(rgb(color))
        .with_animation(
            "inv-mark-loader",
            Animation::new(MARK_SPIN).repeat().with_easing(ease_in_out),
            |loader, delta| loader.transform(Transformation::rotate(percentage(delta))),
        )
}

/// Package category chip for list rows. Colour and label follow the verdict.
pub fn verdict_chip(verdict: &str) -> Div {
    let (color, label) = verdict_meta(verdict);
    status_chip(color, label)
}

/// Compact severity chip for finding lists.
pub fn severity_chip(severity: &str) -> Div {
    status_chip(severity_color(severity), title_case(severity))
}
