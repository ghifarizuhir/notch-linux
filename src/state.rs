use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::clipboard::MAX_PINNED_ITEMS;
use crate::timer::{clamp_timer_minutes, DEFAULT_BREAK_MINUTES, DEFAULT_FOCUS_MINUTES};

const STATE_HEADER: &str = "# notch-state-v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedState {
    pub auto_transition: bool,
    pub focus_minutes: u64,
    pub break_minutes: u64,
    pub hover_expand: bool,
    pub mirror_tray: bool,
    pub monitor: Option<String>,
    pub pinned_clips: Vec<String>,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            auto_transition: false,
            focus_minutes: DEFAULT_FOCUS_MINUTES,
            break_minutes: DEFAULT_BREAK_MINUTES,
            hover_expand: true,
            mirror_tray: true,
            monitor: None,
            pinned_clips: Vec::new(),
        }
    }
}

pub fn autostart_desktop_path() -> Option<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("autostart").join("notch.desktop"))
}

pub fn desktop_entry_contents(exec_path: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Notch\n\
         Comment=Minimalist ambient notch micro-utility for Linux X11\n\
         Exec={exec_path}\n\
         Terminal=false\n\
         Categories=Utility;\n\
         X-GNOME-Autostart-enabled=true\n"
    )
}

pub fn is_autostart_enabled() -> bool {
    autostart_desktop_path().is_some_and(|p| p.is_file())
}

pub fn toggle_autostart() -> bool {
    let Some(path) = autostart_desktop_path() else {
        return false;
    };
    if path.is_file() {
        let _ = fs::remove_file(&path);
        return false;
    }
    let exec = env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "notch".to_string());
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(&path, desktop_entry_contents(&exec)).is_ok()
}

impl PersistedState {
    pub fn load() -> Self {
        let Some(path) = default_state_path() else {
            return Self::default();
        };
        load_from_path(&path)
    }

    pub fn save(&self) {
        let Some(path) = default_state_path() else {
            return;
        };
        let _ = save_to_path(&path, self);
    }
}

pub fn default_state_path() -> Option<PathBuf> {
    if let Some(xdg) = env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(xdg).join("notch").join("state.conf"));
    }
    let home = env::var_os("HOME").filter(|v| !v.is_empty())?;
    Some(PathBuf::from(home).join(".config").join("notch").join("state.conf"))
}

pub fn load_from_path(path: &Path) -> PersistedState {
    match fs::read_to_string(path) {
        Ok(contents) => decode_state(&contents),
        Err(_) => PersistedState::default(),
    }
}

pub fn save_to_path(path: &Path, state: &PersistedState) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp_path = path.with_extension("conf.tmp");
    fs::write(&tmp_path, encode_state(state))?;
    fs::rename(&tmp_path, path)?;
    Ok(())
}

pub fn encode_state(state: &PersistedState) -> String {
    let mut out = String::new();
    out.push_str(STATE_HEADER);
    out.push('\n');
    out.push_str(&format!("auto_transition={}\n", state.auto_transition));
    out.push_str(&format!(
        "focus_minutes={}\n",
        clamp_timer_minutes(state.focus_minutes)
    ));
    out.push_str(&format!(
        "break_minutes={}\n",
        clamp_timer_minutes(state.break_minutes)
    ));
    out.push_str(&format!("hover_expand={}\n", state.hover_expand));
    out.push_str(&format!("mirror_tray={}\n", state.mirror_tray));
    if let Some(ref mon) = state.monitor {
        let trimmed = mon.trim();
        if !trimmed.is_empty() {
            out.push_str("monitor=");
            out.push_str(&escape_field(trimmed));
            out.push('\n');
        }
    }
    for item in state
        .pinned_clips
        .iter()
        .filter(|s| crate::clipboard::is_valid_clip_text(s))
        .take(MAX_PINNED_ITEMS)
    {
        out.push_str("pinned=");
        out.push_str(&escape_field(item));
        out.push('\n');
    }
    out
}

pub fn decode_state(raw: &str) -> PersistedState {
    let mut state = PersistedState::default();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        match key {
            "auto_transition" => {
                if let Ok(b) = val.parse::<bool>() {
                    state.auto_transition = b;
                }
            }
            "focus_minutes" => {
                if let Ok(mins) = val.trim().parse::<u64>() {
                    state.focus_minutes = clamp_timer_minutes(mins);
                }
            }
            "break_minutes" => {
                if let Ok(mins) = val.trim().parse::<u64>() {
                    state.break_minutes = clamp_timer_minutes(mins);
                }
            }
            "hover_expand" => {
                if let Ok(b) = val.parse::<bool>() {
                    state.hover_expand = b;
                }
            }
            "mirror_tray" => {
                if let Ok(b) = val.parse::<bool>() {
                    state.mirror_tray = b;
                }
            }
            "monitor" => {
                let decoded = unescape_field(val);
                let trimmed = decoded.trim();
                if !trimmed.is_empty() {
                    state.monitor = Some(trimmed.to_string());
                }
            }
            "pinned" => {
                if state.pinned_clips.len() >= MAX_PINNED_ITEMS {
                    continue;
                }
                let decoded = unescape_field(val);
                if crate::clipboard::is_valid_clip_text(&decoded)
                    && !state.pinned_clips.contains(&decoded)
                {
                    state.pinned_clips.push(decoded);
                }
            }
            _ => {}
        }
    }
    state
}

