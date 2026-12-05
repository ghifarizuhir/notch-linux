use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_channel::{Receiver, Sender};
use dbus::blocking::stdintf::org_freedesktop_dbus::Properties;
use dbus::blocking::Connection;
use dbus::message::MatchRule;

const WATCHER_NAME: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_FALLBACK: &str = "org.x.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const WATCHER_IFACE: &str = "org.kde.StatusNotifierWatcher";
const SNI_IFACE: &str = "org.kde.StatusNotifierItem";
const PROPERTIES_IFACE: &str = "org.freedesktop.DBus.Properties";
const DBUS_TIMEOUT: Duration = Duration::from_millis(700);
const COMMAND_TIMEOUT: Duration = Duration::from_millis(800);
const SERVICE_GRACE: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayIcon {
    Name(String),
    Pixmap {
        width: i32,
        height: i32,
        argb: Vec<u8>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayItem {
    pub key: String,
    pub id: String,
    pub title: String,
    pub status: String,
    pub icon: Option<TrayIcon>,
    pub item_is_menu: bool,
    pub icon_theme_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayEvent {
    Snapshot(Vec<TrayItem>),
    ContextMenuUnsupported { key: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayCommand {
    Activate { key: String, x: i32, y: i32 },
    ContextMenu { key: String, x: i32, y: i32 },
}

pub fn spawn_tray_host(enabled: bool) -> (Receiver<TrayEvent>, Sender<TrayCommand>) {
    let (event_tx, event_rx) = async_channel::unbounded();
    let (command_tx, command_rx) = async_channel::unbounded();

    if !enabled {
        drop(event_tx);
        drop(command_rx);
        return (event_rx, command_tx);
    }

    let addresses: Arc<Mutex<HashMap<String, (String, String)>>> =
        Arc::new(Mutex::new(HashMap::new()));

    spawn_command_thread(command_rx, Arc::clone(&addresses), event_tx.clone());
    std::thread::spawn(move || watch_tray(event_tx, addresses));

    (event_rx, command_tx)
}

pub fn split_item_key(raw: &str) -> (String, String) {
    match raw.split_once('/') {
        Some((service, path)) if !path.is_empty() => {
            (service.to_string(), format!("/{path}"))
        }
        Some((service, _)) => (service.to_string(), "/StatusNotifierItem".to_string()),
        None => (raw.to_string(), "/StatusNotifierItem".to_string()),
    }
}

pub fn is_own_item(own_pid: u32, item_owner_pid: Option<u32>, id: &str) -> bool {
    item_owner_pid == Some(own_pid) || id == "com.notch.linux"
}

pub fn argb_to_rgba(argb: &[u8]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(argb.len());
    for pixel in argb.chunks_exact(4) {
        rgba.extend_from_slice(&[pixel[1], pixel[2], pixel[3], pixel[0]]);
    }
    rgba
}

pub fn select_pixmap(
    pixmaps: &[(i32, i32, Vec<u8>)],
    max: i32,
) -> Option<(i32, i32, Vec<u8>)> {
    let usable = |(w, h, data): &(i32, i32, Vec<u8>)| {
        let expected = (*w as usize)
            .checked_mul(*h as usize)
            .and_then(|pixels| pixels.checked_mul(4));
        expected == Some(data.len())
    };
    pixmaps
        .iter()
        .filter(|p| usable(p) && p.0 <= max && p.1 <= max)
        .max_by_key(|p| p.0 * p.1)
        .or_else(|| {
            pixmaps
                .iter()
                .filter(|p| usable(p))
                .min_by_key(|p| p.0 * p.1)
        })
        .cloned()
}

fn name_has_owner(conn: &Connection, name: &str) -> bool {
    let proxy = conn.with_proxy(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        DBUS_TIMEOUT,
    );
    let result: Result<(bool,), _> =
        proxy.method_call("org.freedesktop.DBus", "NameHasOwner", (name,));
    result.map(|(has,)| has).unwrap_or(false)
}

fn host_name(conn: &Connection) -> String {
    let candidate = format!("org.kde.StatusNotifierHost-{}", std::process::id());
    if conn
        .request_name(candidate.clone(), false, false, true)
        .is_ok()
    {
        candidate
    } else {
        conn.unique_name().to_string()
    }
}

fn register_host(conn: &Connection, host: &str) {
    for watcher_name in [WATCHER_NAME, WATCHER_FALLBACK] {
        let watcher = conn.with_proxy(watcher_name, WATCHER_PATH, DBUS_TIMEOUT);
        let result: Result<(), _> = watcher.method_call(
            WATCHER_IFACE,
            "RegisterStatusNotifierHost",
            (host,),
        );
        if result.is_ok() {
            return;
        }
    }
}

fn item_owner_pid(conn: &Connection, service: &str) -> Option<u32> {
    let dbus = conn.with_proxy(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        DBUS_TIMEOUT,
    );
    let result: Result<(u32,), _> = dbus.method_call(
        "org.freedesktop.DBus",
        "GetConnectionUnixProcessID",
        (service,),
    );
    result.map(|(pid,)| pid).ok()
}

fn read_item(conn: &Connection, raw: &str) -> Option<TrayItem> {
    let (service, path) = split_item_key(raw);
    let owner = item_owner_pid(conn, &service)?;
    let proxy = conn.with_proxy(service.as_str(), path.as_str(), DBUS_TIMEOUT);

    let id: String = proxy
        .get(SNI_IFACE, "Id")
        .ok()
        .filter(|id: &String| !id.is_empty())?;

    if is_own_item(std::process::id(), Some(owner), &id) {
        return None;
    }

    let title: String = proxy
        .get(SNI_IFACE, "Title")
        .ok()
        .filter(|title: &String| !title.is_empty())
        .unwrap_or_else(|| id.clone());
    let status: String = proxy
        .get(SNI_IFACE, "Status")
        .unwrap_or_else(|_| "Active".to_string());
    let icon_name: String = proxy.get(SNI_IFACE, "IconName").unwrap_or_default();
    let pixmaps: Vec<(i32, i32, Vec<u8>)> =
        proxy.get(SNI_IFACE, "IconPixmap").unwrap_or_default();
    let item_is_menu: bool = proxy.get(SNI_IFACE, "ItemIsMenu").unwrap_or(false);
    let icon_theme_path: Option<String> = proxy
        .get(SNI_IFACE, "IconThemePath")
        .ok()
        .filter(|path: &String| !path.is_empty());

    let icon = if !icon_name.is_empty() {
        Some(TrayIcon::Name(icon_name))
    } else {
        select_pixmap(&pixmaps, 36).map(|(width, height, argb)| TrayIcon::Pixmap {
            width,
            height,
            argb,
        })
    };

    Some(TrayItem {
        key: raw.to_string(),
        id,
        title,
        status,
        icon,
        item_is_menu,
        icon_theme_path,
    })
}

fn read_snapshot(conn: &Connection) -> Vec<TrayItem> {
    let Some(watcher_name) = [WATCHER_NAME, WATCHER_FALLBACK]
        .into_iter()
        .find(|name| name_has_owner(conn, name))
    else {
        return Vec::new();
    };

    let watcher = conn.with_proxy(watcher_name, WATCHER_PATH, DBUS_TIMEOUT);
    let items: Vec<String> = watcher
        .get(WATCHER_IFACE, "RegisteredStatusNotifierItems")
        .unwrap_or_default();

    items
        .iter()
        .filter_map(|raw| read_item(conn, raw))
        .collect()
}

fn update_addresses(
    addresses: &Arc<Mutex<HashMap<String, (String, String)>>>,
    snapshot: &[TrayItem],
) {
    let mut map = addresses.lock().unwrap();
    map.clear();
    for item in snapshot {
        map.insert(item.key.clone(), split_item_key(&item.key));
    }
}

fn send_snapshot(
    tx: &Sender<TrayEvent>,
    last: &mut Option<Vec<TrayItem>>,
    snapshot: Vec<TrayItem>,
) -> bool {
    if last.as_ref() == Some(&snapshot) {
        return true;
    }
    *last = Some(snapshot.clone());
    tx.send_blocking(TrayEvent::Snapshot(snapshot)).is_ok()
}

fn watch_tray(
    tx: Sender<TrayEvent>,
    addresses: Arc<Mutex<HashMap<String, (String, String)>>>,
) {
    let Ok(conn) = Connection::new_session() else {
        return;
    };

    let host = host_name(&conn);
    register_host(&conn, &host);

    let dirty = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let owner_changed = Arc::new(std::sync::atomic::AtomicBool::new(false));

    let d = Arc::clone(&dirty);
    let _ = conn.add_match(
        MatchRule::new_signal(PROPERTIES_IFACE, "PropertiesChanged"),
        move |_: (), _, _| {
            d.store(true, std::sync::atomic::Ordering::Relaxed);
            true
        },
    );

    let d = Arc::clone(&dirty);
    let o = Arc::clone(&owner_changed);
    let _ = conn.add_match(
        MatchRule::new_signal("org.freedesktop.DBus", "NameOwnerChanged"),
        move |_: (), _, _| {
            o.store(true, std::sync::atomic::Ordering::Relaxed);
            d.store(true, std::sync::atomic::Ordering::Relaxed);
            true
        },
    );

    for member in ["NewIcon", "NewTitle", "NewStatus", "NewToolTip"] {
        let d = Arc::clone(&dirty);
        let _ = conn.add_match(
            MatchRule::new_signal(SNI_IFACE, member),
            move |_: (), _, _| {
                d.store(true, std::sync::atomic::Ordering::Relaxed);
                true
            },
        );
    }

    let mut last: Option<Vec<TrayItem>> = None;
    let mut clear_since: Option<Instant> = None;

    loop {
        if dirty.swap(false, std::sync::atomic::Ordering::Relaxed) {
            let _ = conn.process(Duration::from_millis(50));
            let watcher_present = name_has_owner(&conn, WATCHER_NAME)
                || name_has_owner(&conn, WATCHER_FALLBACK);
            let snapshot = if watcher_present {
                register_host(&conn, &host);
                read_snapshot(&conn)
            } else {
                Vec::new()
            };

            if snapshot.is_empty() && last.as_ref().is_some_and(|items| !items.is_empty()) {
                clear_since.get_or_insert_with(Instant::now);
            } else {
                clear_since = None;
                update_addresses(&addresses, &snapshot);
                if !send_snapshot(&tx, &mut last, snapshot) {
                    return;
                }
            }
        }

        if owner_changed.swap(false, std::sync::atomic::Ordering::Relaxed)
            && !(name_has_owner(&conn, WATCHER_NAME)
                || name_has_owner(&conn, WATCHER_FALLBACK))
            && last.as_ref().is_some_and(|items| !items.is_empty())
        {
            clear_since.get_or_insert_with(Instant::now);
        }

        let timeout = if clear_since.is_some() {
            Duration::from_millis(250)
        } else {
            Duration::from_secs(3600)
        };
        let _ = conn.process(timeout);

        if clear_since
            .is_some_and(|since| since.elapsed() >= SERVICE_GRACE)
        {
            clear_since = None;
            addresses.lock().unwrap().clear();
            if !send_snapshot(&tx, &mut last, Vec::new()) {
                return;
            }
        }
    }
}

fn spawn_command_thread(
    rx: Receiver<TrayCommand>,
    addresses: Arc<Mutex<HashMap<String, (String, String)>>>,
    event_tx: Sender<TrayEvent>,
) {
    std::thread::spawn(move || {
        let Ok(conn) = Connection::new_session() else {
            return;
        };
        let mut logged_unsupported = std::collections::HashSet::new();
        while let Ok(command) = rx.recv_blocking() {
            match command {
                TrayCommand::Activate { key, x, y } => {
                    let address = addresses.lock().unwrap().get(&key).cloned();
                    let Some((service, path)) = address else {
                        continue;
                    };
                    let proxy = conn.with_proxy(service.as_str(), path.as_str(), COMMAND_TIMEOUT);
                    let _: Result<(), _> = proxy.method_call(SNI_IFACE, "Activate", (x, y));
                }
                TrayCommand::ContextMenu { key, x, y } => {
                    let address = addresses.lock().unwrap().get(&key).cloned();
                    let Some((service, path)) = address else {
                        continue;
                    };
                    let proxy = conn.with_proxy(service.as_str(), path.as_str(), COMMAND_TIMEOUT);
                    let res: Result<(), _> = proxy.method_call(SNI_IFACE, "ContextMenu", (x, y));
                    if let Err(err) = res {
                        if logged_unsupported.insert(key.clone()) {
                            eprintln!("trayhost: ContextMenu unsupported for {key}: {err}");
                        }
                        let _ = event_tx.send_blocking(TrayEvent::ContextMenuUnsupported { key });
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_watcher_keys_with_or_without_paths() {
        assert_eq!(
            split_item_key(":1.72/StatusNotifierItem"),
            (":1.72".into(), "/StatusNotifierItem".into())
        );
        assert_eq!(
            split_item_key(":1.2"),
            (":1.2".into(), "/StatusNotifierItem".into())
        );
    }

    #[test]
    fn filters_notch_by_pid_or_id() {
        assert!(is_own_item(81460, Some(81460), "whatever"));
        assert!(is_own_item(81460, None, "com.notch.linux"));
        assert!(!is_own_item(81460, Some(1234), "blueman"));
    }

    #[test]
    fn converts_argb_to_rgba_and_selects_largest_pixmap() {
        assert_eq!(argb_to_rgba(&[255, 10, 20, 30]), vec![10, 20, 30, 255]);
        let picks = vec![
            (16, 16, vec![0; 1024]),
            (32, 32, vec![0; 4096]),
            (64, 64, vec![0; 16384]),
        ];
        assert_eq!(select_pixmap(&picks, 36).unwrap().0, 32);
        let malformed = vec![(32, 32, vec![0; 12])];
        assert!(select_pixmap(&malformed, 36).is_none());
    }

    #[test]
    #[ignore]
    fn lists_current_tray_items() {
        let (rx, _tx) = spawn_tray_host(true);
        let snapshot = match rx.recv_blocking() {
            Ok(TrayEvent::Snapshot(items)) => items,
            Ok(TrayEvent::ContextMenuUnsupported { .. }) | Err(_) => Vec::new(),
        };
        println!(
            "tray items: {:?}",
            snapshot.iter().map(|i| &i.id).collect::<Vec<_>>()
        );
        assert!(!snapshot.is_empty());
        assert!(snapshot.iter().all(|item| item.id != "com.notch.linux"));
    }

    #[test]
    #[ignore]
    fn skips_dead_watcher_entries() {
        let conn = Connection::new_session().expect("session bus");
        assert!(read_item(&conn, ":1.999999/StatusNotifierItem").is_none());
    }
}
