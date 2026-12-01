use chrono::{Local, NaiveDateTime, TimeZone, Utc};
use rusqlite::{Connection, OptionalExtension, Row, params};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::models::Reminder;
use crate::state::AppState;
use crate::time::now_ms;
use crate::validate;

const COLUMNS: &str = "id, title, due_at_utc, fired_at, done, created_at";

fn row_to_reminder(row: &Row<'_>) -> rusqlite::Result<Reminder> {
    let done: i64 = row.get("done")?;
    Ok(Reminder {
        id: row.get("id")?,
        title: row.get("title")?,
        due_at_utc: row.get("due_at_utc")?,
        fired_at: row.get("fired_at")?,
        done: done != 0,
        created_at: row.get("created_at")?,
    })
}

fn get(conn: &Connection, id: i64) -> Result<Reminder, String> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM reminders WHERE id = ?1"),
        params![id],
        row_to_reminder,
    )
    .optional()
    .map_err(|e| format!("could not read the reminder: {e}"))?
    .ok_or_else(|| "Reminder not found.".to_string())
}

fn collect(statement: &mut rusqlite::Statement<'_>) -> Result<Vec<Reminder>, String> {
    let rows = statement
        .query_map([], row_to_reminder)
        .map_err(|e| format!("could not read reminders: {e}"))?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| format!("could not read reminders: {e}"))
}

pub fn list(conn: &Connection) -> Result<Vec<Reminder>, String> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLUMNS} FROM reminders ORDER BY done ASC, due_at_utc ASC"
        ))
        .map_err(|e| format!("could not read reminders: {e}"))?;
    collect(&mut statement)
}

pub fn add(conn: &Connection, title: &str, due_at_utc: i64) -> Result<Reminder, String> {
    let title = validate::title(title)?;
    conn.execute(
        "INSERT INTO reminders (title, due_at_utc, done, created_at) VALUES (?1, ?2, 0, ?3)",
        params![title, due_at_utc, now_ms()],
    )
    .map_err(|e| format!("could not add the reminder: {e}"))?;
    get(conn, conn.last_insert_rowid())
}

pub fn set_done(conn: &Connection, id: i64, done: bool) -> Result<Reminder, String> {
    let changed = conn
        .execute(
            "UPDATE reminders SET done = ?1 WHERE id = ?2",
            params![done as i64, id],
        )
        .map_err(|e| format!("could not update the reminder: {e}"))?;
    if changed == 0 {
        return Err("Reminder not found.".to_string());
    }
    get(conn, id)
}

pub fn delete(conn: &Connection, id: i64) -> Result<(), String> {
    let changed = conn
        .execute("DELETE FROM reminders WHERE id = ?1", params![id])
        .map_err(|e| format!("could not delete the reminder: {e}"))?;
    if changed == 0 {
        return Err("Reminder not found.".to_string());
    }
    Ok(())
}

pub fn due_now(conn: &Connection, now_ms: i64) -> Result<Vec<Reminder>, String> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLUMNS} FROM reminders
             WHERE due_at_utc <= ?1 AND fired_at IS NULL AND done = 0
             ORDER BY due_at_utc ASC"
        ))
        .map_err(|e| format!("could not read due reminders: {e}"))?;
    let rows = statement
        .query_map(params![now_ms], row_to_reminder)
        .map_err(|e| format!("could not read due reminders: {e}"))?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| format!("could not read due reminders: {e}"))
}

pub fn upcoming(conn: &Connection, now_ms: i64, limit: usize) -> Result<Vec<Reminder>, String> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLUMNS} FROM reminders
             WHERE done = 0 AND due_at_utc > ?1
             ORDER BY due_at_utc ASC LIMIT ?2"
        ))
        .map_err(|e| format!("could not read upcoming reminders: {e}"))?;
    let rows = statement
        .query_map(params![now_ms, limit as i64], row_to_reminder)
        .map_err(|e| format!("could not read upcoming reminders: {e}"))?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| format!("could not read upcoming reminders: {e}"))
}

pub fn mark_fired(conn: &Connection, ids: &[i64], fired_at: i64) -> Result<Vec<i64>, String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|e| format!("could not start the reminder update: {e}"))?;
    let mut claimed = Vec::new();
    for id in ids {
        let changed = transaction
            .execute(
                "UPDATE reminders SET fired_at = ?1 WHERE id = ?2 AND fired_at IS NULL",
                params![fired_at, id],
            )
            .map_err(|e| format!("could not mark the reminder as fired: {e}"))?;
        if changed > 0 {
            claimed.push(*id);
        }
    }
    transaction
        .commit()
        .map_err(|e| format!("could not commit the reminder update: {e}"))?;
    Ok(claimed)
}

pub fn parse_local_in<Tz: TimeZone>(input: &str, tz: Tz) -> Result<i64, String> {
    let naive = NaiveDateTime::parse_from_str(input, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(input, "%Y-%m-%dT%H:%M:%S"))
        .map_err(|_| "Use a date and time like 2026-12-02T09:30.".to_string())?;
    let local = tz.from_local_datetime(&naive).single().ok_or_else(|| {
        "That local time doesn't exist or is ambiguous; pick another.".to_string()
    })?;
    Ok(local.timestamp_millis())
}

