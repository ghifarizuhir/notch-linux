use chrono::{DateTime, FixedOffset};

pub fn system_prompt(
    now: DateTime<FixedOffset>,
    todos: &[String],
    reminders: &[(String, i64)],
) -> String {
    let offset_seconds = now.offset().local_minus_utc();
    let sign = if offset_seconds < 0 { '-' } else { '+' };
    let offset_seconds = offset_seconds.abs();
    let offset = format!(
        "UTC{sign}{:02}:{:02}",
        offset_seconds / 3600,
        (offset_seconds % 3600) / 60
    );

    let mut prompt = format!(
        "You are Notch, a concise desktop assistant. The current local time is {} ({offset}), {}.\n",
        now.format("%Y-%m-%d %H:%M"),
        now.format("%A")
    );

    prompt.push_str("\nOpen to-dos:\n");
    if todos.is_empty() {
        prompt.push_str("- (none)\n");
    } else {
        for title in todos.iter().take(20) {
            prompt.push_str(&format!("- {title}\n"));
        }
    }

    prompt.push_str("\nUpcoming reminders:\n");
    if reminders.is_empty() {
        prompt.push_str("- (none)\n");
    } else {
        for (title, due_at_utc) in reminders.iter().take(10) {
            let due = DateTime::from_timestamp_millis(*due_at_utc)
                .map(|due| {
                    due.with_timezone(now.offset())
                        .format("%Y-%m-%d %H:%M")
                        .to_string()
                })
                .unwrap_or_else(|| due_at_utc.to_string());
            prompt.push_str(&format!("- {title} — {due}\n"));
        }
    }

    prompt.push_str(
        "\nWhen the user asks to add a to-do or set a reminder, call add_todo or add_reminder. \
         Never claim it was created: the app asks the user to confirm first.\n\
         Answer questions about what's on the user's plate from the lists above.\n",
    );

    prompt
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn prompt_includes_local_time_and_open_items_but_not_notes() {
        let now = chrono::FixedOffset::east_opt(7 * 3600)
            .unwrap()
            .with_ymd_and_hms(2026, 12, 1, 16, 21, 0)
            .unwrap();
        let p = system_prompt(
            now,
            &["Buy milk".into()],
            &[("Call dentist".into(), 1_796_178_600_000)],
        );
        assert!(p.contains("UTC+07:00"));
        assert!(p.contains("Buy milk"));
        assert!(p.contains("Call dentist"));
        assert!(!p.to_lowercase().contains("role: note"));
    }

    #[test]
    fn prompt_names_the_creation_tools() {
        let now = chrono::FixedOffset::east_opt(0)
            .unwrap()
            .with_ymd_and_hms(2026, 12, 1, 12, 0, 0)
            .unwrap();
        let p = system_prompt(now, &[], &[]);
        assert!(p.contains("add_todo"));
        assert!(p.contains("add_reminder"));
        assert!(p.contains("confirm"));
    }
}
