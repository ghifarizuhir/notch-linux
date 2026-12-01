#[tauri::command]
pub fn set_expanded(app: tauri::AppHandle, expanded: bool) -> Result<(), String> {
    crate::window::set_expanded(&app, expanded)
}
