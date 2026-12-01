use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::models::Todo;
use crate::time::now_ms;
use crate::validate;

const COLUMNS: &str = "id, title, done, created_at, completed_at";

fn row_to_todo(row: &Row<'_>) -> rusqlite::Result<Todo> {
    let done: i64 = row.get("done")?;
    Ok(Todo {
        id: row.get("id")?,
        title: row.get("title")?,
        done: done != 0,
        created_at: row.get("created_at")?,
        completed_at: row.get("completed_at")?,
    })
}

fn get(conn: &Connection, id: i64) -> Result<Todo, String> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM todos WHERE id = ?1"),
        params![id],
        row_to_todo,
    )
    .optional()
    .map_err(|e| format!("could not read the to-do: {e}"))?
    .ok_or_else(|| "To-do not found.".to_string())
}

pub fn list(conn: &Connection) -> Result<Vec<Todo>, String> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLUMNS} FROM todos ORDER BY done ASC, created_at DESC, id DESC"
        ))
        .map_err(|e| format!("could not read the to-do list: {e}"))?;
    let rows = statement
        .query_map([], row_to_todo)
        .map_err(|e| format!("could not read the to-do list: {e}"))?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| format!("could not read the to-do list: {e}"))
}

pub fn add(conn: &Connection, title: &str) -> Result<Todo, String> {
    let title = validate::title(title)?;
    conn.execute(
        "INSERT INTO todos (title, done, created_at) VALUES (?1, 0, ?2)",
        params![title, now_ms()],
    )
    .map_err(|e| format!("could not add the to-do: {e}"))?;
    get(conn, conn.last_insert_rowid())
}

pub fn set_done(conn: &Connection, id: i64, done: bool) -> Result<Todo, String> {
    let completed_at = if done { Some(now_ms()) } else { None };
    let changed = conn
        .execute(
            "UPDATE todos SET done = ?1, completed_at = ?2 WHERE id = ?3",
            params![done as i64, completed_at, id],
        )
        .map_err(|e| format!("could not update the to-do: {e}"))?;
    if changed == 0 {
        return Err("To-do not found.".to_string());
    }
    get(conn, id)
}

pub fn delete(conn: &Connection, id: i64) -> Result<(), String> {
    let changed = conn
        .execute("DELETE FROM todos WHERE id = ?1", params![id])
        .map_err(|e| format!("could not delete the to-do: {e}"))?;
    if changed == 0 {
        return Err("To-do not found.".to_string());
    }
    Ok(())
}

pub fn clear_completed(conn: &Connection) -> Result<(), String> {
    conn.execute("DELETE FROM todos WHERE done = 1", [])
        .map_err(|e| format!("could not clear completed to-dos: {e}"))?;
    Ok(())
}

pub fn open_titles(conn: &Connection, limit: usize) -> Result<Vec<String>, String> {
    let mut statement = conn
        .prepare(
            "SELECT title FROM todos WHERE done = 0 ORDER BY created_at DESC, id DESC LIMIT ?1",
        )
        .map_err(|e| format!("could not read open to-dos: {e}"))?;
    let rows = statement
        .query_map(params![limit as i64], |row| row.get(0))
        .map_err(|e| format!("could not read open to-dos: {e}"))?;
    rows.collect::<rusqlite::Result<Vec<String>>>()
        .map_err(|e| format!("could not read open to-dos: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        (dir, conn)
    }

    #[test]
    fn add_list_toggle_and_delete() {
        let (_dir, conn) = db();
        let a = add(&conn, "  Buy milk ").unwrap();
        assert_eq!(a.title, "Buy milk");
        assert!(!a.done);
        let b = add(&conn, "Call mom").unwrap();
        let items = list(&conn).unwrap();
        assert_eq!(
            items.iter().map(|t| t.id).collect::<Vec<_>>(),
            vec![b.id, a.id]
        );
        let done = set_done(&conn, a.id, true).unwrap();
        assert!(done.done);
        assert!(done.completed_at.is_some());
        delete(&conn, b.id).unwrap();
        let c = add(&conn, "Walk dog").unwrap();
        assert_eq!(list(&conn).unwrap().len(), 2);
        assert_eq!(open_titles(&conn, 10).unwrap(), vec![c.title.clone()]);
    }

    #[test]
    fn clear_completed_only_removes_done_rows() {
        let (_dir, conn) = db();
        let a = add(&conn, "done").unwrap();
        add(&conn, "open").unwrap();
        set_done(&conn, a.id, true).unwrap();
        clear_completed(&conn).unwrap();
        let left = list(&conn).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].title, "open");
    }
}
