//! Starting a full-inventory scan from the home page.

use antibluff_ipc::APP_NAME;
use gpui_kit::assets::IconName;
use gpui_kit::{Context, Window};

use crate::state::spawn_scan_queue;
use crate::views::ui::{Confirm, confirm, plural};

use super::super::AntiBluffMainWindow;

/// Every discovered package, or nothing when a scan is already running. Each item is
/// submitted as its on-disk copy when one exists — nothing is downloaded for an installed
/// package; items without an install location fall back to their registry spec.
fn home_scan_targets(this: &AntiBluffMainWindow) -> Vec<String> {
    let guard = this.state.lock().unwrap_or_else(|err| err.into_inner());
    if guard.active_scan.is_some() || guard.scan_busy {
        return Vec::new();
    }
    guard
        .discovered_items
        .iter()
        .filter(|item| guard.config.inventory_settings.is_enabled(item.kind))
        .map(crate::scan_runtime::on_device_target)
        .filter(|spec| !spec.is_empty())
        .collect()
}

/// Asks before a full scan.
pub(super) fn start_home_scan(
    this: &mut AntiBluffMainWindow,
    window: &mut Window,
    cx: &mut Context<AntiBluffMainWindow>,
) {
    let count = home_scan_targets(this).len();
    if count == 0 {
        return;
    }
    let view = cx.entity().downgrade();
    confirm(
        window,
        cx,
        Confirm {
            icon: IconName::FileScan,
            title: format!("Scan {}?", plural(count, "package", "packages")).into(),
            body: format!(
                "The {APP_NAME} engine scans each package right here on your Mac. No \
                 upload, no service. A large library takes a while."
            )
            .into(),
            action: "Start scan".into(),
        },
        move |_, cx| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |this, cx| {
                    let targets = home_scan_targets(this);
                    if !targets.is_empty() {
                        spawn_scan_queue(this.state.clone(), targets, "home_scan".to_string());
                    }
                    cx.notify();
                });
            }
        },
    );
}
