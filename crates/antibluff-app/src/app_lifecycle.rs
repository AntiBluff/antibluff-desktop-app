//! Desktop app shell lifecycle: main-window creation and focus, native menus
//! and keyboard shortcuts, scan-engine startup, and the foreground poll loop
//! that services tray commands, Dock progress badges, and IPC focus requests.

use std::sync::mpsc::Receiver;
use std::time::Duration;

use antibluff_ipc::APP_NAME;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Global, KeyBinding, Menu, MenuItem,
    WindowBounds, WindowOptions, px, size,
};

use crate::state::{self, SharedAppState};
use crate::tray_and_dock::{TrayCommand, update_os_dock_progress};
use crate::views::{AntiBluffMainWindow, apply_antibluff_theme, init_appearance_from_ui};

gpui_kit::actions!(antibluff, [Quit, CloseWindow, OpenMainWindow, Hide]);

/// App-lifetime shell state stored as a GPUI global so the OS menu-bar tray
/// icon, shared runtime state, and main-window handle all survive closing and
/// reopening the main window.
pub(crate) struct AppShell {
    pub(crate) state: SharedAppState,
    /// Held for the entire app lifetime so the OS menu bar / tray icon stays
    /// installed even when every window is closed.
    pub(crate) _tray: Option<tray_icon::TrayIcon>,
    /// Handle to the open main window, if any. Cleared on close.
    pub(crate) main_window: Option<AnyWindowHandle>,
    /// True once the main window has opened at least once in this session so
    /// subsequent reopens skip the startup splash animation.
    pub(crate) has_opened_once: bool,
}

impl Global for AppShell {}

/// Focus the existing main window if it is still open, or create a fresh one
/// against the live [`SharedAppState`]. Always activates the application so
/// macOS brings the window to the front even when triggered from the menu bar
/// tray, the Dock icon, or a CLI-shim IPC event.
pub(crate) fn open_or_focus_main_window(cx: &mut App) {
    cx.activate(true);

    if let Some(handle) = cx
        .try_global::<AppShell>()
        .and_then(|shell| shell.main_window)
    {
        if handle
            .update(cx, |_, window, _| {
                window.activate_window();
            })
            .is_ok()
        {
            return;
        }
        if cx.has_global::<AppShell>() {
            cx.global_mut::<AppShell>().main_window = None;
        }
    }

    if !cx.has_global::<AppShell>() {
        return;
    }
    let (state_for_win, show_splash) = {
        let shell = cx.global_mut::<AppShell>();
        let first_open = !shell.has_opened_once;
        shell.has_opened_once = true;
        (shell.state.clone(), first_open)
    };

    let window_size = cx
        .primary_display()
        .map(|display| {
            let screen = display.visible_bounds().size;
            size(screen.width * 0.75, screen.height * 0.75)
        })
        .unwrap_or_else(|| size(px(1280.0), px(840.0)));
    let bounds = Bounds::centered(None, window_size, cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(960.0), px(640.0))),
        ..Default::default()
    };

    match gpui_kit::open_window(options, cx, move |window, cx| {
        window.activate_window();
        window.set_window_title(APP_NAME);
        if let Ok(guard) = state_for_win.lock() {
            init_appearance_from_ui(&guard.ui);
        }
        apply_antibluff_theme(cx);
        cx.new(|cx| AntiBluffMainWindow::new(window, cx, state_for_win, show_splash))
    }) {
        Ok((handle, _)) => {
            if cx.has_global::<AppShell>() {
                cx.global_mut::<AppShell>().main_window = Some(handle);
            }
        }
        Err(err) => {
            tracing::error!("Failed to open {APP_NAME} GPUI Kit window: {err:#}");
        }
    }
}

/// Flush persisted runtime state, clear any Dock progress badge, and exit
/// through GPUI's standard platform termination path.
pub(crate) fn quit_app(cx: &mut App) {
    if let Some(state) = cx.try_global::<AppShell>().map(|shell| shell.state.clone()) {
        state::persist_runtime(&state);
    }
    update_os_dock_progress(None, None);
    cx.quit();
}

/// Register standard application actions, keyboard shortcuts, and native menus
/// so Cmd+Q / Cmd+W / Cmd+H and the macOS menu bar work whether a window is
/// open or closed.
pub(crate) fn register_app_menus_and_actions(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| quit_app(cx));
    cx.on_action(|_: &OpenMainWindow, cx| open_or_focus_main_window(cx));
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &CloseWindow, cx| {
        if let Some(win) = cx.active_window() {
            let _ = win.update(cx, |_, window, _| window.remove_window());
        }
    });

    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("cmd-h", Hide, None),
    ]);
    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([
        KeyBinding::new("ctrl-q", Quit, None),
        KeyBinding::new("ctrl-w", CloseWindow, None),
    ]);

    cx.set_menus(vec![
        Menu {
            name: APP_NAME.into(),
            items: vec![
                MenuItem::action(format!("Open {APP_NAME}"), OpenMainWindow),
                MenuItem::separator(),
                MenuItem::action(format!("Hide {APP_NAME}"), Hide),
                MenuItem::separator(),
                MenuItem::action(format!("Quit {APP_NAME}"), Quit),
            ],
            disabled: false,
        },
        Menu {
            name: "Window".into(),
            items: vec![MenuItem::action("Close Window", CloseWindow)],
            disabled: false,
        },
    ]);
}

/// App-level foreground poll loop: stays alive even when all windows are
/// closed so menu-bar tray actions, Dock progress badges, and IPC
/// bring-to-front requests keep working seamlessly.
pub(crate) fn spawn_foreground_poll_loop(
    state_for_poll: SharedAppState,
    tray_rx: Receiver<TrayCommand>,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        let mut last_dock_pct: Option<u8> = None;
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;

            let (current_pct, bring_to_front) = state_for_poll
                .lock()
                .map(|mut guard| {
                    let pct = guard.active_scan.as_ref().map(|s| s.progress_pct);
                    let focus = std::mem::take(&mut guard.bring_to_front_requested);
                    (pct, focus)
                })
                .unwrap_or((None, false));

            if current_pct != last_dock_pct {
                last_dock_pct = current_pct;
                update_os_dock_progress(current_pct, None);
            }

            if bring_to_front {
                cx.update(open_or_focus_main_window);
            }

            let mut should_quit = false;
            while let Ok(cmd) = tray_rx.try_recv() {
                match cmd {
                    TrayCommand::OpenWindow => {
                        cx.update(open_or_focus_main_window);
                    }
                    TrayCommand::RunQuickScan => {
                        let targets: Vec<String> = {
                            let guard =
                                state_for_poll.lock().unwrap_or_else(|err| err.into_inner());
                            guard
                                .discovered_items
                                .iter()
                                .filter(|item| {
                                    guard.config.inventory_settings.is_enabled(item.kind)
                                })
                                .take(5)
                                .map(crate::scan_runtime::on_device_target)
                                .collect()
                        };
                        if !targets.is_empty() {
                            state::spawn_remote_scan(
                                state_for_poll.clone(),
                                targets,
                                "tray_quick_scan".to_string(),
                            );
                        }
                    }
                    TrayCommand::ToggleCliShield => {
                        state::toggle_cli_shims(&state_for_poll);
                    }
                    TrayCommand::Quit => {
                        should_quit = true;
                    }
                }
            }

            if should_quit {
                cx.update(quit_app);
                break;
            }
        }
    })
    .detach();
}
