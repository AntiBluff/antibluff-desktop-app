//! The inventory page: every installed package across all ecosystems, with
//! source, status, and location filters.
//!
//! * [`model`] — status/sort filters and the cached row view-models.
//! * [`layout`] — table geometry and column slots.
//! * [`filters`] — pure matching, sorting, and source/status count logic.
//! * [`locations`] — install-place matching, bucketing, and folder search.
//! * [`cache`] — the page snapshot the render reads from.
//! * [`menus`] — column headers and status/clear filter controls.
//! * [`location_menu`] — the searchable Location column popover.
//! * [`menu_parts`] — shared popover trigger, surface, and row widgets.
//! * [`actions`] — the callbacks a menu pick or a pager press invokes.
//! * [`toolbar`] — page header bar and filtered batch-scan confirm dialog.
//! * [`rail`] — the left-hand ecosystem source rail.
//! * [`rows`] — virtualized table row rendering.
//! * [`view`] — the page shell, table header, and pager.

pub(crate) mod model;

mod actions;
mod cache;
#[cfg(test)]
mod filter_tests;
mod filters;
mod layout;
mod location_menu;
#[cfg(test)]
mod location_tests;
mod locations;
mod menu_parts;
mod menus;
mod rail;
mod rows;
mod toolbar;
mod view;

pub(crate) use filters::source_totals;
pub(crate) use model::{
    InventoryPageCache, InventorySort, InventoryStatusFilter, coverage_subtitle,
    default_inventory_source,
};
