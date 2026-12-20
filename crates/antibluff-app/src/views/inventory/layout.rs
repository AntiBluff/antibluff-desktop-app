//! Table geometry and the responsive column slots every inventory line is built from.

use gpui_kit::Styled as _;
use gpui_kit::{SpringConfig, div, px};

/// Width of the ecosystem mark at the start of a package cell. The Package
/// header is inset by the same amount when wide so the word sits on the name.
pub(super) const MARK_W: f32 = 28.0;
/// Gap between the ecosystem mark and the package name.
pub(super) const MARK_GAP: f32 = 12.0;
/// Gap between column slots at wide widths.
pub(super) const COL_GAP: f32 = 12.0;
/// Fixed width of the status column at wide widths (fits verdict + Known CVE chips).
pub(super) const COL_STATUS: f32 = 212.0;
/// Fixed width of the last-scanned column at wide widths.
pub(super) const COL_SCANNED: f32 = 116.0;
/// Fixed width of the trailing action column at wide widths.
pub(super) const COL_ACTION: f32 = 96.0;
/// Height of the column header line.
pub(super) const HEADER_H: f32 = 40.0;
/// Height of one package row.
pub(super) const ROW_H: f32 = 48.0;
/// Critically damped, so the row wash eases in and out without a bounce.
pub(super) const ROW_WASH: SpringConfig = SpringConfig::new(380.0, 39.0, 1.0);
/// Width of the status filter popover.
pub(super) const MENU_STATUS_W: f32 = 220.0;
/// Width of the location filter popover.
pub(super) const MENU_LOCATION_W: f32 = 280.0;
/// Folder rows scroll once they pass this, so the search and "All locations" stay put.
pub(super) const LOCATION_MENU_H: f32 = 280.0;

/// Minimum table width that comfortably fits all five columns at full width.
const WIDE_TABLE_W: f32 = 760.0;
/// Minimum table width that fits all five columns in compact proportions.
/// Below this, the secondary `LAST SCANNED` column hides so the filter headers
/// (`PACKAGE`, `LOCATION`, `STATUS`, `Clear`) never collide.
const MEDIUM_TABLE_W: f32 = 620.0;

/// Responsive column widths and visibility derived from the table's available width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct InventoryColumns {
    pub pad_x: f32,
    pub col_gap: f32,
    pub status_w: f32,
    pub scanned_w: f32,
    pub action_w: f32,
    pub show_scanned: bool,
    pub header_mark_inset: bool,
}

impl InventoryColumns {
    /// Computes column geometry for a table pane of `table_w` pixels.
    pub(super) fn for_width(table_w: f32) -> Self {
        if table_w >= WIDE_TABLE_W {
            Self {
                pad_x: crate::views::ui::CARD_PAD,
                col_gap: COL_GAP,
                status_w: COL_STATUS,
                scanned_w: COL_SCANNED,
                action_w: COL_ACTION,
                show_scanned: true,
                header_mark_inset: true,
            }
        } else if table_w >= MEDIUM_TABLE_W {
            Self {
                pad_x: 14.0,
                col_gap: 10.0,
                status_w: 132.0,
                scanned_w: 108.0,
                action_w: 86.0,
                show_scanned: true,
                header_mark_inset: false,
            }
        } else {
            Self {
                pad_x: 12.0,
                col_gap: 8.0,
                status_w: 120.0,
                scanned_w: 0.0,
                action_w: 84.0,
                show_scanned: false,
                header_mark_inset: false,
            }
        }
    }

    /// Total horizontal pixels consumed by padding, gaps, and fixed columns.
    #[cfg(test)]
    fn fixed_footprint(self) -> f32 {
        let gap_count = if self.show_scanned { 4.0 } else { 3.0 };
        self.pad_x * 2.0 + self.col_gap * gap_count + self.status_w + self.scanned_w + self.action_w
    }
}

/// The shared frame of the header and every row: one padded line of column slots.
pub(super) fn inventory_line(cols: InventoryColumns) -> gpui_kit::Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(cols.col_gap))
        .w_full()
        .px(px(cols.pad_x))
}

/// The leading slot: ecosystem mark, name, and version.
pub(super) fn package_slot() -> gpui_kit::Div {
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(MARK_GAP))
}

/// The middle slot: the install subline.
pub(super) fn location_slot() -> gpui_kit::Div {
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .flex()
        .flex_row()
        .items_center()
}

/// The slot carrying the verdict chip and (when wide) the Known CVE chip.
pub(super) fn status_slot(cols: InventoryColumns) -> gpui_kit::Div {
    div()
        .w(px(cols.status_w))
        .flex_shrink_0()
        .min_w_0()
        .overflow_hidden()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
}

/// The slot carrying the human-readable last-scanned timestamp.
pub(super) fn scanned_slot(cols: InventoryColumns) -> gpui_kit::Div {
    div()
        .w(px(cols.scanned_w))
        .flex_shrink_0()
        .min_w_0()
        .overflow_hidden()
        .flex()
        .flex_row()
        .items_center()
}

/// The trailing slot: a row's Scan button or the header's Clear button.
pub(super) fn action_slot(cols: InventoryColumns) -> gpui_kit::Div {
    div()
        .w(px(cols.action_w))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .justify_end()
}

#[cfg(test)]
mod tests {
    use super::InventoryColumns;

    #[test]
    fn narrow_table_leaves_room_for_package_and_location_headers() {
        // 960px min window with default panes -> ~496px table width;
        // worst case with widened panes -> ~431px table width.
        for table_w in [431.0, 496.0, 619.0, 620.0, 759.0, 760.0, 1200.0] {
            let cols = InventoryColumns::for_width(table_w);
            let flex_room = table_w - cols.fixed_footprint();
            // Both PACKAGE and LOCATION headers need at least ~80px each.
            assert!(
                flex_room >= 170.0,
                "table_w={table_w} left only {flex_room}px for package+location"
            );
        }
    }

    #[test]
    fn scanned_column_hides_only_below_medium_breakpoint() {
        assert!(!InventoryColumns::for_width(496.0).show_scanned);
        assert!(InventoryColumns::for_width(620.0).show_scanned);
        assert!(InventoryColumns::for_width(900.0).show_scanned);
    }
}
