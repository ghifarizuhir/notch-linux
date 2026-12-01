use std::sync::atomic::Ordering;

use chrono::Local;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::chat::actions;
use crate::chat::openrouter::{self, ChatMessage};
use crate::chat::prompt;
use crate::chat::tools;
use crate::messages;
use crate::models::{ActionKind, ActionProposal, Message};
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
    start_chat(app, state, Some(content))
}

#[tauri::command]
pub fn retry_chat(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    start_chat(app, state, None)
}

fn start_chat(
    app: AppHandle,
    state: State<'_, AppState>,
    content: Option<String>,
) -> Result<(), String> {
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

        if content.is_none() && context.last().map(|message| message.role.as_str()) != Some("user")
        {
            state.streaming.store(false, Ordering::SeqCst);
            return Err("There is nothing to retry.".to_string());
        }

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

        if let Some(content) = content.as_ref() {
            if let Err(error) = messages::append(&conn, "user", content) {
                state.streaming.store(false, Ordering::SeqCst);
                return Err(error);
            }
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
        if let Some(content) = content {
            chat.push(ChatMessage {
                role: "user".to_string(),
                content,
            });
        }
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
    let tool_definitions = tools::definitions();
    let emit_app = app.clone();
    tauri::async_runtime::spawn(async move {
        let stream_app = emit_app.clone();
        let result = openrouter::stream_completion(
            &http,
            &api_key,
            &model,
            &chat_messages,
            &tool_definitions,
            cancel,
            move |text| {
                let _ = stream_app.emit("chat://delta", json!({ "text": text }));
            },
        )
        .await;

        match result {
            Ok(outcome) => {
                let mut proposals = Vec::new();
                for call in outcome.tool_calls.iter().take(5) {
                    match tools::validate(&call.name, &call.arguments) {
                        Ok(validated) => {
                            let label = match validated.kind {
                                ActionKind::AddTodo => validated.title.clone(),
                                ActionKind::AddReminder => validated
                                    .due_at_utc
                                    .map(reminders::format_label)
                                    .unwrap_or_default(),
                            };
                            proposals.push(ActionProposal {
                                id: Uuid::new_v4().to_string(),
                                kind: validated.kind,
                                title: validated.title,
                                due_at_local: validated.due_at_local,
                                due_at_utc: validated.due_at_utc,
                                label,
                            });
                        }
                        Err(error) => {
                            log::warn!("notch: dropped invalid tool call: {error}");
                            let message = tools::rejection_message(&error);
                            let state = app.state::<AppState>();
                            if let Ok(conn) = state.db.lock() {
                                let _ = messages::append(&conn, "note", &message);
                            }
                            let _ = app.emit("chat://error", json!({ "message": message }));
                        }
                    }
                }

                if !proposals.is_empty() {
                    let state = app.state::<AppState>();
                    for proposal in &proposals {
                        state.pending_actions.insert(proposal.clone());
                    }
                    let _ = app.emit("chat://actions", json!({ "proposals": proposals }));
                }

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
pub fn confirm_action(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<Message, String> {
    let proposal = state
        .pending_actions
        .take(&id)
        .ok_or_else(|| "That action was already handled.".to_string())?;

    let note = {
        let conn = lock_db(&state)?;
        actions::apply(&conn, &proposal)?
    };

    match proposal.kind {
        ActionKind::AddTodo => {
            let _ = app.emit("todos://changed", ());
        }
        ActionKind::AddReminder => {
            let _ = app.emit("reminders://changed", ());
        }
    }

    Ok(note)
}

#[tauri::command]
pub fn cancel_action(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let _ = state.pending_actions.take(&id);
    Ok(())
}

#[tauri::command]
pub fn new_chat(state: State<'_, AppState>) -> Result<(), String> {
    if state.streaming.load(Ordering::SeqCst) {
        return Err("Stop the current reply before starting a new chat.".to_string());
    }
    let conn = lock_db(&state)?;
    messages::clear(&conn)?;
    state.pending_actions.clear();
    Ok(())
}
