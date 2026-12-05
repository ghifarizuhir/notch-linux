use std::collections::{HashSet, VecDeque};
use std::process::Command;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_channel::Receiver;
use dbus::arg::RefArg;
use dbus::blocking::Connection;

use crate::perf;

#[derive(Debug, Clone)]
pub struct MediaInfo {
    pub bus_name: String,
    pub player_name: String,
    pub player_count: usize,
    pub title: String,
    pub artist: String,
    pub is_playing: bool,
    pub can_go_previous: bool,
    pub can_go_next: bool,
    pub art_url: Option<String>,
    pub art_bytes: Option<Arc<Vec<u8>>>,
    pub track_id: Option<String>,
    pub length_us: Option<i64>,
    pub position_us: Option<i64>,
}

impl PartialEq for MediaInfo {
    fn eq(&self, other: &Self) -> bool {
        self.bus_name == other.bus_name
            && self.player_name == other.player_name
            && self.player_count == other.player_count
            && self.title == other.title
            && self.artist == other.artist
            && self.is_playing == other.is_playing
            && self.can_go_previous == other.can_go_previous
            && self.can_go_next == other.can_go_next
            && self.art_url == other.art_url
            && self.art_bytes.as_ref().map(Arc::as_ptr)
                == other.art_bytes.as_ref().map(Arc::as_ptr)
            && self.track_id == other.track_id
            && self.length_us == other.length_us
            && self.position_us == other.position_us
    }
}

impl Eq for MediaInfo {}

#[derive(Debug, Clone)]
pub enum MediaCommand {
    Previous(String),
    PlayPause(String),
    Next(String),
    SeekTo {
        bus_name: String,
        track_id: Option<String>,
        target_us: i64,
        current_us: Option<i64>,
    },
    CyclePlayer,
    RefreshArt,
}

#[derive(Debug, Clone)]
pub struct MediaRequest {
    pub command: MediaCommand,
    pub queued_at: Option<Instant>,
}

impl MediaRequest {
    pub fn new(command: MediaCommand) -> Self {
        Self {
            command,
            queued_at: perf::now(),
        }
    }
}

const ART_CACHE_CAP: usize = 8;

