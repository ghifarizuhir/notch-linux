use tauri::{AppHandle, Emitter, State};

use crate::models::Todo;
use crate::state::AppState;
use crate::todos;

fn lock_db(state: &AppState) -> Result<std::sync::MutexGuard<'_, rusqlite::Connection>, String> {
    state
        .db
        .lock()
        .map_err(|_| "the database lock was poisoned".to_string())
}

#[tauri::command]
pub fn list_todos(state: State<'_, AppState>) -> Result<Vec<Todo>, String> {
    let conn = lock_db(&state)?;
    todos::list(&conn)
}

#[tauri::command]
pub fn add_todo(
    app: AppHandle,
    state: State<'_, AppState>,
    title: String,
) -> Result<Todo, String> {
    let todo = {
        let conn = lock_db(&state)?;
        todos::add(&conn, &title)?
    };
    let _ = app.emit("todos://changed", ());
    Ok(todo)
}

#[tauri::command]
pub fn set_todo_done(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    done: bool,
) -> Result<Todo, String> {
    let todo = {
        let conn = lock_db(&state)?;
        todos::set_done(&conn, id, done)?
    };
    let _ = app.emit("todos://changed", ());
    Ok(todo)
}

#[tauri::command]
pub fn delete_todo(app: AppHandle, state: State<'_, AppState>, id: i64) -> Result<(), String> {
    {
        let conn = lock_db(&state)?;
        todos::delete(&conn, id)?;
    }
    let _ = app.emit("todos://changed", ());
    Ok(())
}

#[tauri::command]
pub fn clear_completed_todos(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    {
        let conn = lock_db(&state)?;
        todos::clear_completed(&conn)?;
    }
    let _ = app.emit("todos://changed", ());
    Ok(())
}