pub fn parse_local_datetime(input: &str) -> Result<i64, String> {
    parse_local_in(input, Local)
}

pub fn format_label_in<Tz: TimeZone>(due_at_utc: i64, tz: Tz) -> String
where
    Tz::Offset: std::fmt::Display,
{
    let Some(due) = Utc.timestamp_millis_opt(due_at_utc).single() else {
        return due_at_utc.to_string();
    };
    let due = due.with_timezone(&tz);
    let now = Utc
        .timestamp_millis_opt(now_ms())
        .single()
        .map(|now| now.with_timezone(&tz));

    let days_away = now
        .map(|now| (due.date_naive() - now.date_naive()).num_days())
        .unwrap_or(0);
    if days_away.abs() <= 7 {
        due.format("%a %H:%M").to_string()
    } else {
        due.format("%b %-d, %H:%M").to_string()
    }
}

pub fn format_label(due_at_utc: i64) -> String {
    format_label_in(due_at_utc, Local)
}

/// Fire every reminder that is due and hasn't been fired yet.
pub fn fire_due(app: &AppHandle) -> Result<usize, String> {
    let now = now_ms();
    let (due, claimed) = {
        let state = app.state::<AppState>();
        let conn = state
            .db
            .lock()
            .map_err(|_| "the database lock was poisoned".to_string())?;
        let due = due_now(&conn, now)?;
        let claimed = if due.is_empty() {
            Vec::new()
        } else {
            let ids: Vec<i64> = due.iter().map(|reminder| reminder.id).collect();
            mark_fired(&conn, &ids, now)?
        };
        (due, claimed)
    };

    let due: Vec<_> = due
        .into_iter()
        .filter(|reminder| claimed.contains(&reminder.id))
        .collect();
    if due.is_empty() {
        return Ok(0);
    }

    for reminder in &due {
        if let Err(error) = app
            .notification()
            .builder()
            .title("Reminder")
            .body(&reminder.title)
            .show()
        {
            eprintln!("notch: could not show a reminder notification: {error}");
        }
    }

    let _ = app.emit("reminders://changed", ());
    Ok(due.len())
}

pub fn spawn_scheduler(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            if let Err(error) = fire_due(&app) {
                eprintln!("notch: reminder scheduler error: {error}");
            }
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        (dir, conn)
    }

    fn add_at(conn: &Connection, title: &str, due: i64) -> Reminder {
        add(conn, title, due).unwrap()
    }

    #[test]
    fn parses_local_minute_precision_in_a_fixed_zone() {
        let tz = chrono::FixedOffset::east_opt(7 * 3600).unwrap();
        let ms = parse_local_in("2026-12-02T09:30", tz).unwrap();
        assert_eq!(ms, 1796178600000); // 2026-12-02T02:30:00Z
        assert!(parse_local_in("tomorrow 9", tz).is_err());
    }

    #[test]
    fn accepts_an_optional_seconds_suffix() {
        let tz = chrono::FixedOffset::east_opt(7 * 3600).unwrap();
        assert_eq!(
            parse_local_in("2026-12-02T09:30:00", tz).unwrap(),
            parse_local_in("2026-12-02T09:30", tz).unwrap()
        );
    }

    #[test]
    fn rejects_nonexistent_and_ambiguous_dst_times() {
        let tz = chrono_tz::America::New_York;
        assert!(parse_local_in("2026-03-08T02:30", tz).is_err()); // spring forward
        assert!(parse_local_in("2026-11-01T01:30", tz).is_err()); // fall back
    }

    #[test]
    fn due_now_selects_only_unfired_undone_past_due() {
        let (_dir, conn) = test_db();
        let past = add_at(&conn, "past", 1_000);
        add_at(&conn, "future", 20_000);
        let done = add_at(&conn, "done", 500);
        set_done(&conn, done.id, true).unwrap();
        let due = due_now(&conn, 5_000).unwrap();
        assert_eq!(due.iter().map(|r| r.id).collect::<Vec<_>>(), vec![past.id]);
        let claimed = mark_fired(&conn, &[past.id], 5_000).unwrap();
        assert_eq!(claimed, vec![past.id]);
        assert!(mark_fired(&conn, &[past.id], 6_000).unwrap().is_empty());
        assert!(due_now(&conn, 6_000).unwrap().is_empty());
        assert!(due_now(&conn, 10_000).unwrap().is_empty()); // past fired; future not due; done excluded
    }

    #[test]
    fn formats_a_local_label_for_the_test_zone() {
        let tz = chrono::FixedOffset::east_opt(7 * 3600).unwrap();
        let label = format_label_in(1_796_178_600_000, tz);
        assert!(label.contains("Wed 09:30"), "unexpected label: {label}");
    }
}
