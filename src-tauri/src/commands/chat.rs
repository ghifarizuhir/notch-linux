use std::sync::atomic::Ordering;

use chrono::Local;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio_util::sync::CancellationToken;

use crate::chat::openrouter::{self, ChatMessage};
use crate::chat::prompt;
use crate::messages;
use crate::models::Message;
use crate::reminders;
use crate::state::AppState;
use crate::time::now_ms;
use crate::todos;

fn lock_db(state: &AppState) -> Result<std::sync::MutexGuard<'_, rusqlite::Connection>, String> {
    state
        .db
        .lock()
        .map_err(|_| "the database lock was poisoned".to_string())
}

#[tauri::command]
pub fn list_messages(state: State<'_, AppState>) -> Result<Vec<Message>, String> {
    let conn = lock_db(&state)?;
    messages::list(&conn)
}

#[tauri::command]
pub fn send_chat(
    app: AppHandle,
    state: State<'_, AppState>,
    content: String,
) -> Result<(), String> {
    let content = content.trim().to_string();
    if content.is_empty() {
        return Err("Type a message first.".to_string());
    }
    if content.chars().count() > 4_000 {
        return Err("That message is too long (4,000 characters max).".to_string());
    }

    if state.streaming.swap(true, Ordering::SeqCst) {
        return Err("A reply is already streaming.".to_string());
    }

    let (api_key, model) = match state.config.lock() {
        Ok(config) => (config.api_key.clone(), config.model.clone()),
        Err(_) => {
            state.streaming.store(false, Ordering::SeqCst);
            return Err("The config lock was poisoned.".to_string());
        }
    };

    let api_key = match api_key {
        Some(key) if !key.trim().is_empty() => key,
        _ => {
            state.streaming.store(false, Ordering::SeqCst);
            return Err("Add your OpenRouter key in Settings.".to_string());
        }
    };

    let chat_messages = {
        let conn = match lock_db(&state) {
            Ok(conn) => conn,
            Err(error) => {
                state.streaming.store(false, Ordering::SeqCst);
                return Err(error);
            }
        };

        let context = match messages::recent_context(&conn, 24) {
            Ok(context) => context,
            Err(error) => {
                state.streaming.store(false, Ordering::SeqCst);
                return Err(error);
            }
        };

        let todos = match todos::open_titles(&conn, 20) {
            Ok(todos) => todos,
            Err(error) => {
                state.streaming.store(false, Ordering::SeqCst);
                return Err(error);
            }
        };

        let reminders = match reminders::upcoming(&conn, now_ms(), 10) {
            Ok(reminders) => reminders
                .into_iter()
                .map(|reminder| (reminder.title, reminder.due_at_utc))
                .collect::<Vec<_>>(),
            Err(error) => {
                state.streaming.store(false, Ordering::SeqCst);
                return Err(error);
            }
        };

        if let Err(error) = messages::append(&conn, "user", &content) {
            state.streaming.store(false, Ordering::SeqCst);
            return Err(error);
        }

        let system = prompt::system_prompt(Local::now().fixed_offset(), &todos, &reminders);
        let mut chat = Vec::with_capacity(context.len() + 1);
        chat.push(ChatMessage {
            role: "system".to_string(),
            content: system,
        });
        for message in context {
            chat.push(ChatMessage {
                role: message.role,
                content: message.content,
            });
        }
        chat.push(ChatMessage {
            role: "user".to_string(),
            content: content.clone(),
        });
        chat
    };

    let cancel = CancellationToken::new();
    match state.chat_cancel.lock() {
        Ok(mut slot) => *slot = Some(cancel.clone()),
        Err(_) => {
            state.streaming.store(false, Ordering::SeqCst);
            return Err("The chat lock was poisoned.".to_string());
        }
    }

    let http = state.http.clone();
    let emit_app = app.clone();
    tauri::async_runtime::spawn(async move {
        let stream_app = emit_app.clone();
        let result = openrouter::stream_completion(
            &http,
            &api_key,
            &model,
            &chat_messages,
            &[],
            cancel,
            move |text| {
                let _ = stream_app.emit("chat://delta", json!({ "text": text }));
            },
        )
        .await;

        match result {
            Ok(outcome) => {
                if !outcome.text.is_empty() {
                    let state = app.state::<AppState>();
                    if let Ok(conn) = state.db.lock() {
                        let _ = messages::append(&conn, "assistant", &outcome.text);
                    }
                }
                let _ = app.emit("chat://done", json!({ "cancelled": outcome.cancelled }));
            }
            Err(message) => {
                let _ = app.emit("chat://error", json!({ "message": message }));
            }
        }

        let state = app.state::<AppState>();
        state.streaming.store(false, Ordering::SeqCst);
        if let Ok(mut slot) = state.chat_cancel.lock() {
            *slot = None;
        }
    });

    Ok(())
}

#[tauri::command]
pub fn cancel_chat(state: State<'_, AppState>) -> Result<(), String> {
    if let Ok(slot) = state.chat_cancel.lock() {
        if let Some(cancel) = slot.as_ref() {
            cancel.cancel();
        }
    }
    Ok(())
}

#[tauri::command]
pub fn new_chat(state: State<'_, AppState>) -> Result<(), String> {
    if state.streaming.load(Ordering::SeqCst) {
        return Err("Stop the current reply before starting a new chat.".to_string());
    }
    let conn = lock_db(&state)?;
    messages::clear(&conn)
}
