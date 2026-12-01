use std::collections::HashMap;
use std::sync::Mutex;

use rusqlite::Connection;

use crate::models::{ActionKind, ActionProposal, Message};
use crate::{messages, reminders, todos};

#[derive(Default)]
pub struct PendingActions {
    actions: Mutex<HashMap<String, ActionProposal>>,
}

impl PendingActions {
    pub fn insert(&self, proposal: ActionProposal) {
        if let Ok(mut actions) = self.actions.lock() {
            actions.insert(proposal.id.clone(), proposal);
        }
    }

    pub fn take(&self, id: &str) -> Option<ActionProposal> {
        self.actions.lock().ok()?.remove(id)
    }

    pub fn clear(&self) {
        if let Ok(mut actions) = self.actions.lock() {
            actions.clear();
        }
    }
}

pub fn apply(conn: &Connection, proposal: &ActionProposal) -> Result<Message, String> {
    let note = match proposal.kind {
        ActionKind::AddTodo => {
            todos::add(conn, &proposal.title)?;
            format!("To-do added: {}", proposal.title)
        }
        ActionKind::AddReminder => {
            let due_at_utc = proposal
                .due_at_utc
                .ok_or_else(|| "The reminder has no due time.".to_string())?;
            reminders::add(conn, &proposal.title, due_at_utc)?;
            format!("Reminder added: {} · {}", proposal.title, proposal.label)
        }
    };
    messages::append(conn, "note", &note)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        (dir, conn)
    }

    fn sample_todo_proposal() -> ActionProposal {
        ActionProposal {
            id: "a1".into(),
            kind: ActionKind::AddTodo,
            title: "Buy milk".into(),
            due_at_local: None,
            due_at_utc: None,
            label: "Buy milk".into(),
        }
    }

    fn sample_reminder_proposal(due_at_utc: i64) -> ActionProposal {
        ActionProposal {
            id: "a2".into(),
            kind: ActionKind::AddReminder,
            title: "Call dentist".into(),
            due_at_local: Some("2030-01-02T09:00".into()),
            due_at_utc: Some(due_at_utc),
            label: "Wed 09:00".into(),
        }
    }

    #[test]
    fn a_proposal_can_only_be_taken_once() {
        let store = PendingActions::default();
        store.insert(ActionProposal {
            id: "a1".into(),
            ..sample_todo_proposal()
        });
        assert!(store.take("a1").is_some());
        assert!(store.take("a1").is_none());
    }

    #[test]
    fn applying_a_reminder_writes_the_row_and_a_note() {
        let (_dir, conn) = test_db();
        let proposal = sample_reminder_proposal(1_800_000_000_000);
        let note = apply(&conn, &proposal).unwrap();
        assert_eq!(note.role, "note");
        assert!(note.content.contains("Reminder added"));
        assert_eq!(crate::reminders::list(&conn).unwrap().len(), 1);
    }

    #[test]
    fn applying_a_todo_writes_the_row_and_a_note() {
        let (_dir, conn) = test_db();
        let note = apply(&conn, &sample_todo_proposal()).unwrap();
        assert_eq!(note.role, "note");
        assert!(note.content.contains("To-do added"));
        assert_eq!(crate::todos::list(&conn).unwrap().len(), 1);
    }
}
