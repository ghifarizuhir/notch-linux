use std::path::Path;

use rusqlite::Connection;

const SCHEMA_V1: &str = r#"
CREATE TABLE todos (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  title TEXT NOT NULL,
  done INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL,
  completed_at INTEGER
);
CREATE TABLE reminders (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  title TEXT NOT NULL,
  due_at_utc INTEGER NOT NULL,
  fired_at INTEGER,
  done INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
);
CREATE TABLE messages (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  role TEXT NOT NULL,
  content TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
"#;

pub fn open(path: &Path) -> Result<Connection, String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("could not create {}: {e}", parent.display()))?;
    }

    let mut conn =
        Connection::open(path).map_err(|e| format!("could not open {}: {e}", path.display()))?;
    conn.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;",
    )
    .map_err(|e| format!("could not configure the database: {e}"))?;
    migrate(&mut conn)?;
    Ok(conn)
}

fn migrate(conn: &mut Connection) -> Result<(), String> {
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| format!("could not read the database version: {e}"))?;

    match version {
        0 => {
            let tx = conn
                .transaction()
                .map_err(|e| format!("could not start the migration: {e}"))?;
            tx.execute_batch(SCHEMA_V1)
                .map_err(|e| format!("could not create the schema: {e}"))?;
            tx.pragma_update(None, "user_version", 1)
                .map_err(|e| format!("could not record the schema version: {e}"))?;
            tx.commit()
                .map_err(|e| format!("could not commit the migration: {e}"))?;
            Ok(())
        }
        1 => Ok(()),
        newer => Err(format!(
            "the database was created by a newer Notch (schema {newer})"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_to_version_one_and_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/notch.db");
        {
            let conn = open(&path).unwrap();
            let v: i64 = conn
                .query_row("PRAGMA user_version", [], |r| r.get(0))
                .unwrap();
            assert_eq!(v, 1);
            let count: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('todos','reminders','messages')",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(count, 3);
            let timeout: i64 = conn
                .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
                .unwrap();
            assert_eq!(timeout, 5000);
        }
        open(&path).unwrap();
    }
}