fn escape_field(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_field(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn round_trips_multiline_pinned_clips_and_flags() {
        let state = PersistedState {
            auto_transition: true,
            focus_minutes: 50,
            break_minutes: 10,
            hover_expand: false,
            mirror_tray: true,
            monitor: Some("HDMI-1".into()),
            pinned_clips: vec![
                "cargo test && cargo build".into(),
                "line1\n\tline2\\path\r\nend".into(),
            ],
        };
        let encoded = encode_state(&state);
        assert!(encoded.contains("focus_minutes=50\n"));
        assert!(encoded.contains("break_minutes=10\n"));
        assert_eq!(decode_state(&encoded), state);
    }

    #[test]
    fn decode_caps_pinned_items_and_ignores_invalid_lines() {
        let raw = "\
# comment
unknown=123
auto_transition=true
focus_minutes=not_a_number
break_minutes=-5
hover_expand=not_bool
pinned=   
pinned=one
pinned=one
pinned=two
pinned=three
pinned=four
pinned=five
pinned=six
";
        let decoded = decode_state(raw);
        assert!(decoded.auto_transition);
        assert_eq!(decoded.focus_minutes, DEFAULT_FOCUS_MINUTES);
        assert_eq!(decoded.break_minutes, DEFAULT_BREAK_MINUTES);
        assert!(decoded.hover_expand);
        assert_eq!(
            decoded.pinned_clips,
            vec!["one", "two", "three", "four", "five"]
        );
    }

    #[test]
    fn mirror_tray_defaults_on_and_round_trips() {
        let state = PersistedState::default();
        assert!(state.mirror_tray);
        let encoded = encode_state(&state);
        assert!(encoded.contains("mirror_tray=true"));
        assert!(decode_state(&encoded).mirror_tray);
        assert!(!decode_state("mirror_tray=false\n").mirror_tray);
    }

    #[test]
    fn decode_clamps_focus_and_break_minutes_to_valid_range() {
        let low = decode_state("focus_minutes=0\nbreak_minutes=0\n");
        assert_eq!(low.focus_minutes, 1);
        assert_eq!(low.break_minutes, 1);

        let high = decode_state("focus_minutes=999\nbreak_minutes=181\n");
        assert_eq!(high.focus_minutes, 180);
        assert_eq!(high.break_minutes, 180);

        let empty = decode_state("focus_minutes=\nbreak_minutes=abc\n");
        assert_eq!(empty.focus_minutes, 25);
        assert_eq!(empty.break_minutes, 5);
    }

    #[test]
    fn save_and_load_from_temp_file_round_trips() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("notch-state-test-{nanos}"));
        let path = dir.join("state.conf");
        let state = PersistedState {
            auto_transition: true,
            focus_minutes: 45,
            break_minutes: 15,
            hover_expand: false,
            mirror_tray: true,
            monitor: None,
            pinned_clips: vec!["ssh user@host".into()],
        };
        save_to_path(&path, &state).expect("save");
        assert_eq!(load_from_path(&path), state);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn desktop_entry_contains_exec_and_autostart_fields() {
        let entry = desktop_entry_contents("/usr/local/bin/notch");
        assert!(entry.contains("Exec=/usr/local/bin/notch"));
        assert!(entry.contains("X-GNOME-Autostart-enabled=true"));
    }

    #[test]
    fn encode_and_decode_drop_oversized_pinned_clips() {
        let huge = "a".repeat(crate::clipboard::MAX_CLIPBOARD_ITEM_BYTES + 1);
        let state = PersistedState {
            pinned_clips: vec![huge.clone(), "safe".into()],
            ..PersistedState::default()
        };
        let encoded = encode_state(&state);
        assert!(!encoded.contains(&huge));
        assert_eq!(decode_state(&encoded).pinned_clips, vec!["safe".to_string()]);

        let raw = format!("pinned={huge}\npinned=kept\n");
        assert_eq!(decode_state(&raw).pinned_clips, vec!["kept".to_string()]);
    }
}
