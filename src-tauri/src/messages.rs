use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::models::Message;
use crate::time::now_ms;

const COLUMNS: &str = "id, role, content, created_at";

fn row_to_message(row: &Row<'_>) -> rusqlite::Result<Message> {
    Ok(Message {
        id: row.get("id")?,
        role: row.get("role")?,
        content: row.get("content")?,
        created_at: row.get("created_at")?,
    })
}

fn get(conn: &Connection, id: i64) -> Result<Message, String> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM messages WHERE id = ?1"),
        params![id],
        row_to_message,
    )
    .optional()
    .map_err(|e| format!("could not read the message: {e}"))?
    .ok_or_else(|| "Message not found.".to_string())
}

pub fn list(conn: &Connection) -> Result<Vec<Message>, String> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLUMNS} FROM (
                SELECT {COLUMNS} FROM messages ORDER BY id DESC LIMIT 100
             ) ORDER BY id ASC"
        ))
        .map_err(|e| format!("could not read the chat history: {e}"))?;
    let rows = statement
        .query_map([], row_to_message)
        .map_err(|e| format!("could not read the chat history: {e}"))?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| format!("could not read the chat history: {e}"))
}

pub fn append(conn: &Connection, role: &str, content: &str) -> Result<Message, String> {
    conn.execute(
        "INSERT INTO messages (role, content, created_at) VALUES (?1, ?2, ?3)",
        params![role, content, now_ms()],
    )
    .map_err(|e| format!("could not save the message: {e}"))?;
    get(conn, conn.last_insert_rowid())
}

pub fn clear(conn: &Connection) -> Result<(), String> {
    conn.execute("DELETE FROM messages", [])
        .map_err(|e| format!("could not clear the chat history: {e}"))?;
    Ok(())
}

pub fn recent_context(conn: &Connection, limit: usize) -> Result<Vec<Message>, String> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLUMNS} FROM (
                SELECT {COLUMNS} FROM messages
                WHERE role IN ('user', 'assistant')
                ORDER BY id DESC LIMIT ?1
             ) ORDER BY id ASC"
        ))
        .map_err(|e| format!("could not read the chat context: {e}"))?;
    let rows = statement
        .query_map(params![limit as i64], row_to_message)
        .map_err(|e| format!("could not read the chat context: {e}"))?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| format!("could not read the chat context: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        (dir, conn)
    }

    #[test]
    fn context_keeps_last_24_excludes_notes_and_orders_oldest_first() {
        let (_dir, conn) = test_db();
        for i in 0..40 {
            append(
                &conn,
                if i % 5 == 0 { "note" } else { "user" },
                &format!("m{i}"),
            )
            .unwrap();
        }
        let ctx = recent_context(&conn, 24).unwrap();
        assert_eq!(ctx.len(), 24);
        assert!(ctx.iter().all(|m| m.role != "note"));
        let ids: Vec<i64> = ctx.iter().map(|m| m.id).collect();
        assert!(ids.windows(2).all(|w| w[0] < w[1]));
    }
}
