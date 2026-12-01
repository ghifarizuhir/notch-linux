use tauri::{AppHandle, Emitter, State};

use crate::models::Reminder;
use crate::reminders;
use crate::state::AppState;

fn lock_db(state: &AppState) -> Result<std::sync::MutexGuard<'_, rusqlite::Connection>, String> {
    state
        .db
        .lock()
        .map_err(|_| "the database lock was poisoned".to_string())
}

#[tauri::command]
pub fn list_reminders(state: State<'_, AppState>) -> Result<Vec<Reminder>, String> {
    let conn = lock_db(&state)?;
    reminders::list(&conn)
}

#[tauri::command]
pub fn add_reminder(
    app: AppHandle,
    state: State<'_, AppState>,
    title: String,
    local_datetime: String,
) -> Result<Reminder, String> {
    let due_at_utc = reminders::parse_local_datetime(&local_datetime)?;
    let reminder = {
        let conn = lock_db(&state)?;
        reminders::add(&conn, &title, due_at_utc)?
    };
    let _ = app.emit("reminders://changed", ());
    Ok(reminder)
}

#[tauri::command]
pub fn set_reminder_done(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    done: bool,
) -> Result<Reminder, String> {
    let reminder = {
        let conn = lock_db(&state)?;
        reminders::set_done(&conn, id, done)?
    };
    let _ = app.emit("reminders://changed", ());
    Ok(reminder)
}

#[tauri::command]
pub fn delete_reminder(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> Result<(), String> {
    {
        let conn = lock_db(&state)?;
        reminders::delete(&conn, id)?;
    }
    let _ = app.emit("reminders://changed", ());
    Ok(())
}
