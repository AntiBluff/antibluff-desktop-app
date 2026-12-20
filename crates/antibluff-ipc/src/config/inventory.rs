//! Inventory source tracking & scanning opt-out settings.

use crate::DiscoveredKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Which inventory ecosystems are excluded from discovery tracking and
/// full or scheduled scans, keyed by [`DiscoveredKind::as_key`].
///
/// An opt-out set: absent or empty means every source is tracked and scanned,
/// so older config files keep their full inventory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct InventorySettings {
    /// Ecosystem keys (`npm_package`, `pypi_package`, …) excluded from
    /// tracking and full or scheduled scans.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub disabled: BTreeSet<String>,
}

impl InventorySettings {
    /// True when `kind` is tracked in inventory and included in full or scheduled scans.
    #[must_use]
    pub fn is_enabled(&self, kind: DiscoveredKind) -> bool {
        !self.disabled.contains(kind.as_key())
    }

    /// Enables or disables `kind`, returning `true` when the state changed.
    pub fn set_enabled(&mut self, kind: DiscoveredKind, enabled: bool) -> bool {
        let key = kind.as_key();
        if enabled {
            self.disabled.remove(key)
        } else {
            self.disabled.insert(key.to_string())
        }
    }

    /// Toggles `kind` and returns its new enabled state.
    pub fn toggle(&mut self, kind: DiscoveredKind) -> bool {
        let next = !self.is_enabled(kind);
        self.set_enabled(kind, next);
        next
    }

    /// How many of [`DiscoveredKind::ALL`] are enabled.
    #[must_use]
    pub fn enabled_count(&self) -> usize {
        DiscoveredKind::ALL
            .iter()
            .filter(|kind| self.is_enabled(**kind))
            .count()
    }
}
