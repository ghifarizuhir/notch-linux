use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use async_channel::{Receiver, Sender};
use dbus::blocking::Connection as DbusConnection;
use x11rb::connection::Connection;
use x11rb::protocol::xkb::{
    self, ConnectionExt as _, EventType as XkbEventType, MapPart, SelectEventsAux,
    SelectEventsAuxStateNotify, StatePart,
};
use x11rb::protocol::xproto::ModMask;
use x11rb::protocol::Event;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioSink {
    pub name: String,
    pub description: String,
    pub is_default: bool,
}

pub fn current_volume_and_mute() -> Option<(u8, bool)> {
    query_wpctl("@DEFAULT_AUDIO_SINK@")
}

pub fn set_volume_percent(percent: u8) {
    let pct = percent.min(100);
    let _ = Command::new("wpctl")
        .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{pct}%")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

pub fn toggle_sink_mute() {
    let _ = Command::new("wpctl")
        .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

pub fn set_default_sink(name: &str) {
    let _ = Command::new("pactl")
        .args(["set-default-sink", name])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

pub fn list_audio_sinks() -> Vec<AudioSink> {
    let default_sink = Command::new("pactl")
        .env("LC_ALL", "C")
        .args(["get-default-sink"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default();

    let Ok(out) = Command::new("pactl")
        .env("LC_ALL", "C")
        .args(["list", "sinks"])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    parse_pactl_sinks(&String::from_utf8_lossy(&out.stdout), &default_sink)
}

pub fn parse_pactl_sinks(list_out: &str, default_sink: &str) -> Vec<AudioSink> {
    let mut sinks = Vec::new();
    let mut cur_name: Option<String> = None;
    let mut cur_desc: Option<String> = None;

    let flush = |sinks: &mut Vec<AudioSink>, name: &mut Option<String>, desc: &mut Option<String>| {
        if let Some(n) = name.take() {
            let d = desc
                .take()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| n.clone());
            let is_default = !default_sink.is_empty() && n == default_sink;
            sinks.push(AudioSink {
                name: n,
                description: d,
                is_default,
            });
        } else {
            *desc = None;
        }
    };

    for raw in list_out.lines() {
        let line = raw.trim();
        if line.starts_with("Sink #") {
            flush(&mut sinks, &mut cur_name, &mut cur_desc);
        } else if let Some(val) = line.strip_prefix("Name:") {
            cur_name = Some(val.trim().to_string());
        } else if let Some(val) = line.strip_prefix("Description:") {
            cur_desc = Some(val.trim().to_string());
        }
    }
    flush(&mut sinks, &mut cur_name, &mut cur_desc);
    sinks
}

pub fn current_brightness_percent() -> Option<u8> {
    let dir = find_backlight_dir()?;
    let max_val = read_sysfs_u64(&dir.join("max_brightness")).filter(|&v| v > 0)?;
    let cur_val = read_sysfs_u64(&dir.join("brightness"))?;
    Some(calc_percent(cur_val, max_val))
}

pub fn set_brightness_percent(percent: u8) {
    let pct = percent.clamp(5, 100);
    if Command::new("brightnessctl")
        .args(["set", &format!("{pct}%")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
    {
        return;
    }
    if let Some(dir) = find_backlight_dir() {
        if let Some(max_val) = read_sysfs_u64(&dir.join("max_brightness")).filter(|&v| v > 0) {
            let target = ((max_val as f64) * (pct as f64) / 100.0).round() as u64;
            let _ = fs::write(dir.join("brightness"), target.to_string());
        }
    }
}

#[derive(Default)]
pub struct CaffeineInhibitor {
    cookie: Option<u32>,
}

impl CaffeineInhibitor {
    pub fn is_active(&self) -> bool {
        self.cookie.is_some()
    }

    pub fn toggle(&mut self) -> bool {
        if let Some(cookie) = self.cookie.take() {
            if cookie != 0 {
                if let Ok(conn) = DbusConnection::new_session() {
                    let proxy = conn.with_proxy(
                        "org.freedesktop.ScreenSaver",
                        "/org/freedesktop/ScreenSaver",
                        Duration::from_millis(400),
                    );
                    let _: Result<(), _> = proxy.method_call(
                        "org.freedesktop.ScreenSaver",
                        "UnInhibit",
                        (cookie,),
                    );
                }
            }
            return false;
        }

        let cookie = (|| -> Option<u32> {
            let conn = DbusConnection::new_session().ok()?;
            let proxy = conn.with_proxy(
                "org.freedesktop.ScreenSaver",
                "/org/freedesktop/ScreenSaver",
                Duration::from_millis(400),
            );
            let (cookie,): (u32,) = proxy
                .method_call(
                    "org.freedesktop.ScreenSaver",
                    "Inhibit",
                    ("Notch", "Caffeine Keep-Awake"),
                )
                .ok()?;
            Some(cookie)
        })()
        .unwrap_or(0);
        self.cookie = Some(cookie);
        true
    }
}

impl Drop for CaffeineInhibitor {
    fn drop(&mut self) {
        if let Some(cookie) = self.cookie.take() {
            if cookie != 0 {
                if let Ok(conn) = DbusConnection::new_session() {
                    let proxy = conn.with_proxy(
                        "org.freedesktop.ScreenSaver",
                        "/org/freedesktop/ScreenSaver",
                        Duration::from_millis(300),
                    );
                    let _: Result<(), _> = proxy.method_call(
                        "org.freedesktop.ScreenSaver",
                        "UnInhibit",
                        (cookie,),
                    );
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudEvent {
    Volume { percent: u8, muted: bool },
    Brightness { percent: u8 },
    CapsLock { active: bool },
    MicMute { muted: bool },
}

pub fn spawn_hud_watchers() -> Receiver<HudEvent> {
    let (tx, rx) = async_channel::unbounded();

    let audio_tx = tx.clone();
    std::thread::spawn(move || watch_audio(audio_tx));

    let bright_tx = tx.clone();
    std::thread::spawn(move || watch_brightness(bright_tx));

    std::thread::spawn(move || watch_capslock(tx));

    rx
}

/// Returns `(check_sink, check_source)` for a `pactl subscribe` line.
fn classify_pactl_event(line: &str) -> (bool, bool) {
    let on_server = line.contains("on server");
    let on_sink = on_server || (line.contains("on sink") && !line.contains("on sink-input"));
    let on_source = on_server || (line.contains("on source") && !line.contains("on source-output"));
    (on_sink, on_source)
}

fn watch_audio(tx: Sender<HudEvent>) {
    let mut last_sink = query_wpctl("@DEFAULT_AUDIO_SINK@");
    let mut last_mic_muted = query_wpctl("@DEFAULT_AUDIO_SOURCE@").map(|(_, muted)| muted);
    let mut backoff_secs = 1_u64;

    loop {
        if tx.is_closed() {
            return;
        }
        let Ok(mut child) = Command::new("pactl")
            .env("LC_ALL", "C")
            .args(["subscribe"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            std::thread::sleep(Duration::from_secs(backoff_secs));
            backoff_secs = (backoff_secs * 2).min(5);
            continue;
        };

        if let Some(stdout) = child.stdout.take() {
            backoff_secs = 1;
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                let (check_sink, check_source) = classify_pactl_event(&line);
                if !check_sink && !check_source {
                    continue;
                }
                if check_sink {
                    if let Some((percent, muted)) = query_wpctl("@DEFAULT_AUDIO_SINK@") {
                        if last_sink != Some((percent, muted)) {
                            last_sink = Some((percent, muted));
                            if tx.send_blocking(HudEvent::Volume { percent, muted }).is_err() {
                                let _ = child.kill();
                                let _ = child.wait();
                                return;
                            }
                        }
                    }
                }
                if check_source {
                    if let Some((_, muted)) = query_wpctl("@DEFAULT_AUDIO_SOURCE@") {
                        if last_mic_muted != Some(muted) {
                            last_mic_muted = Some(muted);
                            if tx.send_blocking(HudEvent::MicMute { muted }).is_err() {
                                let _ = child.kill();
                                let _ = child.wait();
                                return;
                            }
                        }
                    }
                }
            }
        }
        let _ = child.wait();
        if tx.is_closed() {
            return;
        }
        std::thread::sleep(Duration::from_secs(backoff_secs));
        backoff_secs = (backoff_secs * 2).min(5);
    }
}

fn query_wpctl(target: &str) -> Option<(u8, bool)> {
    let out = Command::new("wpctl")
        .env("LC_ALL", "C")
        .args(["get-volume", target])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_wpctl_volume(&text)
}

pub fn parse_wpctl_volume(output: &str) -> Option<(u8, bool)> {
    // Example: "Volume: 0.65" or "Volume: 0.65 [MUTED]"
    let muted = output.contains("[MUTED]");
    let num_str = output
        .split_whitespace()
        .find(|tok| tok.chars().all(|c| c.is_ascii_digit() || c == '.') && tok.contains('.'))?;
    let val: f64 = num_str.parse().ok()?;
    let percent = (val * 100.0).round().clamp(0.0, 150.0) as u8;
    Some((percent, muted))
}

fn emit_brightness_if_changed(
    cur_path: &Path,
    max_val: u64,
    last_percent: &mut Option<u8>,
    tx: &Sender<HudEvent>,
) -> bool {
    if let Some(cur) = read_sysfs_u64(cur_path) {
        let pct = calc_percent(cur, max_val);
        if *last_percent != Some(pct) {
            *last_percent = Some(pct);
            return tx.send_blocking(HudEvent::Brightness { percent: pct }).is_ok();
        }
    }
    !tx.is_closed()
}

fn watch_brightness(tx: Sender<HudEvent>) {
    let Some(backlight_dir) = find_backlight_dir() else {
        return;
    };
    let max_path = backlight_dir.join("max_brightness");
    let cur_path = backlight_dir.join("brightness");

    let Some(max_val) = read_sysfs_u64(&max_path).filter(|&v| v > 0) else {
        return;
    };
    let mut last_percent = read_sysfs_u64(&cur_path).map(|v| calc_percent(v, max_val));

    // Prefer kernel uevents via `udevadm monitor` (0% idle CPU vs periodic sysfs polling).
    if let Ok(mut child) = Command::new("udevadm")
        .env("LC_ALL", "C")
        .args(["monitor", "--udev", "--subsystem-match=backlight"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if !line.contains("backlight") {
                    continue;
                }
                if !emit_brightness_if_changed(&cur_path, max_val, &mut last_percent, &tx) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return;
                }
            }
        }
        let _ = child.wait();
        if tx.is_closed() {
            return;
        }
    }

    // Fallback when `udevadm` is unavailable.
    while !tx.is_closed() {
        std::thread::sleep(Duration::from_millis(350));
        if !emit_brightness_if_changed(&cur_path, max_val, &mut last_percent, &tx) {
            break;
        }
    }
}

fn backlight_priority(name: &str) -> u8 {
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("intel_backlight") || lower.starts_with("amdgpu_bl") {
        3
    } else if lower.contains("nvidia") || lower.contains("apple") {
        2
    } else if !lower.starts_with("acpi_video") {
        1
    } else {
        0
    }
}

pub fn select_backlight_dir(candidates: &[(PathBuf, u64)]) -> Option<PathBuf> {
    candidates
        .iter()
        .filter(|(_, max)| *max > 0)
        .max_by_key(|(path, max)| {
            let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
            (backlight_priority(name), *max)
        })
        .map(|(path, _)| path.clone())
}

fn find_backlight_dir() -> Option<PathBuf> {
    let entries = fs::read_dir(Path::new("/sys/class/backlight")).ok()?;
    let candidates: Vec<(PathBuf, u64)> = entries
        .flatten()
        .filter_map(|entry| {
            let p = entry.path();
            if p.join("brightness").exists() {
                let max = read_sysfs_u64(&p.join("max_brightness")).unwrap_or(0);
                Some((p, max))
            } else {
                None
            }
        })
        .collect();
    select_backlight_dir(&candidates)
}

fn read_sysfs_u64(path: &Path) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

pub fn calc_percent(cur: u64, max: u64) -> u8 {
    if max == 0 {
        return 0;
    }
    ((cur as f64 / max as f64) * 100.0).round().clamp(0.0, 100.0) as u8
}

pub fn capslock_active_from_mods(locked_mods: ModMask) -> bool {
    locked_mods.contains(ModMask::LOCK)
}

fn watch_capslock(tx: Sender<HudEvent>) {
    let Ok((conn, _)) = x11rb::connect(None) else {
        return;
    };
    let Ok(ext_cookie) = conn.xkb_use_extension(1, 0) else {
        return;
    };
    let Ok(ext) = ext_cookie.reply() else {
        return;
    };
    if !ext.supported {
        return;
    }

    let core_kbd: xkb::DeviceSpec = xkb::ID::USE_CORE_KBD.into();
    let Ok(state_cookie) = conn.xkb_get_state(core_kbd) else {
        return;
    };
    let Ok(state) = state_cookie.reply() else {
        return;
    };
    let mut last_active = capslock_active_from_mods(state.locked_mods);

    let details = SelectEventsAux::new().state_notify(SelectEventsAuxStateNotify {
        affect_state: StatePart::MODIFIER_LOCK,
        state_details: StatePart::MODIFIER_LOCK,
    });
    if conn
        .xkb_select_events(
            core_kbd,
            XkbEventType::from(0u16),
            XkbEventType::from(0u16),
            MapPart::from(0u16),
            MapPart::from(0u16),
            &details,
        )
        .is_err()
    {
        return;
    }
    let _ = conn.flush();

    while let Ok(event) = conn.wait_for_event() {
        if let Event::XkbStateNotify(ev) = event {
            let active = capslock_active_from_mods(ev.locked_mods);
            if active != last_active {
                last_active = active;
                if tx.send_blocking(HudEvent::CapsLock { active }).is_err() {
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wpctl_volume_and_mute() {
        assert_eq!(parse_wpctl_volume("Volume: 0.65\n"), Some((65, false)));
        assert_eq!(
            parse_wpctl_volume("Volume: 0.00 [MUTED]\n"),
            Some((0, true))
        );
        assert_eq!(
            parse_wpctl_volume("Volume: 1.00 [MUTED]"),
            Some((100, true))
        );
        assert_eq!(parse_wpctl_volume("invalid"), None);
    }

    #[test]
    fn calculates_brightness_percent() {
        assert_eq!(calc_percent(0, 1000), 0);
        assert_eq!(calc_percent(500, 1000), 50);
        assert_eq!(calc_percent(1200, 1000), 100);
        assert_eq!(calc_percent(10, 0), 0);
    }

    #[test]
    fn detects_capslock_from_locked_mods() {
        assert!(!capslock_active_from_mods(ModMask::from(0u16)));
        assert!(!capslock_active_from_mods(ModMask::SHIFT | ModMask::M4));
        assert!(capslock_active_from_mods(ModMask::LOCK));
        assert!(capslock_active_from_mods(ModMask::LOCK | ModMask::M2));
    }

    #[test]
    fn prefers_native_gpu_backlight_over_acpi_generic() {
        let candidates = vec![
            (PathBuf::from("/sys/class/backlight/acpi_video0"), 100),
            (PathBuf::from("/sys/class/backlight/amdgpu_bl1"), 255),
        ];
        assert_eq!(
            select_backlight_dir(&candidates),
            Some(PathBuf::from("/sys/class/backlight/amdgpu_bl1"))
        );

        let zero_only = vec![(PathBuf::from("/sys/class/backlight/acpi_video0"), 0)];
        assert_eq!(select_backlight_dir(&zero_only), None);
    }

    #[test]
    fn classifies_pactl_sink_source_and_server_events() {
        assert_eq!(classify_pactl_event("Event 'change' on sink #42"), (true, false));
        assert_eq!(classify_pactl_event("Event 'change' on source #43"), (false, true));
        assert_eq!(classify_pactl_event("Event 'change' on server #0"), (true, true));
        assert_eq!(
            classify_pactl_event("Event 'new' on sink-input #91"),
            (false, false)
        );
        assert_eq!(
            classify_pactl_event("Event 'change' on source-output #92"),
            (false, false)
        );
    }

    #[test]
    fn parses_pactl_sinks_and_marks_default() {
        let sample = "\
Sink #42
\tState: RUNNING
\tName: bluez_output.AA_BB.a2dp-sink
\tDescription: Sony WH-1000XM5
Sink #43
\tState: SUSPENDED
\tName: alsa_output.pci-0000_00_1f.3.analog-stereo
\tDescription: Built-in Audio Analog Stereo
";
        let sinks = parse_pactl_sinks(sample, "bluez_output.AA_BB.a2dp-sink");
        assert_eq!(sinks.len(), 2);
        assert_eq!(sinks[0].description, "Sony WH-1000XM5");
        assert!(sinks[0].is_default);
        assert_eq!(sinks[1].description, "Built-in Audio Analog Stereo");
        assert!(!sinks[1].is_default);
    }
}
