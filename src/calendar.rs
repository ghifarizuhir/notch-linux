use std::env;
use std::fs;
use std::path::PathBuf;

use chrono::{DateTime, Local, NaiveDateTime, TimeZone, Utc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarEvent {
    pub summary: String,
    pub start: DateTime<Local>,
    pub end: Option<DateTime<Local>>,
}

pub fn discover_ics_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let Some(home) = env::var_os("HOME").map(PathBuf::from) else {
        return paths;
    };

    let direct = home.join(".config/notch/calendar.ics");
    if direct.is_file() {
        paths.push(direct);
    }

    // Evolution / GNOME Calendar local caches: ~/.local/share/evolution/calendar/*/calendar.ics
    let evo_dir = home.join(".local/share/evolution/calendar");
    if let Ok(entries) = fs::read_dir(evo_dir) {
        for entry in entries.flatten() {
            let p = entry.path().join("calendar.ics");
            if p.is_file() {
                paths.push(p);
            }
        }
    }

    // Generic local .ics directories (~/.calendars/*/*.ics, ~/.local/share/orage/*.ics)
    for base in [
        home.join(".calendars"),
        home.join(".local/share/orage"),
    ] {
        collect_ics_shallow(&base, &mut paths);
    }

    paths
}

fn collect_ics_shallow(dir: &PathBuf, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("ics") {
            out.push(p);
        } else if p.is_dir() {
            if let Ok(sub) = fs::read_dir(p) {
                for sub_entry in sub.flatten() {
                    let sp = sub_entry.path();
                    if sp.is_file() && sp.extension().and_then(|e| e.to_str()) == Some("ics") {
                        out.push(sp);
                    }
                }
            }
        }
    }
}

pub fn load_local_events() -> Vec<CalendarEvent> {
    let mut events = Vec::new();
    for path in discover_ics_paths() {
        if let Ok(raw) = fs::read_to_string(&path) {
            events.extend(parse_ics(&raw));
        }
    }
    events
}

pub fn parse_ics(content: &str) -> Vec<CalendarEvent> {
    // Unfold RFC 5545 continuation lines (CRLF or LF followed by space/tab)
    let normalized = content.replace("\r\n", "\n");
    let mut unfolded: Vec<String> = Vec::new();
    for line in normalized.lines() {
        if let Some(rest) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(last) = unfolded.last_mut() {
                last.push_str(rest);
                continue;
            }
        }
        unfolded.push(line.to_string());
    }

    let mut events = Vec::new();
    let mut in_event = false;
    let mut summary: Option<String> = None;
    let mut start: Option<DateTime<Local>> = None;
    let mut end: Option<DateTime<Local>> = None;

    for line in unfolded {
        if line == "BEGIN:VEVENT" {
            in_event = true;
            summary = None;
            start = None;
            end = None;
            continue;
        }
        if line == "END:VEVENT" {
            if in_event {
                if let (Some(sum), Some(st)) = (summary.take(), start.take()) {
                    let trimmed = sum.trim();
                    if !trimmed.is_empty() {
                        events.push(CalendarEvent {
                            summary: trimmed.to_string(),
                            start: st,
                            end: end.take(),
                        });
                    }
                }
            }
            in_event = false;
            continue;
        }
        if !in_event {
            continue;
        }
        let Some((key_raw, val)) = line.split_once(':') else {
            continue;
        };
        let key = key_raw.split(';').next().unwrap_or("");
        match key {
            "SUMMARY" => {
                summary = Some(
                    val.replace("\\,", ",")
                        .replace("\\;", ";")
                        .replace("\\n", " "),
                );
            }
            "DTSTART" => {
                start = parse_ics_datetime(val.trim());
            }
            "DTEND" => {
                end = parse_ics_datetime(val.trim());
            }
            _ => {}
        }
    }

    events
}

fn parse_ics_datetime(raw: &str) -> Option<DateTime<Local>> {
    // Skip all-day YYYYMMDD values so full-day banners don't hijack meeting glances.
    if raw.len() == 8 && raw.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if let Some(utc_str) = raw.strip_suffix('Z') {
        let naive = NaiveDateTime::parse_from_str(utc_str, "%Y%m%dT%H%M%S").ok()?;
        let utc_dt = Utc.from_utc_datetime(&naive);
        return Some(utc_dt.with_timezone(&Local));
    }
    let naive = NaiveDateTime::parse_from_str(raw, "%Y%m%dT%H%M%S").ok()?;
    Local.from_local_datetime(&naive).single()
}

pub fn upcoming_events_at(
    events: &[CalendarEvent],
    now: DateTime<Local>,
    limit: usize,
) -> Vec<CalendarEvent> {
    let cutoff = now - chrono::Duration::minutes(5);
    let horizon = now + chrono::Duration::hours(24);
    let mut list: Vec<CalendarEvent> = events
        .iter()
        .filter(|ev| {
            let active_or_future = ev.end.map(|e| e > now).unwrap_or(false) || ev.start >= cutoff;
            active_or_future && ev.start <= horizon
        })
        .cloned()
        .collect();
    list.sort_by_key(|ev| ev.start);
    list.truncate(limit);
    list
}

pub fn imminent_pill_label(events: &[CalendarEvent], now: DateTime<Local>) -> Option<String> {
    let next = upcoming_events_at(events, now, 1).into_iter().next()?;
    let diff_mins = (next.start - now).num_minutes();
    if !(-5..=15).contains(&diff_mins) {
        return None;
    }
    let short = truncate_summary(&next.summary, 14);
    if diff_mins <= 0 {
        Some(format!("Now · {short}"))
    } else {
        Some(format!("{short} · {diff_mins}m"))
    }
}

fn truncate_summary(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        text.to_string()
    } else {
        let head: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{head}…")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ics_vevents_and_skips_all_day() {
        let sample = "\
BEGIN:VCALENDAR
BEGIN:VEVENT
SUMMARY:All Day Holiday
DTSTART;VALUE=DATE:20261205
END:VEVENT
BEGIN:VEVENT
SUMMARY:Design\\, Sync
DTSTART:20261205T143000
DTEND:20261205T150000
END:VEVENT
END:VCALENDAR
";
        let parsed = parse_ics(sample);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].summary, "Design, Sync");
        assert_eq!(parsed[0].start.format("%H:%M").to_string(), "14:30");
    }

    #[test]
    fn formats_imminent_pill_label_within_fifteen_minutes() {
        let now = Local
            .from_local_datetime(
                &NaiveDateTime::parse_from_str("20261205T141800", "%Y%m%dT%H%M%S").unwrap(),
            )
            .single()
            .unwrap();
        let soon = CalendarEvent {
            summary: "Standup".to_string(),
            start: now + chrono::Duration::minutes(12),
            end: None,
        };
        let far = CalendarEvent {
            summary: "Dinner".to_string(),
            start: now + chrono::Duration::minutes(45),
            end: None,
        };
        assert_eq!(
            imminent_pill_label(std::slice::from_ref(&far), now),
            None
        );
        assert_eq!(
            imminent_pill_label(&[far, soon], now),
            Some("Standup · 12m".to_string())
        );
    }
}
