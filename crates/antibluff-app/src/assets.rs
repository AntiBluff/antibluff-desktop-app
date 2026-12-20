//! Embedded asset sources: app icons, the brand mark, and UI fonts.

use gpui_kit::assets::icon_assets;
use gpui_kit::{AssetSource, SharedString};

use crate::views;

// Lucide icons used by the UI beyond GPUI Kit's default component bundle.
icon_assets!(
    ExtraIcons,
    [
        ShieldCheck,
        ArrowUpRight,
        X,
        House,
        Package,
        Shield,
        Activity,
        FileScan,
        ListFilter,
        ArrowUpDown,
        SquareTerminal,
        Puzzle,
        KeyRound,
        Download,
        FileCode,
        // Inventory filter rail and row marks.
        LayoutGrid,
        Hexagon,
        Beer,
        Folder,
        NotebookPen,
        Plug,
        PenTool,
        CircleDashed,
        OctagonX,
        ShieldAlert,
        // Settings rows.
        Clock,
        // The Settings page's prompt manager.
        ScrollText,
        // The Settings page's detection skills, and the update row's cloud
        // glyph — neither ships in the kit's default bundle, so without this
        // list every Sparkles in the Skills card renders blank.
        Sparkles,
        CloudDownload,
        // ComfyUI inventory source and row mark.
        Workflow
    ]
);

/// Monochrome brand SVGs, painted at render time via `.text_color(...)`.
const BRAND_MARKS: &[(&str, &[u8])] = &[
    (
        views::ui::BRAND_MARK_PATH,
        include_bytes!("../assets/brand/antibluff-mark.svg"),
    ),
    (
        views::ui::VSCODE_MARK_PATH,
        include_bytes!("../assets/brand/vscode-mark.svg"),
    ),
    (
        views::ui::CURSOR_MARK_PATH,
        include_bytes!("../assets/brand/cursor-mark.svg"),
    ),
    (
        views::ui::NPM_MARK_PATH,
        include_bytes!("../assets/brand/npm-mark.svg"),
    ),
    (
        views::ui::PYPI_MARK_PATH,
        include_bytes!("../assets/brand/pypi-mark.svg"),
    ),
    (
        views::ui::HOMEBREW_MARK_PATH,
        include_bytes!("../assets/brand/homebrew-mark.svg"),
    ),
    (
        views::ui::OBSIDIAN_MARK_PATH,
        include_bytes!("../assets/brand/obsidian-mark.svg"),
    ),
    (
        views::ui::ZSH_MARK_PATH,
        include_bytes!("../assets/brand/zsh-mark.svg"),
    ),
    (
        views::ui::INSOMNIA_MARK_PATH,
        include_bytes!("../assets/brand/insomnia-mark.svg"),
    ),
    (
        views::ui::FIGMA_MARK_PATH,
        include_bytes!("../assets/brand/figma-mark.svg"),
    ),
    (
        views::ui::RAYCAST_MARK_PATH,
        include_bytes!("../assets/brand/raycast-mark.svg"),
    ),
    (
        views::ui::NEOVIM_MARK_PATH,
        include_bytes!("../assets/brand/neovim-mark.svg"),
    ),
    (
        views::ui::COMFYUI_MARK_PATH,
        include_bytes!("../assets/brand/comfyui-mark.svg"),
    ),
];

/// Composes the app's extra icons with the default component asset bundle.
pub struct AppAssets;

impl AssetSource for AppAssets {
    /// Serve the brand and ecosystem marks first, then the extra icons, then the kit bundle.
    fn load(&self, path: &str) -> gpui_kit::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = BRAND_MARKS.iter().find(|(mark_path, _)| *mark_path == path) {
            return Ok(Some(std::borrow::Cow::Borrowed(*bytes)));
        }
        if let Some(bytes) = ExtraIcons.load(path)? {
            return Ok(Some(bytes));
        }
        gpui_kit::assets::Assets.load(path)
    }

    /// List kit assets, extra icons, and the brand marks together, sorted and deduped.
    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        let mut paths = gpui_kit::assets::Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        for (mark, _) in BRAND_MARKS {
            if mark.starts_with(path) {
                paths.push((*mark).into());
            }
        }
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

/// Registers the UI fonts with the GPUI text system. Bundles IBM Plex Sans,
/// IBM Plex Mono, Tektur, and Share Tech Mono so Settings font choices are
/// always available offline without relying on system-installed fonts.
pub fn load_ui_fonts(cx: &gpui_kit::App) {
    let fonts: Vec<std::borrow::Cow<'static, [u8]>> = vec![
        // Reading and display face (OFL, IBM Plex Sans).
        include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf")
            .as_slice()
            .into(),
        include_bytes!("../assets/fonts/IBMPlexSans-Medium.ttf")
            .as_slice()
            .into(),
        include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf")
            .as_slice()
            .into(),
        include_bytes!("../assets/fonts/IBMPlexSans-Bold.ttf")
            .as_slice()
            .into(),
        // Label and code face (OFL, IBM Plex Mono).
        include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf")
            .as_slice()
            .into(),
        include_bytes!("../assets/fonts/IBMPlexMono-Medium.ttf")
            .as_slice()
            .into(),
        include_bytes!("../assets/fonts/IBMPlexMono-SemiBold.ttf")
            .as_slice()
            .into(),
        // Geometric display face (OFL, Tektur).
        include_bytes!("../assets/fonts/Tektur-Regular.ttf")
            .as_slice()
            .into(),
        include_bytes!("../assets/fonts/Tektur-Medium.ttf")
            .as_slice()
            .into(),
        include_bytes!("../assets/fonts/Tektur-SemiBold.ttf")
            .as_slice()
            .into(),
        include_bytes!("../assets/fonts/Tektur-Bold.ttf")
            .as_slice()
            .into(),
        // Condensed technical mono face (OFL, Share Tech Mono).
        include_bytes!("../assets/fonts/ShareTechMono-Regular.ttf")
            .as_slice()
            .into(),
    ];
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        tracing::error!("could not load UI fonts: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antibluff_ipc::DiscoveredKind;
    use gpui_kit::component::IconNamed as _;

    #[test]
    fn every_discovered_kind_icon_is_bundled() {
        let assets = AppAssets;
        for kind in DiscoveredKind::ALL {
            let path = views::ui::kind_icon(kind).path();
            let loaded = assets
                .load(path.as_ref())
                .expect("asset load should not error");
            assert!(
                loaded.is_some(),
                "missing bundled icon asset for {kind:?} at '{path}'"
            );
        }
    }
}