pub fn spawn_media_worker() -> (Sender<MediaRequest>, Receiver<Option<MediaInfo>>) {
    let (cmd_tx, cmd_rx) = mpsc::channel::<MediaRequest>();
    let (state_tx, state_rx) = async_channel::unbounded::<Option<MediaInfo>>();

    // Dedicated background thread for remote HTTP/HTTPS artwork downloads so `media_worker`
    // never blocks command dispatch on `curl`.
    let (art_req_tx, art_req_rx) = mpsc::channel::<String>();
    let (art_res_tx, art_res_rx) = mpsc::channel::<(String, Option<Arc<Vec<u8>>>)>();
    let wake_cmd_tx = cmd_tx.clone();
    std::thread::spawn(move || {
        while let Ok(url) = art_req_rx.recv() {
            let bytes = fetch_remote_art_bytes(&url).map(Arc::new);
            let _ = art_res_tx.send((url, bytes));
            let _ = wake_cmd_tx.send(MediaRequest {
                command: MediaCommand::RefreshArt,
                queued_at: None,
            });
        }
    });

    std::thread::spawn(move || {
        let mut last_sent: Option<Option<MediaInfo>> = None;
        let mut art_cache: VecDeque<(String, Option<Arc<Vec<u8>>>)> =
            VecDeque::with_capacity(ART_CACHE_CAP);
        let mut pending_art_urls: HashSet<String> = HashSet::new();
        let mut preferred_bus: Option<String> = None;
        let mut conn = Connection::new_session().ok();
        // After a user command, re-poll quickly so the UI reflects Play/Pause/Track changes
        // cleanly using interruptible `recv_timeout` (no `thread::sleep()`).
        let mut quick_poll_stage: u8 = 0;

        enum CmdOutcome {
            None,
            Control,
            Cycle,
        }

        let execute_request = |conn: &Option<Connection>, req: MediaRequest| -> CmdOutcome {
            let queue_wait_ms = req.queued_at.map(|t| perf::ms(t.elapsed()));
            let dbus_start = perf::now();
            let label = match &req.command {
                MediaCommand::Previous(_) => "Previous",
                MediaCommand::PlayPause(_) => "PlayPause",
                MediaCommand::Next(_) => "Next",
                MediaCommand::SeekTo { .. } => "SeekTo",
                MediaCommand::CyclePlayer => "CyclePlayer",
                MediaCommand::RefreshArt => return CmdOutcome::None,
            };
            let outcome = match req.command {
                MediaCommand::CyclePlayer => CmdOutcome::Cycle,
                MediaCommand::RefreshArt => CmdOutcome::None,
                cmd => {
                    if let Some(ref c) = conn {
                        match cmd {
                            MediaCommand::Previous(bus) => {
                                send_player_method(c, &bus, "Previous")
                            }
                            MediaCommand::PlayPause(bus) => {
                                send_player_method(c, &bus, "PlayPause")
                            }
                            MediaCommand::Next(bus) => send_player_method(c, &bus, "Next"),
                            MediaCommand::SeekTo {
                                bus_name,
                                track_id,
                                target_us,
                                current_us,
                            } => {
                                send_seek(c, &bus_name, track_id.as_deref(), target_us, current_us)
                            }
                            MediaCommand::CyclePlayer | MediaCommand::RefreshArt => {}
                        }
                    }
                    CmdOutcome::Control
                }
            };
            if let (Some(wait), Some(t0)) = (queue_wait_ms, dbus_start) {
                perf::log(&format!(
                    "media_cmd {label}: queue_wait={wait:.2}ms, dbus_call={:.2}ms",
                    perf::ms(t0.elapsed())
                ));
            }
            outcome
        };

        let mut pending_cycle = false;
        let mut post_cmd_settle = false;
        loop {
            if conn.is_none() {
                conn = Connection::new_session().ok();
            }

            // Drain completed remote artwork downloads without blocking
            while let Ok((url, bytes)) = art_res_rx.try_recv() {
                pending_art_urls.remove(&url);
                insert_art_cache(&mut art_cache, url, bytes);
            }

            // Interruptible 35ms settle window after control commands before polling D-Bus
            if post_cmd_settle {
                post_cmd_settle = false;
                match cmd_rx.recv_timeout(Duration::from_millis(35)) {
                    Ok(req) => {
                        match execute_request(&conn, req) {
                            CmdOutcome::Cycle => pending_cycle = true,
                            CmdOutcome::Control => {
                                quick_poll_stage = 2;
                                post_cmd_settle = true;
                                continue;
                            }
                            CmdOutcome::None => {}
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }

            while let Ok(req) = cmd_rx.try_recv() {
                match execute_request(&conn, req) {
                    CmdOutcome::Cycle => pending_cycle = true,
                    CmdOutcome::Control => {
                        quick_poll_stage = 2;
                        post_cmd_settle = true;
                    }
                    CmdOutcome::None => {}
                }
            }
            if post_cmd_settle {
                continue;
            }

            let players = conn.as_ref().map(poll_all_media).unwrap_or_default();
            let cycle_now = std::mem::take(&mut pending_cycle);
            let mut current = select_active_media(players, &mut preferred_bus, cycle_now);
            if let Some(ref mut info) = current {
                if let Some(ref url) = info.art_url {
                    if let Some(cached) = lookup_art_cache(&art_cache, url) {
                        info.art_bytes = cached;
                    } else if let Some(path) = url.strip_prefix("file://") {
                        let local = load_local_art_bytes(path).map(Arc::new);
                        insert_art_cache(&mut art_cache, url.clone(), local.clone());
                        info.art_bytes = local;
                    } else if (url.starts_with("https://") || url.starts_with("http://"))
                        && pending_art_urls.insert(url.clone())
                    {
                        let _ = art_req_tx.send(url.clone());
                    }
                }
            }

            let state_changed = last_sent.as_ref() != Some(&current);
            if state_changed {
                last_sent = Some(current.clone());
                if state_tx.send_blocking(current).is_err() {
                    break;
                }
                if quick_poll_stage > 0 {
                    quick_poll_stage = 0;
                }
            }

            let wait = match quick_poll_stage {
                2 => {
                    quick_poll_stage = 1;
                    Duration::from_millis(100)
                }
                1 => {
                    quick_poll_stage = 0;
                    Duration::from_millis(200)
                }
                _ => Duration::from_millis(800),
            };

            match cmd_rx.recv_timeout(wait) {
                Ok(req) => {
                    if conn.is_none() {
                        conn = Connection::new_session().ok();
                    }
                    match execute_request(&conn, req) {
                        CmdOutcome::Cycle => pending_cycle = true,
                        CmdOutcome::Control => {
                            quick_poll_stage = 2;
                            post_cmd_settle = true;
                        }
                        CmdOutcome::None => {}
                    }
                    while let Ok(more) = cmd_rx.try_recv() {
                        match execute_request(&conn, more) {
                            CmdOutcome::Cycle => pending_cycle = true,
                            CmdOutcome::Control => {
                                quick_poll_stage = 2;
                                post_cmd_settle = true;
                            }
                            CmdOutcome::None => {}
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    (cmd_tx, state_rx)
}

fn lookup_art_cache(
    cache: &VecDeque<(String, Option<Arc<Vec<u8>>>)>,
    url: &str,
) -> Option<Option<Arc<Vec<u8>>>> {
    cache.iter().find(|(u, _)| u == url).map(|(_, b)| b.clone())
}

fn insert_art_cache(
    cache: &mut VecDeque<(String, Option<Arc<Vec<u8>>>)>,
    url: String,
    bytes: Option<Arc<Vec<u8>>>,
) {
    if let Some(pos) = cache.iter().position(|(u, _)| u == &url) {
        cache.remove(pos);
    }
    if cache.len() >= ART_CACHE_CAP {
        cache.pop_front();
    }
    cache.push_back((url, bytes));
}

fn poll_all_media(conn: &Connection) -> Vec<MediaInfo> {
    let proxy = conn.with_proxy(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        Duration::from_millis(400),
    );
    let Ok((names,)) = proxy.method_call::<(Vec<String>,), _, _, _>(
        "org.freedesktop.DBus",
        "ListNames",
        (),
    ) else {
        return Vec::new();
    };

    let mut bus_names: Vec<String> = names
        .into_iter()
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
        .collect();
    bus_names.sort();

    bus_names
        .into_iter()
        .filter_map(|bus_name| query_player(conn, &bus_name))
        .collect()
}

pub fn select_active_media(
    mut players: Vec<MediaInfo>,
    preferred_bus: &mut Option<String>,
    cycle_next: bool,
) -> Option<MediaInfo> {
    let count = players.len();
    if count == 0 {
        *preferred_bus = None;
        return None;
    }

    let current_idx = preferred_bus
        .as_deref()
        .and_then(|pref| players.iter().position(|p| p.bus_name == pref));

    let chosen_idx = if cycle_next && count > 1 {
        let base_idx = current_idx
            .or_else(|| players.iter().position(|p| p.is_playing))
            .unwrap_or(0);
        let next_idx = (base_idx + 1) % count;
        *preferred_bus = Some(players[next_idx].bus_name.clone());
        next_idx
    } else if let Some(idx) = current_idx {
        idx
    } else {
        *preferred_bus = None;
        players.iter().position(|p| p.is_playing).unwrap_or(0)
    };

    let mut selected = players.swap_remove(chosen_idx);
    selected.player_count = count;
    Some(selected)
}

pub fn format_player_name(bus_name: &str, identity: Option<&str>) -> String {
    let raw_id = identity.unwrap_or("").trim();
    let lower_id = raw_id.to_ascii_lowercase();
    let suffix = bus_name
        .strip_prefix("org.mpris.MediaPlayer2.")
        .unwrap_or(bus_name);
    let base = suffix.split('.').next().unwrap_or(suffix);
    let lower_base = base.to_ascii_lowercase();

    for key in [&lower_base, &lower_id] {
        if key.contains("spotify") {
            return "Spotify".into();
        }
        if key.contains("firefox") {
            return "Firefox".into();
        }
        if key.contains("chrome") {
            return "Chrome".into();
        }
        if key.contains("chromium") {
            return "Chromium".into();
        }
        if key.contains("brave") {
            return "Brave".into();
        }
        if key.contains("vlc") {
            return "VLC".into();
        }
        if key.contains("mpv") {
            return "mpv".into();
        }
    }

    let candidate = if !raw_id.is_empty() && raw_id.chars().count() <= 12 {
        raw_id.to_string()
    } else {
        let mut chars = base.chars();
        match chars.next() {
            Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
            None => "Media".into(),
        }
    };

    let mut trimmed: String = candidate.chars().take(12).collect();
    if candidate.chars().count() > 12 {
        trimmed.pop();
        trimmed.push('…');
    }
    trimmed
}

fn query_player(conn: &Connection, bus_name: &str) -> Option<MediaInfo> {
    let proxy = conn.with_proxy(bus_name, "/org/mpris/MediaPlayer2", Duration::from_millis(400));

    let (status_var,): (dbus::arg::Variant<Box<dyn RefArg>>,) = proxy
        .method_call(
            "org.freedesktop.DBus.Properties",
            "Get",
            ("org.mpris.MediaPlayer2.Player", "PlaybackStatus"),
        )
        .ok()?;
    let status_str = status_var.0.as_str().unwrap_or("Stopped");
    if status_str == "Stopped" {
        return None;
    }

    let (meta_var,): (dbus::arg::Variant<Box<dyn RefArg>>,) = proxy
        .method_call(
            "org.freedesktop.DBus.Properties",
            "Get",
            ("org.mpris.MediaPlayer2.Player", "Metadata"),
        )
        .ok()?;

    let (title, artist, art_url, track_id, length_us) = parse_metadata(&meta_var.0);
    if title.is_empty() {
        return None;
    }

    let identity = proxy
        .method_call::<(dbus::arg::Variant<Box<dyn RefArg>>,), _, _, _>(
            "org.freedesktop.DBus.Properties",
            "Get",
            ("org.mpris.MediaPlayer2", "Identity"),
        )
        .ok()
        .and_then(|(v,)| v.0.as_str().map(str::to_string));

    let position_us = proxy
        .method_call::<(dbus::arg::Variant<Box<dyn RefArg>>,), _, _, _>(
            "org.freedesktop.DBus.Properties",
            "Get",
            ("org.mpris.MediaPlayer2.Player", "Position"),
        )
        .ok()
        .and_then(|(v,)| v.0.as_i64());

    let can_go_previous = get_player_bool(&proxy, "CanGoPrevious").unwrap_or(true);
    let can_go_next = get_player_bool(&proxy, "CanGoNext").unwrap_or(true);

    Some(MediaInfo {
        bus_name: bus_name.to_string(),
        player_name: format_player_name(bus_name, identity.as_deref()),
        player_count: 1,
        title,
        artist,
        is_playing: status_str == "Playing",
        can_go_previous,
        can_go_next,
        art_url,
        art_bytes: None,
        track_id,
        length_us,
        position_us,
    })
}

fn get_player_bool(proxy: &dbus::blocking::Proxy<'_, &Connection>, prop: &str) -> Option<bool> {
    let (v,): (dbus::arg::Variant<Box<dyn RefArg>>,) = proxy
        .method_call(
            "org.freedesktop.DBus.Properties",
            "Get",
            ("org.mpris.MediaPlayer2.Player", prop),
        )
        .ok()?;
    parse_bool_arg(&*v.0)
}

fn parse_bool_arg(arg: &dyn RefArg) -> Option<bool> {
    arg.as_u64()
        .map(|n| n != 0)
        .or_else(|| arg.as_i64().map(|n| n != 0))
}

fn parse_metadata(arg: &dyn RefArg) -> (String, String, Option<String>, Option<String>, Option<i64>) {
    let mut title = String::new();
    let mut artist = String::new();
    let mut art_url = None;
    let mut track_id = None;
    let mut length_us = None;

    if let Some(mut iter) = arg.as_iter() {
        while let (Some(k), Some(v)) = (iter.next(), iter.next()) {
            if let Some(key) = k.as_str() {
                assign_field(
                    key,
                    v,
                    &mut title,
                    &mut artist,
                    &mut art_url,
                    &mut track_id,
                    &mut length_us,
                );
            }
        }
    }

    (title, artist, art_url, track_id, length_us)
}

fn assign_field(
    key: &str,
    val: &dyn RefArg,
    title: &mut String,
    artist: &mut String,
    art_url: &mut Option<String>,
    track_id: &mut Option<String>,
    length_us: &mut Option<i64>,
) {
    match key {
        "xesam:title" => {
            if let Some(s) = val.as_str() {
                *title = s.to_string();
            }
        }
        "xesam:artist" => {
            if let Some(s) = val.as_str() {
                *artist = s.to_string();
            } else if let Some(iter) = val.as_iter() {
                let parts: Vec<String> = iter
                    .filter_map(|item| item.as_str().map(str::to_string))
                    .collect();
                if !parts.is_empty() {
                    *artist = parts.join(", ");
                }
            }
        }
        "mpris:artUrl" => {
            if let Some(s) = val.as_str() {
                if !s.is_empty() {
                    *art_url = Some(s.to_string());
                }
            }
        }
        "mpris:trackid" => {
            if let Some(s) = val.as_str() {
                if !s.is_empty() {
                    *track_id = Some(s.to_string());
                }
            }
        }
        "mpris:length" => {
            if let Some(len) = val.as_i64() {
                if len > 0 {
                    *length_us = Some(len);
                }
            } else if let Some(len) = val.as_u64() {
                if len > 0 {
                    *length_us = Some(len as i64);
                }
            }
        }
        _ => {}
    }
}

fn load_local_art_bytes(path: &str) -> Option<Vec<u8>> {
    let decoded = percent_decode(path);
    std::fs::read(decoded).ok()
}

fn fetch_remote_art_bytes(url: &str) -> Option<Vec<u8>> {
    let out = Command::new("curl")
        .args(["-fsSL", "--max-time", "4", url])
        .output()
        .ok()?;
    if out.status.success() && !out.stdout.is_empty() {
        return Some(out.stdout);
    }
    None
}

fn percent_decode(input: &str) -> String {
    let mut out = Vec::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(b) = u8::from_str_radix(hex, 16) {
                    out.push(b);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn send_player_method(conn: &Connection, bus_name: &str, method: &str) {
    let proxy = conn.with_proxy(bus_name, "/org/mpris/MediaPlayer2", Duration::from_millis(500));
    let _: Result<(), _> = proxy.method_call("org.mpris.MediaPlayer2.Player", method, ());
}

fn send_seek(
    conn: &Connection,
    bus_name: &str,
    track_id: Option<&str>,
    target_us: i64,
    current_us: Option<i64>,
) {
    let proxy = conn.with_proxy(bus_name, "/org/mpris/MediaPlayer2", Duration::from_millis(500));
    if let Some(tid) = track_id {
        if let Ok(path) = dbus::Path::new(tid) {
            if proxy
                .method_call::<(), _, _, _>(
                    "org.mpris.MediaPlayer2.Player",
                    "SetPosition",
                    (path, target_us),
                )
                .is_ok()
            {
                return;
            }
        }
    }
    if let Some(cur) = current_us {
        let delta = target_us - cur;
        let _: Result<(), _> = proxy.method_call("org.mpris.MediaPlayer2.Player", "Seek", (delta,));
    }
}

pub fn format_pill_track(info: &MediaInfo) -> String {
    let icon = if info.is_playing { "♪" } else { "⏸" };
    format!("{icon} {}", info.title)
}

pub fn format_duration_us(us: i64) -> String {
    let total_secs = (us.max(0) / 1_000_000) as u64;
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_info(bus: &str, name: &str, playing: bool) -> MediaInfo {
        MediaInfo {
            bus_name: bus.into(),
            player_name: name.into(),
            player_count: 1,
            title: "Midnight City".into(),
            artist: "M83".into(),
            is_playing: playing,
            can_go_previous: true,
            can_go_next: true,
            art_url: None,
            art_bytes: None,
            track_id: None,
            length_us: None,
            position_us: None,
        }
    }

    #[test]
    fn formats_pill_track_with_status_icon() {
        let playing = sample_info("org.mpris.MediaPlayer2.spotify", "Spotify", true);
        assert_eq!(format_pill_track(&playing), "♪ Midnight City");

        let paused = MediaInfo {
            is_playing: false,
            ..playing
        };
        assert_eq!(format_pill_track(&paused), "⏸ Midnight City");
    }

    #[test]
    fn formats_player_names_compactly() {
        assert_eq!(
            format_player_name("org.mpris.MediaPlayer2.spotify", Some("Spotify")),
            "Spotify"
        );
        assert_eq!(
            format_player_name(
                "org.mpris.MediaPlayer2.firefox.instance_1_99",
                Some("Mozilla Firefox")
            ),
            "Firefox"
        );
        assert_eq!(
            format_player_name("org.mpris.MediaPlayer2.vlc", None),
            "VLC"
        );
    }

    #[test]
    fn selects_and_cycles_active_media_players() {
        let mut pref = None;
        let list = || {
            vec![
                sample_info("org.mpris.MediaPlayer2.firefox.instance1", "Firefox", false),
                sample_info("org.mpris.MediaPlayer2.spotify", "Spotify", true),
            ]
        };

        // Default picks the playing player (Spotify) and reports player_count=2
        let first = select_active_media(list(), &mut pref, false).expect("active");
        assert_eq!(first.player_name, "Spotify");
        assert_eq!(first.player_count, 2);
        assert_eq!(pref, None);

        // Cycling locks onto next player (Firefox) even when paused
        let cycled = select_active_media(list(), &mut pref, true).expect("cycled");
        assert_eq!(cycled.player_name, "Firefox");
        assert_eq!(cycled.player_count, 2);
        assert_eq!(
            pref.as_deref(),
            Some("org.mpris.MediaPlayer2.firefox.instance1")
        );

        // Subsequent normal polls keep user-selected Firefox
        let kept = select_active_media(list(), &mut pref, false).expect("kept");
        assert_eq!(kept.player_name, "Firefox");

        // If preferred player closes, falls back automatically to remaining player
        let fallback = select_active_media(
            vec![sample_info("org.mpris.MediaPlayer2.spotify", "Spotify", true)],
            &mut pref,
            false,
        )
        .expect("fallback");
        assert_eq!(fallback.player_name, "Spotify");
        assert_eq!(fallback.player_count, 1);
        assert_eq!(pref, None);
    }

    #[test]
    fn percent_decodes_file_urls() {
        assert_eq!(
            percent_decode("/tmp/My%20Song%231.jpg"),
            "/tmp/My Song#1.jpg"
        );
    }

    #[test]
    fn parses_mpris_boolean_variants() {
        assert_eq!(parse_bool_arg(&true), Some(true));
        assert_eq!(parse_bool_arg(&false), Some(false));
    }

    #[test]
    fn formats_microsecond_durations() {
        assert_eq!(format_duration_us(0), "00:00");
        assert_eq!(format_duration_us(125_000_000), "02:05");
        assert_eq!(format_duration_us(3_661_000_000), "1:01:01");
    }

    #[test]
    fn art_cache_evicts_lru_and_updates_partial_eq() {
        let mut cache = VecDeque::with_capacity(ART_CACHE_CAP);
        for i in 0..=ART_CACHE_CAP {
            insert_art_cache(&mut cache, format!("https://ex/{i}"), None);
        }
        assert_eq!(cache.len(), ART_CACHE_CAP);
        assert!(lookup_art_cache(&cache, "https://ex/0").is_none());
        assert!(lookup_art_cache(&cache, &format!("https://ex/{ART_CACHE_CAP}")).is_some());

        let mut a = sample_info("org.mpris.MediaPlayer2.spotify", "Spotify", true);
        let mut b = a.clone();
        assert_eq!(a, b);
        b.art_bytes = Some(Arc::new(vec![1, 2, 3]));
        assert_ne!(a, b);
        a.art_bytes = b.art_bytes.clone();
        assert_eq!(a, b);
    }
}
