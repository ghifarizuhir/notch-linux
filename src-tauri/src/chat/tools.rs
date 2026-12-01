use serde_json::{Value, json};

use crate::models::ActionKind;
use crate::reminders;
use crate::validate;

#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedAction {
    pub kind: ActionKind,
    pub title: String,
    pub due_at_local: Option<String>,
    pub due_at_utc: Option<i64>,
}

pub fn definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "add_todo",
                "description": "Add an item to the user's to-do list. Use only when the user asks to add a task.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "title": {
                            "type": "string",
                            "description": "The task title, without dates or times."
                        }
                    },
                    "required": ["title"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "add_reminder",
                "description": "Set a reminder for the user. Use only when the user asks to be reminded at a time.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "title": {
                            "type": "string",
                            "description": "What to remind the user about."
                        },
                        "local_datetime": {
                            "type": "string",
                            "description": "The local due date and time in YYYY-MM-DDTHH:MM format."
                        }
                    },
                    "required": ["title", "local_datetime"],
                    "additionalProperties": false
                }
            }
        }),
    ]
}

fn field<'a>(args: &'a Value, name: &str) -> Result<&'a str, String> {
    args.get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("The tool call is missing {name}."))
}

pub fn validate(name: &str, arguments: &str) -> Result<ValidatedAction, String> {
    let args: Value = serde_json::from_str(arguments)
        .map_err(|error| format!("The tool arguments were not valid JSON: {error}"))?;

    match name {
        "add_todo" => {
            let title = validate::title(field(&args, "title")?)?;
            Ok(ValidatedAction {
                kind: ActionKind::AddTodo,
                title,
                due_at_local: None,
                due_at_utc: None,
            })
        }
        "add_reminder" => {
            let title = validate::title(field(&args, "title")?)?;
            let local_datetime = field(&args, "local_datetime")?.to_string();
            let due_at_utc = reminders::parse_local_datetime(&local_datetime)?;
            Ok(ValidatedAction {
                kind: ActionKind::AddReminder,
                title,
                due_at_local: Some(local_datetime),
                due_at_utc: Some(due_at_utc),
            })
        }
        other => Err(format!("Unknown tool: {other}")),
    }
}

pub fn rejection_message(error: &str) -> String {
    format!("Couldn't create that action: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejection_message_explains_the_failure() {
        let message = rejection_message("That local time doesn't exist.");
        assert!(message.contains("That local time doesn't exist."));
        assert!(message.to_lowercase().contains("couldn't"));
    }

    #[test]
    fn validates_add_todo_and_trims() {
        let a = validate("add_todo", r#"{"title":"  Buy milk "}"#).unwrap();
        assert_eq!(a.title, "Buy milk");
        assert!(a.due_at_local.is_none());
    }

    #[test]
    fn validates_add_reminder_and_rejects_bad_input() {
        let a = validate(
            "add_reminder",
            r#"{"title":"Call dentist","local_datetime":"2030-01-02T09:00"}"#,
        )
        .unwrap();
        assert_eq!(a.title, "Call dentist");
        assert_eq!(a.due_at_local.as_deref(), Some("2030-01-02T09:00"));
        let with_seconds = validate(
            "add_reminder",
            r#"{"title":"Call dentist","local_datetime":"2030-01-02T09:00:00"}"#,
        )
        .unwrap();
        assert_eq!(with_seconds.due_at_utc, a.due_at_utc);
        assert!(validate("add_reminder", r#"{"title":"No time"}"#).is_err());
        assert!(
            validate(
                "add_reminder",
                r#"{"title":"Bad","local_datetime":"tomorrow"}"#
            )
            .is_err()
        );
        assert!(validate("delete_everything", "{}").is_err());
    }
}
