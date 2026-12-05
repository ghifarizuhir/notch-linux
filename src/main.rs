mod calendar;
mod clipboard;
mod hud;
mod media;
mod perf;
mod shelf;
mod state;
mod system;
mod timer;
mod tray;
mod trayhost;
mod ui;
mod x11;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use gtk4::prelude::*;
use gtk4::Application;

const APP_ID: &str = "com.notch.linux";

fn main() {
    if std::env::args().any(|arg| arg == "--version" || arg == "-V") {
        println!("notch {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let initial_state = state::PersistedState::load();
    let hover_expand_flag = Arc::new(AtomicBool::new(initial_state.hover_expand));
    let autostart_flag = Arc::new(AtomicBool::new(state::is_autostart_enabled()));
    let hotkey_ok_flag = Arc::new(AtomicBool::new(true));
    let (tray_tx, tray_rx) = async_channel::unbounded();
    let refresh_tray = tray::spawn_tray(
        tray_tx,
        Arc::clone(&hover_expand_flag),
        Arc::clone(&autostart_flag),
        Arc::clone(&hotkey_ok_flag),
    );
    let system_rx = system::spawn_system_watchers();
    let (tray_events_rx, tray_cmd_tx) = trayhost::spawn_tray_host(initial_state.mirror_tray);

    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(move |app| {
        ui::build_ui(
            app,
            tray_rx.clone(),
            Arc::clone(&hover_expand_flag),
            Arc::clone(&autostart_flag),
            Arc::clone(&hotkey_ok_flag),
            Arc::clone(&refresh_tray),
            system_rx.clone(),
            tray_events_rx.clone(),
            tray_cmd_tx.clone(),
        );
    });
    app.run();
}
