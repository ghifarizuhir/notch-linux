mod chat;
mod commands;
mod config;
mod db;
mod desktop;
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
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            desktop::show_existing(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::window::set_expanded,
            commands::config::get_public_config,
            commands::config::save_api_key,
            commands::config::clear_api_key,
            commands::config::save_model,
            commands::config::set_last_tab,
            commands::config::set_launch_at_login,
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
            commands::chat::retry_chat,
            commands::chat::cancel_chat,
            commands::chat::new_chat,
            commands::chat::confirm_action,
            commands::chat::cancel_action,
            commands::models::fetch_models,
            commands::links::open_external
        ])
        .setup(|app| {
            let state = match state::AppState::load(app.handle()) {
                Ok(state) => state,
                Err(error) => {
                    eprintln!("notch: failed to load state: {error}");
                    use tauri_plugin_notification::NotificationExt;
                    let _ = app
                        .notification()
                        .builder()
                        .title("Notch")
                        .body(format!("Notch couldn't start: {error}"))
                        .show();
                    app.handle().exit(1);
                    return Ok(());
                }
            };
            app.manage(state);
            if let Err(error) = window::init_window(app.handle()) {
                eprintln!("notch: failed to initialize the notch window: {error}");
                if let Some(notch) = app.get_webview_window("notch") {
                    let _ = notch.show();
                }
            }
            desktop::apply_autostart(app.handle());
            desktop::register_shortcut(app.handle());
            if let Err(error) = desktop::setup_tray(app.handle()) {
                eprintln!("notch: could not create the tray icon: {error}");
            }
            desktop::warn_if_wayland(app.handle());
            reminders::spawn_scheduler(app.handle().clone());

            let handle = app.handle().clone();
            if let Some(notch) = app.get_webview_window("notch") {
                notch.on_window_event(move |event| match event {
                    tauri::WindowEvent::Focused(focused) => {
                        if *focused {
                            handle
                                .state::<state::AppState>()
                                .blur_epoch
                                .fetch_add(1, Ordering::SeqCst);
                        } else {
                            let epoch = handle
                                .state::<state::AppState>()
                                .blur_epoch
                                .fetch_add(1, Ordering::SeqCst)
                                + 1;
                            let app = handle.clone();
                            tauri::async_runtime::spawn(async move {
                                tokio::time::sleep(std::time::Duration::from_millis(180)).await;
                                let app_state = app.state::<state::AppState>();
                                if app_state.blur_epoch.load(Ordering::SeqCst) != epoch {
                                    return;
                                }
                                if !app_state.expanded.load(Ordering::SeqCst) {
                                    return;
                                }
                                if let Some(notch) = app.get_webview_window("notch") {
                                    if notch.is_focused().unwrap_or(false) {
                                        return;
                                    }
                                }
                                if let Err(error) = window::set_expanded(&app, false) {
                                    eprintln!("notch: failed to collapse on focus loss: {error}");
                                }
                            });
                        }
                    }
                    tauri::WindowEvent::ScaleFactorChanged { .. } => {
                        let expanded = handle
                            .state::<state::AppState>()
                            .expanded
                            .load(Ordering::SeqCst);
                        if let Err(error) = window::reapply(&handle, expanded) {
                            eprintln!("notch: failed to recenter after a scale change: {error}");
                        }
                    }
                    _ => {}
                });
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
