//! AntiBluff desktop app entry point: boots the GPUI window over the shared
//! runtime state, the embedded scan engine, the CLI-interception IPC server,
//! and the browser-extension watcher.

// A binary crate has no external consumers: every module is crate-internal, so the
// declarations below stay private and visibility is decided per item inside them.
mod app_lifecycle;
mod assets;
mod audit_schedule;
mod discovery;
mod ext_watcher;
mod inventory_db;
mod ipc_server;
mod open_finding;
mod price_feed;
mod scan_runtime;
mod shim_installer;
mod state;
mod tray_and_dock;
mod update_check;
mod usage_db;
mod views;

use app_lifecycle::{
    AppShell, open_or_focus_main_window, register_app_menus_and_actions, spawn_foreground_poll_loop,
};
use state::{RuntimeAppState, SharedAppState};
use tray_and_dock::init_system_tray;

/// Eagerly build the embedded scan engine from the persisted settings so a
/// broken configuration surfaces at startup rather than on the first scan.
fn install_scan_engine(shared_state: &SharedAppState) {
    let (jev, llm, prompts, skills) = shared_state
        .lock()
        .map(|guard| {
            (
                guard.config.jev_settings.clone(),
                guard.config.llm_settings.clone(),
                guard.config.prompt_settings.clone(),
                guard.config.skill_settings.clone(),
            )
        })
        .unwrap_or_default();
    if let Err(err) = antibluff_local::install_runner(antibluff_local::EngineSettings::under_home(
        jev, llm, prompts, skills,
    )) {
        tracing::error!("scan engine startup failed: {err:#}");
        if let Ok(mut guard) = shared_state.lock() {
            guard.status_banner = format!("Scan engine failed to start: {err:#}. Scans stay off.");
        }
    }
}

/// Two startup paths: run the GPUI desktop app, or, when `--scheduled-audit`
/// is passed, run the scheduled audit headlessly and exit with its status.
fn main() {
    // Before anything reads or writes state, carry the retired brand's data
    // directory (~/.haltzero) into the current one so past runs survive.
    antibluff_ipc::migrate_legacy_home_dir();

    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--scheduled-audit")
    {
        std::process::exit(audit_schedule::run_scheduled_audit());
    }

    // Single-instance handoff: if AntiBluff is already running (for example,
    // closed to the system tray on Windows or Linux, or re-launched from a
    // launcher/CLI), tell the running instance to reopen/focus its window and
    // exit cleanly instead of spawning a duplicate process.
    if ipc_server::try_focus_existing_instance() {
        return;
    }

    // Engine diagnostics (scan timings, fetch decisions) follow RUST_LOG; without it the
    // app stays quiet unless something is wrong.
    if let Ok(filter) = tracing_subscriber::EnvFilter::try_from_default_env() {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_writer(std::io::stderr)
            .try_init();
    }

    let app = gpui_kit::application().with_assets(assets::AppAssets);
    // On macOS, clicking the Dock icon when all windows are closed triggers
    // `applicationShouldHandleReopen:hasVisibleWindows:`. Reopen the main window.
    app.on_reopen(|cx| {
        open_or_focus_main_window(cx);
    });

    app.run(move |cx| {
        gpui_kit::init(cx);
        assets::load_ui_fonts(cx);
        register_app_menus_and_actions(cx);

        let shared_state = RuntimeAppState::new();
        install_scan_engine(&shared_state);
        audit_schedule::reconcile_installed_schedule(shared_state.clone());

        // The Settings > Skills card lists what the engine just loaded:
        // refresh the snapshot on a background thread so the folder's
        // state is on screen the first time the card opens.
        {
            let state = shared_state.clone();
            std::thread::spawn(move || {
                crate::state::refresh_skills_snapshot(&state);
            });
        }

        // Poll GitHub for a newer release: at most once per day, right
        // after open. A found release lands in the Settings update card.
        update_check::spawn_startup_check(shared_state.clone());

        // Track model prices the same way: the cached snapshot publishes
        // immediately, a fresh one fetches at most once a day, and the
        // Usage card's estimate reads it at render time.
        price_feed::spawn_startup_refresh(shared_state.clone());

        // Start local IPC server for `antibluff-shim` CLI interception (npm, yarn, pnpm, pip, uv, brew)
        ipc_server::start_ipc_server(shared_state.clone());

        // Start real-time Browser Extension watcher & quarantine gate
        ext_watcher::start_browser_extension_watcher(shared_state.clone());

        // Initialize OS Menu Bar / System Tray icon AFTER GPUIApplication::sharedApplication is created,
        // and keep it in app-level global state so closing the window never removes it.
        let tray_handle = init_system_tray();
        let tray_rx = tray_handle.rx;
        cx.set_global(AppShell {
            state: shared_state.clone(),
            _tray: tray_handle._tray,
            main_window: None,
            has_opened_once: false,
        });

        // Clear the tracked main-window handle as soon as the user closes it.
        cx.on_window_closed(|cx, closed_id| {
            if cx.has_global::<AppShell>() {
                let shell = cx.global_mut::<AppShell>();
                if shell
                    .main_window
                    .is_some_and(|handle| handle.window_id() == closed_id)
                {
                    shell.main_window = None;
                }
            }
        })
        .detach();

        spawn_foreground_poll_loop(shared_state, tray_rx, cx);
        open_or_focus_main_window(cx);
    });
}
