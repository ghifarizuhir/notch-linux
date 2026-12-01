mod commands;
mod state;
mod window;

use std::sync::atomic::Ordering;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![commands::window::set_expanded])
        .setup(|app| {
            app.manage(state::AppState::default());
            window::init_window(app.handle()).expect("failed to initialize the notch window");

            let handle = app.handle().clone();
            if let Some(notch) = app.get_webview_window("notch") {
                notch.on_window_event(move |event| {
                    if let tauri::WindowEvent::Focused(false) = event {
                        if handle
                            .state::<state::AppState>()
                            .expanded
                            .load(Ordering::SeqCst)
                        {
                            if let Err(error) = window::set_expanded(&handle, false) {
                                eprintln!("notch: failed to collapse on focus loss: {error}");
                            }
                        }
                    }
                });
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
