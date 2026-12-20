//! Menu-bar tray integration: a menu whose commands the UI polls through a
//! channel, and a Dock badge that surfaces scan progress to the user.

#[cfg(target_os = "macos")]
mod macos;

use antibluff_ipc::APP_NAME;
#[cfg(target_os = "linux")]
use antibluff_ipc::APP_NAME_SLUG;
use muda::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use std::sync::mpsc::{self, Receiver};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// Pre-rendered 64×64 RGBA wolf logo for the OS menu bar / system tray / panel.
const TRAY_ICON_RGBA: &[u8] = include_bytes!("../../assets/brand/tray-icon.rgba");
const TRAY_ICON_DIM: u32 = 64;

/// A user action from the tray menu or a click on the tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    /// Open (or focus) the main window.
    OpenWindow,
    /// Rescan the detected environment.
    RunQuickScan,
    /// Flip the pre-install CLI interception shield.
    ToggleCliShield,
    /// Exit the app.
    Quit,
}

/// The live tray icon plus the channel the UI drains for tray commands.
pub struct SystemTrayHandle {
    /// Held for the app's lifetime so the tray icon stays installed.
    /// On Linux the tray icon is owned by the dedicated GTK event-loop thread.
    pub _tray: Option<TrayIcon>,
    /// Commands arriving from menu items and tray clicks.
    pub rx: Receiver<TrayCommand>,
}

struct TrayMenuIds {
    open: MenuId,
    scan: MenuId,
    shield: MenuId,
    quit: MenuId,
}

fn build_tray_menu() -> (Menu, TrayMenuIds) {
    let menu = Menu::new();
    let open_item = MenuItem::new(format!("Open {APP_NAME}"), true, None);
    let scan_item = MenuItem::new("Scan Detected Environment Now", true, None);
    let shield_item = MenuItem::new("Toggle Pre-Install Antivirus Shield", true, None);
    let quit_item = MenuItem::new(format!("Quit {APP_NAME}"), true, None);

    let ids = TrayMenuIds {
        open: open_item.id().clone(),
        scan: scan_item.id().clone(),
        shield: shield_item.id().clone(),
        quit: quit_item.id().clone(),
    };

    let _ = menu.append(&open_item);
    let _ = menu.append(&scan_item);
    let _ = menu.append(&shield_item);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&quit_item);

    (menu, ids)
}

fn spawn_tray_event_listeners(tx: mpsc::Sender<TrayCommand>, ids: TrayMenuIds) {
    let tx_menu = tx.clone();
    std::thread::spawn(move || {
        let menu_rx = MenuEvent::receiver();
        while let Ok(ev) = menu_rx.recv() {
            if ev.id == ids.open {
                let _ = tx_menu.send(TrayCommand::OpenWindow);
            } else if ev.id == ids.scan {
                let _ = tx_menu.send(TrayCommand::RunQuickScan);
            } else if ev.id == ids.shield {
                let _ = tx_menu.send(TrayCommand::ToggleCliShield);
            } else if ev.id == ids.quit {
                let _ = tx_menu.send(TrayCommand::Quit);
            }
        }
    });

    std::thread::spawn(move || {
        let tray_rx = TrayIconEvent::receiver();
        while let Ok(ev) = tray_rx.recv() {
            // Only left-click release / left double-click should open the window;
            // right-click opens the context menu on Windows without stealing focus.
            if matches!(
                ev,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            ) {
                let _ = tx.send(TrayCommand::OpenWindow);
            }
        }
    });
}

/// Load the embedded 64×64 wolf RGBA icon for the OS menu bar / system tray / panel.
fn build_wolf_tray_icon() -> Icon {
    Icon::from_rgba(TRAY_ICON_RGBA.to_vec(), TRAY_ICON_DIM, TRAY_ICON_DIM)
        .expect("valid 64x64 RGBA wolf tray icon")
}

/// Initialize the cross-platform OS Menu Bar / System Tray icon (macOS, Windows, Linux).
pub fn init_system_tray() -> SystemTrayHandle {
    let (tx, rx) = mpsc::channel();

    #[cfg(target_os = "macos")]
    macos::macos_set_application_icon();

    // On Linux, `tray-icon` requires a GTK event loop on the thread that builds
    // the tray icon; GPUI runs calloop (X11/Wayland) on the main thread, so we
    // host the tray icon and its menu on a dedicated GTK thread.
    #[cfg(target_os = "linux")]
    {
        std::thread::spawn(move || {
            if let Err(err) = gtk::init() {
                tracing::warn!("could not initialize GTK for Linux system tray: {err:#}");
                return;
            }
            let (menu, ids) = build_tray_menu();
            spawn_tray_event_listeners(tx, ids);
            let icon = build_wolf_tray_icon();
            let _tray = match TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip(APP_NAME)
                .with_title(APP_NAME)
                .with_icon(icon)
                .build()
            {
                Ok(tray) => tray,
                Err(err) => {
                    tracing::warn!("could not initialize system tray icon: {err:#}");
                    return;
                }
            };
            gtk::main();
        });
        return SystemTrayHandle { _tray: None, rx };
    }

    #[cfg(not(target_os = "linux"))]
    {
        let (menu, ids) = build_tray_menu();
        let icon = build_wolf_tray_icon();
        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(APP_NAME)
            .with_icon(icon)
            // On macOS, clicking the menu-bar icon opens its menu; on Windows,
            // left-click reopens/focuses the window and right-click opens the menu.
            .with_menu_on_left_click(cfg!(target_os = "macos"));
        #[cfg(target_os = "macos")]
        {
            builder = builder.with_title(APP_NAME);
        }
        let tray = match builder.build() {
            Ok(tray) => Some(tray),
            Err(err) => {
                tracing::warn!("could not initialize system tray icon: {err:#}");
                None
            }
        };

        spawn_tray_event_listeners(tx, ids);

        SystemTrayHandle { _tray: tray, rx }
    }
}

/// Update the OS Dock / Launcher progress indicator and badge label across macOS, Linux, and Windows.
pub fn update_os_dock_progress(progress_pct: Option<u8>, status_badge: Option<&str>) {
    #[cfg(target_os = "macos")]
    {
        let label = match (progress_pct, status_badge) {
            (Some(pct), _) => Some(format!("{pct}%")),
            (None, Some(b)) if !b.is_empty() => Some(b.to_string()),
            _ => None,
        };
        macos::macos_set_dock_badge(label.as_deref());
    }

    #[cfg(target_os = "linux")]
    {
        let visible = progress_pct.is_some();
        let frac = f64::from(progress_pct.unwrap_or(0)) / 100.0;
        let object_path = format!("/com/{APP_NAME_SLUG}/DesktopApp");
        let desktop_id = format!("application://{APP_NAME_SLUG}-app.desktop");
        let _ = std::process::Command::new("gdbus")
            .args([
                "emit",
                "--session",
                "--object-path",
                object_path.as_str(),
                "--signal",
                "com.canonical.Unity.LauncherEntry.Update",
                desktop_id.as_str(),
                &format!("{{'progress': <{frac:.2}>, 'progress-visible': <{visible}>}}"),
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }

    #[cfg(target_os = "windows")]
    {
        let _ = (progress_pct, status_badge);
    }
}
