use tauri::{AppHandle, State};

use crate::config::{self, ConfigFile, PublicConfig};
use crate::state::AppState;

fn update(state: &AppState, change: impl FnOnce(&mut ConfigFile)) -> Result<PublicConfig, String> {
    let mut config = state
        .config
        .lock()
        .map_err(|_| "the config lock was poisoned".to_string())?;
    change(&mut config);
    config::save(&state.config_path, &config)?;
    Ok(config::public(&config))
}

#[tauri::command]
pub fn get_public_config(state: State<'_, AppState>) -> Result<PublicConfig, String> {
    let config = state
        .config
        .lock()
        .map_err(|_| "the config lock was poisoned".to_string())?;
    Ok(config::public(&config))
}

#[tauri::command]
pub fn save_api_key(state: State<'_, AppState>, key: String) -> Result<PublicConfig, String> {
    let key = key.trim().to_string();
    if key.is_empty() {
        return Err("API key cannot be empty.".to_string());
    }
    update(&state, |config| config.api_key = Some(key))
}

#[tauri::command]
pub fn clear_api_key(state: State<'_, AppState>) -> Result<PublicConfig, String> {
    update(&state, |config| config.api_key = None)
}

#[tauri::command]
pub fn save_model(state: State<'_, AppState>, model: String) -> Result<PublicConfig, String> {
    let model = model.trim().to_string();
    if model.is_empty() {
        return Err("Model cannot be empty.".to_string());
    }
    update(&state, |config| config.model = model)
}

#[tauri::command]
pub fn set_last_tab(state: State<'_, AppState>, tab: String) -> Result<(), String> {
    if !matches!(tab.as_str(), "chat" | "todos" | "reminders" | "settings") {
        return Err(format!("unknown tab: {tab}"));
    }
    update(&state, |config| config.last_tab = tab)?;
    Ok(())
}

#[tauri::command]
pub fn set_launch_at_login(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<PublicConfig, String> {
    let _ = &app;
    let public = update(&state, |config| config.launch_at_login = enabled)?;

    #[cfg(not(debug_assertions))]
    {
        use tauri_plugin_autostart::ManagerExt;
        let manager = app.autolaunch();
        let result = if enabled {
            manager.enable()
        } else {
            manager.disable()
        };
        if let Err(error) = result {
            return Err(format!("Could not update autostart: {error}"));
        }
    }

    Ok(public)
}
