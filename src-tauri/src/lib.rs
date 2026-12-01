mod chat;
mod commands;
mod config;
mod db;
mod links;
mod messages;
mod models;
mod models_cache;
mod reminders;
mod state;
mod time;
mod todos;
mod validate;
mod window;

use std::sync::atomic::Ordering;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = env_logger::try_init();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![
            commands::window::set_expanded,
            commands::config::get_public_config,
            commands::config::save_api_key,
            commands::config::clear_api_key,
            commands::config::save_model,
            commands::config::set_last_tab,
            commands::todos::list_todos,
            commands::todos::add_todo,
            commands::todos::set_todo_done,
            commands::todos::delete_todo,
            commands::todos::clear_completed_todos,
            commands::reminders::list_reminders,
            commands::reminders::add_reminder,
            commands::reminders::set_reminder_done,
            commands::reminders::delete_reminder,
            commands::chat::list_messages,
            commands::chat::send_chat,
            commands::chat::cancel_chat,
            commands::chat::new_chat,
            commands::chat::confirm_action,
            commands::chat::cancel_action,
            commands::models::fetch_models,
            commands::links::open_external
        ])
        .setup(|app| {
            let state = state::AppState::load(app.handle())
                .expect("failed to load the Notch config and database");
            app.manage(state);
            window::init_window(app.handle()).expect("failed to initialize the notch window");
            reminders::spawn_scheduler(app.handle().clone());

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
