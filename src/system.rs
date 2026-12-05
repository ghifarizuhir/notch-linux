use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_channel::{Receiver, Sender};
use dbus::arg::{PropMap, RefArg};
use dbus::blocking::stdintf::org_freedesktop_dbus::Properties;
use dbus::blocking::Connection;
use dbus::message::MatchRule;

const UPOWER_NAME: &str = "org.freedesktop.UPower";
const UPOWER_PATH: &str = "/org/freedesktop/UPower";
const UPOWER_DEVICE_IFACE: &str = "org.freedesktop.UPower.Device";
const PROPERTIES_IFACE: &str = "org.freedesktop.DBus.Properties";
const NM_NAME: &str = "org.freedesktop.NetworkManager";
const NM_PATH: &str = "/org/freedesktop/NetworkManager";
const NM_IFACE: &str = "org.freedesktop.NetworkManager";
const NM_DEVICE_IFACE: &str = "org.freedesktop.NetworkManager.Device";
const NM_WIRELESS_IFACE: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const NM_AP_IFACE: &str = "org.freedesktop.NetworkManager.AccessPoint";
const BLUEZ_NAME: &str = "org.bluez";
const BLUEZ_ADAPTER_IFACE: &str = "org.bluez.Adapter1";
const BLUEZ_DEVICE_IFACE: &str = "org.bluez.Device1";
const OBJECT_MANAGER_IFACE: &str = "org.freedesktop.DBus.ObjectManager";
const SERVICE_GRACE: Duration = Duration::from_secs(3);
const DBUS_TIMEOUT: Duration = Duration::from_millis(700);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BatteryState {
    #[default]
    Unknown,
    Charging,
    Discharging,
    Full,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BatteryInfo {
    pub present: bool,
    pub percent: u8,
    pub state: BatteryState,
    pub time_to_empty_secs: Option<u64>,
    pub time_to_full_secs: Option<u64>,
    pub health_percent: Option<u8>,
    pub cycles: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WifiState {
    #[default]
    Off,
    Connecting,
    Disconnected,
    Connected,
    Limited,
    NoInternet,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WifiInfo {
    pub present: bool,
    pub enabled: bool,
    pub state: WifiState,
    pub ssid: Option<String>,
    pub strength: Option<u8>,
    pub ipv4: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BluetoothInfo {
    pub present: bool,
    pub powered: bool,
    pub discovering: bool,
    pub connected_devices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SystemEvent {
    Battery(Option<BatteryInfo>),
    Wifi(Option<WifiInfo>),
    Bluetooth(Option<BluetoothInfo>),
}

pub fn spawn_battery_watcher(tx: Sender<SystemEvent>) {
    std::thread::spawn(move || watch_battery(tx));
}

pub fn clamp_percent(value: f64) -> u8 {
    value.round().clamp(0.0, 100.0) as u8
}

pub fn battery_state_from_upower(raw: u32) -> BatteryState {
    match raw {
        1 | 5 => BatteryState::Charging,
        2 => BatteryState::Discharging,
        4 => BatteryState::Full,
        _ => BatteryState::Unknown,
    }
}

pub fn battery_from_upower(
    percent: f64,
    state: u32,
    present: bool,
    time_to_empty: i64,
    time_to_full: i64,
    capacity: f64,
    cycles: i32,
) -> Option<BatteryInfo> {
    if !present {
        return None;
    }
    let state = battery_state_from_upower(state);
    Some(BatteryInfo {
        present: true,
        percent: clamp_percent(percent),
        state,
        time_to_empty_secs: (state == BatteryState::Discharging && time_to_empty > 0)
            .then_some(time_to_empty as u64),
        time_to_full_secs: (state == BatteryState::Charging && time_to_full > 0)
            .then_some(time_to_full as u64),
        health_percent: (capacity > 0.0).then(|| clamp_percent(capacity)),
        cycles: (cycles > 0).then_some(cycles as u32),
    })
}

pub fn format_battery_time(seconds: Option<u64>) -> Option<String> {
    let seconds = seconds.filter(|s| *s > 0)?;
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    if hours > 0 {
        Some(format!("{hours}h{minutes:02}m"))
    } else {
        Some(format!("{}m", minutes.max(1)))
    }
}

pub fn parse_sysfs_battery(capacity: &str, status: &str, ac_online: bool) -> Option<BatteryInfo> {
    let percent = clamp_percent(capacity.trim().parse::<f64>().ok()?);
    let state = match status.trim() {
        "Charging" => BatteryState::Charging,
        "Full" => BatteryState::Full,
        "Not charging" if ac_online => BatteryState::Full,
        "Discharging" | "Not charging" => BatteryState::Discharging,
        _ => BatteryState::Unknown,
    };
    Some(BatteryInfo {
        present: true,
        percent,
        state,
        ..Default::default()
    })
}

pub fn wifi_state_from_nm(
    enabled: bool,
    nm_state: u32,
    connectivity: u32,
    has_ap: bool,
) -> WifiState {
    if !enabled {
        return WifiState::Off;
    }
    if (40..=90).contains(&nm_state) {
        return WifiState::Connecting;
    }
    if nm_state == 100 && has_ap {
        return match connectivity {
            1 => WifiState::NoInternet,
            2 | 3 => WifiState::Limited,
            _ => WifiState::Connected,
        };
    }
    WifiState::Disconnected
}

pub fn decode_ssid(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).to_string()
}

pub fn next_signal_band(previous: u8, strength: u8) -> u8 {
    let previous = previous.min(3);
    match previous {
        3 => {
            if strength >= 62 {
                3
            } else if strength >= 33 {
                2
            } else if strength > 0 {
                1
            } else {
                0
            }
        }
        2 => {
            if strength >= 66 {
                3
            } else if strength < 29 {
                if strength > 0 {
                    1
                } else {
                    0
                }
            } else {
                2
            }
        }
        _ => {
            if strength >= 66 {
                3
            } else if strength >= 33 {
                2
            } else if strength > 0 {
                1
            } else {
                0
            }
        }
    }
}

pub fn bluetooth_device_label(
    alias: Option<&str>,
    name: Option<&str>,
    address: Option<&str>,
) -> Option<String> {
    [alias, name, address]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn parse_bluez_snapshot(
    adapters: &[(bool, bool)],
    devices: &[(bool, String)],
) -> Option<BluetoothInfo> {
    if adapters.is_empty() {
        return None;
    }
    let powered = adapters.iter().any(|(p, _)| *p);
    let discovering = powered && adapters.iter().any(|(p, d)| *p && *d);
    let mut connected_devices = if powered {
        devices
            .iter()
            .filter(|(connected, label)| *connected && !label.trim().is_empty())
            .map(|(_, label)| label.trim().to_string())
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    connected_devices.sort();
    connected_devices.dedup();
    Some(BluetoothInfo {
        present: true,
        powered,
        discovering,
        connected_devices,
    })
}

fn parse_bool_arg(arg: &dyn RefArg) -> Option<bool> {
    arg.as_u64().map(|v| v != 0)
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

fn read_battery(conn: &Connection) -> Option<BatteryInfo> {
    let manager = conn.with_proxy(UPOWER_NAME, UPOWER_PATH, DBUS_TIMEOUT);
    let (device_path,): (dbus::Path<'static>,) = manager
        .method_call(UPOWER_NAME, "GetDisplayDevice", ())
        .ok()?;
    let proxy = conn.with_proxy(UPOWER_NAME, device_path, DBUS_TIMEOUT);
    let (props,): (PropMap,) = proxy
        .method_call(PROPERTIES_IFACE, "GetAll", (UPOWER_DEVICE_IFACE,))
        .ok()?;

    let percent = props.get("Percentage").and_then(|v| v.0.as_f64())?;
    let state = props
        .get("State")
        .and_then(|v| v.0.as_u64())
        .unwrap_or(3) as u32;
    let present = props
        .get("IsPresent")
        .and_then(|v| parse_bool_arg(&*v.0))
        .unwrap_or(true);
    let time_to_empty = props
        .get("TimeToEmpty")
        .and_then(|v| v.0.as_i64())
        .unwrap_or(0);
    let time_to_full = props
        .get("TimeToFull")
        .and_then(|v| v.0.as_i64())
        .unwrap_or(0);
    let capacity = props
        .get("Capacity")
        .and_then(|v| v.0.as_f64())
        .unwrap_or(0.0);
    let cycles = props
        .get("Cycles")
        .and_then(|v| v.0.as_i64())
        .unwrap_or(0) as i32;

    battery_from_upower(
        percent,
        state,
        present,
        time_to_empty,
        time_to_full,
        capacity,
        cycles,
    )
}

fn send_battery(
    tx: &Sender<SystemEvent>,
    last: &mut Option<Option<BatteryInfo>>,
    info: Option<BatteryInfo>,
) -> bool {
    if last.as_ref() == Some(&info) {
        return true;
    }
    *last = Some(info.clone());
    tx.send_blocking(SystemEvent::Battery(info)).is_ok()
}

fn watch_battery(tx: Sender<SystemEvent>) {
    let Ok(conn) = Connection::new_system() else {
        return;
    };

    if !name_has_owner(&conn, UPOWER_NAME) {
        watch_battery_sysfs(tx);
        return;
    }

    let dirty = Arc::new(AtomicBool::new(true));
    let owner_changed = Arc::new(AtomicBool::new(false));

    let d = Arc::clone(&dirty);
    let _ = conn.add_match(
        MatchRule::new_signal(PROPERTIES_IFACE, "PropertiesChanged"),
        move |_: (), _, _| {
            d.store(true, Ordering::Relaxed);
            true
        },
    );

    let d = Arc::clone(&dirty);
    let o = Arc::clone(&owner_changed);
    let _ = conn.add_match(
        MatchRule::new_signal("org.freedesktop.DBus", "NameOwnerChanged"),
        move |_: (), _, _| {
            o.store(true, Ordering::Relaxed);
            d.store(true, Ordering::Relaxed);
            true
        },
    );

    let mut last: Option<Option<BatteryInfo>> = None;
    let mut missing_since: Option<Instant> = None;

    loop {
        if dirty.swap(false, Ordering::Relaxed) {
            let info = if name_has_owner(&conn, UPOWER_NAME) {
                read_battery(&conn)
            } else {
                None
            };
            if info.is_some() {
                missing_since = None;
                if !send_battery(&tx, &mut last, info) {
                    return;
                }
            } else {
                let had_value = last.as_ref().is_some_and(Option::is_some);
                if had_value {
                    missing_since.get_or_insert_with(Instant::now);
                } else {
                    missing_since = None;
                    if last.is_none() && !send_battery(&tx, &mut last, None) {
                        return;
                    }
                }
            }
        }

        if owner_changed.swap(false, Ordering::Relaxed)
            && !name_has_owner(&conn, UPOWER_NAME)
            && last.as_ref().is_some_and(Option::is_some)
        {
            missing_since.get_or_insert_with(Instant::now);
        }

        let timeout = if missing_since.is_some() {
            Duration::from_millis(250)
        } else {
            Duration::from_secs(3600)
        };
        let _ = conn.process(timeout);

        if missing_since
            .is_some_and(|since| since.elapsed() >= SERVICE_GRACE)
        {
            missing_since = None;
            if !send_battery(&tx, &mut last, None) {
                return;
            }
        }
    }
}

fn read_wifi(conn: &Connection) -> Option<WifiInfo> {
    let manager = conn.with_proxy(NM_NAME, NM_PATH, DBUS_TIMEOUT);
    let manager_state: u32 = manager.get(NM_IFACE, "State").ok()?;
    let connectivity: u32 = manager.get(NM_IFACE, "Connectivity").ok()?;
    let wireless_enabled: bool = manager.get(NM_IFACE, "WirelessEnabled").ok()?;
    let hardware_enabled: bool = manager.get(NM_IFACE, "WirelessHardwareEnabled").ok()?;
    let (devices,): (Vec<dbus::Path<'static>>,) = manager
        .method_call(NM_IFACE, "GetDevices", ())
        .ok()?;

    for device_path in devices {
        let device = conn.with_proxy(NM_NAME, device_path, DBUS_TIMEOUT);
        let device_type: u32 = device.get(NM_DEVICE_IFACE, "DeviceType").unwrap_or(0);
        if device_type != 2 {
            continue;
        }

        let device_state: u32 = device
            .get(NM_DEVICE_IFACE, "State")
            .unwrap_or(manager_state);
        let active_ap: dbus::Path<'static> = device
            .get(NM_WIRELESS_IFACE, "ActiveAccessPoint")
            .unwrap_or_else(|_| "/".into());
        let has_ap = &*active_ap != "/";

        let mut ssid = None;
        let mut strength = None;
        if has_ap {
            let ap = conn.with_proxy(NM_NAME, active_ap, DBUS_TIMEOUT);
            if let Ok(bytes) = ap.get::<Vec<u8>>(NM_AP_IFACE, "Ssid") {
                ssid = Some(decode_ssid(&bytes));
            }
            if let Ok(value) = ap.get::<u8>(NM_AP_IFACE, "Strength") {
                strength = Some(value);
            }
        }

        let enabled = wireless_enabled && hardware_enabled;
        return Some(WifiInfo {
            present: true,
            enabled,
            state: wifi_state_from_nm(enabled, device_state, connectivity, has_ap),
            ssid,
            strength,
            ipv4: None,
        });
    }

    None
}

fn send_wifi(
    tx: &Sender<SystemEvent>,
    last: &mut Option<Option<WifiInfo>>,
    info: Option<WifiInfo>,
) -> bool {
    if last.as_ref() == Some(&info) {
        return true;
    }
    *last = Some(info.clone());
    tx.send_blocking(SystemEvent::Wifi(info)).is_ok()
}

fn watch_wifi(tx: Sender<SystemEvent>) {
    let Ok(conn) = Connection::new_system() else {
        return;
    };
    let dirty = Arc::new(AtomicBool::new(true));
    let owner_changed = Arc::new(AtomicBool::new(false));

    let d = Arc::clone(&dirty);
    let _ = conn.add_match(
        MatchRule::new_signal(PROPERTIES_IFACE, "PropertiesChanged"),
        move |_: (), _, _| {
            d.store(true, Ordering::Relaxed);
            true
        },
    );

    let d = Arc::clone(&dirty);
    let o = Arc::clone(&owner_changed);
    let _ = conn.add_match(
        MatchRule::new_signal("org.freedesktop.DBus", "NameOwnerChanged"),
        move |_: (), _, _| {
            o.store(true, Ordering::Relaxed);
            d.store(true, Ordering::Relaxed);
            true
        },
    );

    let mut last: Option<Option<WifiInfo>> = None;
    let mut missing_since: Option<Instant> = None;

    loop {
        if dirty.swap(false, Ordering::Relaxed) {
            let _ = conn.process(Duration::from_millis(100));
            let info = if name_has_owner(&conn, NM_NAME) {
                read_wifi(&conn)
            } else {
                None
            };
            if info.is_some() {
                missing_since = None;
                if !send_wifi(&tx, &mut last, info) {
                    return;
                }
            } else {
                let had_value = last.as_ref().is_some_and(Option::is_some);
                if had_value {
                    missing_since.get_or_insert_with(Instant::now);
                } else {
                    missing_since = None;
                    if last.is_none() && !send_wifi(&tx, &mut last, None) {
                        return;
                    }
                }
            }
        }

        if owner_changed.swap(false, Ordering::Relaxed)
            && !name_has_owner(&conn, NM_NAME)
            && last.as_ref().is_some_and(Option::is_some)
        {
            missing_since.get_or_insert_with(Instant::now);
        }

        let timeout = if missing_since.is_some() {
            Duration::from_millis(250)
        } else {
            Duration::from_secs(3600)
        };
        let _ = conn.process(timeout);

        if missing_since
            .is_some_and(|since| since.elapsed() >= SERVICE_GRACE)
        {
            missing_since = None;
            if !send_wifi(&tx, &mut last, None) {
                return;
            }
        }
    }
}

pub fn spawn_wifi_watcher(tx: Sender<SystemEvent>) {
    std::thread::spawn(move || watch_wifi(tx));
}

type BluezManagedObjects = HashMap<dbus::Path<'static>, HashMap<String, PropMap>>;

fn read_bluetooth(conn: &Connection) -> Option<BluetoothInfo> {
    let proxy = conn.with_proxy(BLUEZ_NAME, "/", DBUS_TIMEOUT);
    let (objects,): (BluezManagedObjects,) = proxy
        .method_call(OBJECT_MANAGER_IFACE, "GetManagedObjects", ())
        .ok()?;

    let mut adapters = Vec::new();
    let mut devices = Vec::new();

    for ifaces in objects.values() {
        if let Some(props) = ifaces.get(BLUEZ_ADAPTER_IFACE) {
            let powered = props
                .get("Powered")
                .and_then(|v| parse_bool_arg(&*v.0))
                .unwrap_or(false);
            let discovering = props
                .get("Discovering")
                .and_then(|v| parse_bool_arg(&*v.0))
                .unwrap_or(false);
            adapters.push((powered, discovering));
        }
        if let Some(props) = ifaces.get(BLUEZ_DEVICE_IFACE) {
            let connected = props
                .get("Connected")
                .and_then(|v| parse_bool_arg(&*v.0))
                .unwrap_or(false);
            let alias = props.get("Alias").and_then(|v| v.0.as_str());
            let name = props.get("Name").and_then(|v| v.0.as_str());
            let address = props.get("Address").and_then(|v| v.0.as_str());
            if let Some(label) = bluetooth_device_label(alias, name, address) {
                devices.push((connected, label));
            }
        }
    }

    parse_bluez_snapshot(&adapters, &devices)
}

fn send_bluetooth(
    tx: &Sender<SystemEvent>,
    last: &mut Option<Option<BluetoothInfo>>,
    info: Option<BluetoothInfo>,
) -> bool {
    if last.as_ref() == Some(&info) {
        return true;
    }
    *last = Some(info.clone());
    tx.send_blocking(SystemEvent::Bluetooth(info)).is_ok()
}

fn watch_bluetooth(tx: Sender<SystemEvent>) {
    let Ok(conn) = Connection::new_system() else {
        return;
    };

    let dirty = Arc::new(AtomicBool::new(true));
    let owner_changed = Arc::new(AtomicBool::new(false));

    for (iface, member) in [
        (PROPERTIES_IFACE, "PropertiesChanged"),
        (OBJECT_MANAGER_IFACE, "InterfacesAdded"),
        (OBJECT_MANAGER_IFACE, "InterfacesRemoved"),
    ] {
        let d = Arc::clone(&dirty);
        let _ = conn.add_match(
            MatchRule::new_signal(iface, member),
            move |_: (), _, _| {
                d.store(true, Ordering::Relaxed);
                true
            },
        );
    }

    let d = Arc::clone(&dirty);
    let o = Arc::clone(&owner_changed);
    let _ = conn.add_match(
        MatchRule::new_signal("org.freedesktop.DBus", "NameOwnerChanged"),
        move |_: (), _, _| {
            o.store(true, Ordering::Relaxed);
            d.store(true, Ordering::Relaxed);
            true
        },
    );

    let mut last: Option<Option<BluetoothInfo>> = None;
    let mut missing_since: Option<Instant> = None;

    loop {
        if dirty.swap(false, Ordering::Relaxed) {
            let info = if name_has_owner(&conn, BLUEZ_NAME) {
                read_bluetooth(&conn)
            } else {
                None
            };
            if info.is_some() {
                missing_since = None;
                if !send_bluetooth(&tx, &mut last, info) {
                    return;
                }
            } else {
                let had_value = last.as_ref().is_some_and(Option::is_some);
                if had_value {
                    missing_since.get_or_insert_with(Instant::now);
                } else {
                    missing_since = None;
                    if last.is_none() && !send_bluetooth(&tx, &mut last, None) {
                        return;
                    }
                }
            }
        }

        if owner_changed.swap(false, Ordering::Relaxed)
            && !name_has_owner(&conn, BLUEZ_NAME)
            && last.as_ref().is_some_and(Option::is_some)
        {
            missing_since.get_or_insert_with(Instant::now);
        }

        let timeout = if missing_since.is_some() {
            Duration::from_millis(250)
        } else {
            Duration::from_secs(3600)
        };
        let _ = conn.process(timeout);

        if missing_since.is_some_and(|since| since.elapsed() >= SERVICE_GRACE) {
            missing_since = None;
            if !send_bluetooth(&tx, &mut last, None) {
                return;
            }
        }
    }
}

pub fn spawn_bluetooth_watcher(tx: Sender<SystemEvent>) {
    std::thread::spawn(move || watch_bluetooth(tx));
}

pub fn spawn_system_watchers() -> Receiver<SystemEvent> {
    let (tx, rx) = async_channel::unbounded();
    spawn_battery_watcher(tx.clone());
    spawn_wifi_watcher(tx.clone());
    spawn_bluetooth_watcher(tx);
    rx
}

fn read_sysfs_battery() -> Option<BatteryInfo> {
    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    let mut battery_dir: Option<PathBuf> = None;
    let mut ac_online = false;

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("BAT") {
            battery_dir = Some(entry.path());
        } else if name.starts_with("AC") || name.starts_with("ADP") || name.starts_with("ACAD") {
            ac_online = fs::read_to_string(entry.path().join("online"))
                .map(|value| value.trim() == "1")
                .unwrap_or(false);
        }
    }

    let dir = battery_dir?;
    let capacity = fs::read_to_string(dir.join("capacity"))
        .ok()
        .and_then(|value| value.trim().parse::<f64>().ok())
        .or_else(|| read_sysfs_charge_ratio(&dir))?;
    let status = fs::read_to_string(dir.join("status")).ok()?;
    parse_sysfs_battery(&capacity.to_string(), &status, ac_online)
}

fn read_sysfs_charge_ratio(dir: &std::path::Path) -> Option<f64> {
    for (now_file, full_file) in [
        ("charge_now", "charge_full"),
        ("energy_now", "energy_full"),
    ] {
        let now = fs::read_to_string(dir.join(now_file))
            .ok()
            .and_then(|value| value.trim().parse::<f64>().ok());
        let full = fs::read_to_string(dir.join(full_file))
            .ok()
            .and_then(|value| value.trim().parse::<f64>().ok());
        if let (Some(now), Some(full)) = (now, full) {
            if full > 0.0 {
                return Some((now / full) * 100.0);
            }
        }
    }
    None
}

fn watch_battery_sysfs(tx: Sender<SystemEvent>) {
    let mut last: Option<Option<BatteryInfo>> = None;
    if !send_battery(&tx, &mut last, read_sysfs_battery()) {
        return;
    }

    let Ok(mut child) = Command::new("udevadm")
        .env("LC_ALL", "C")
        .args(["monitor", "--udev", "--subsystem-match=power_supply"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };

    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if !line.contains("power_supply") {
                continue;
            }
            if !send_battery(&tx, &mut last, read_sysfs_battery()) {
                break;
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_battery_percentage() {
        assert_eq!(clamp_percent(-1.0), 0);
        assert_eq!(clamp_percent(87.6), 88);
        assert_eq!(clamp_percent(101.4), 100);
    }

    #[test]
    fn maps_upower_state() {
        assert_eq!(battery_state_from_upower(1), BatteryState::Charging);
        assert_eq!(battery_state_from_upower(5), BatteryState::Charging);
        assert_eq!(battery_state_from_upower(2), BatteryState::Discharging);
        assert_eq!(battery_state_from_upower(4), BatteryState::Full);
        assert_eq!(battery_state_from_upower(3), BatteryState::Unknown);
    }

    #[test]
    fn parses_sysfs_not_charging_as_full_when_on_ac() {
        let b = parse_sysfs_battery("87", "Not charging", true).unwrap();
        assert_eq!(b.percent, 87);
        assert_eq!(b.state, BatteryState::Full);
    }

    #[test]
    fn builds_battery_snapshot_from_upower_props() {
        let b = battery_from_upower(87.6, 1, true, 0, 13320, 73.3, 359).unwrap();
        assert_eq!(b.percent, 88);
        assert_eq!(b.state, BatteryState::Charging);
        assert_eq!(b.time_to_full_secs, Some(13320));
        assert_eq!(b.time_to_empty_secs, None);
        assert_eq!(b.health_percent, Some(73));
        assert_eq!(b.cycles, Some(359));
    }

    #[test]
    fn reads_sysfs_charge_ratio_when_capacity_is_missing() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("notch-sysfs-test-{nanos}"));
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join("charge_now"), "3000\n").expect("now");
        std::fs::write(dir.join("charge_full"), "4000\n").expect("full");
        assert_eq!(read_sysfs_charge_ratio(&dir), Some(75.0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn formats_battery_time() {
        assert_eq!(format_battery_time(Some(13320)), Some("3h42m".to_string()));
        assert_eq!(format_battery_time(Some(420)), Some("7m".to_string()));
        assert_eq!(format_battery_time(None), None);
        assert_eq!(format_battery_time(Some(0)), None);
    }

    #[test]
    fn maps_wifi_states_without_confusing_off_and_disconnected() {
        assert_eq!(wifi_state_from_nm(false, 30, 0, false), WifiState::Off);
        assert_eq!(wifi_state_from_nm(true, 30, 0, false), WifiState::Disconnected);
        assert_eq!(wifi_state_from_nm(true, 70, 0, false), WifiState::Connecting);
        assert_eq!(wifi_state_from_nm(true, 100, 4, true), WifiState::Connected);
        assert_eq!(wifi_state_from_nm(true, 100, 0, true), WifiState::Connected);
        assert_eq!(wifi_state_from_nm(true, 100, 1, true), WifiState::NoInternet);
        assert_eq!(wifi_state_from_nm(true, 100, 2, true), WifiState::Limited);
    }

    #[test]
    fn decodes_ssid_and_strips_nul() {
        assert_eq!(decode_ssid(b"ukkasyah_5G\0"), "ukkasyah_5G");
    }

    #[test]
    fn holds_signal_band_hysteresis() {
        assert_eq!(next_signal_band(2, 51), 2);
        assert_eq!(next_signal_band(2, 65), 2);
        assert_eq!(next_signal_band(2, 66), 3);
        assert_eq!(next_signal_band(3, 61), 2);
        assert_eq!(next_signal_band(2, 29), 2);
        assert_eq!(next_signal_band(2, 28), 1);
    }

    #[test]
    fn resolves_bluetooth_device_label_priority() {
        assert_eq!(
            bluetooth_device_label(Some("WH-1000XM5"), Some("Sony"), Some("AA:BB")),
            Some("WH-1000XM5".to_string())
        );
        assert_eq!(
            bluetooth_device_label(Some("  "), Some("Keychron K2"), Some("AA:BB")),
            Some("Keychron K2".to_string())
        );
        assert_eq!(
            bluetooth_device_label(None, None, Some("AA:BB:CC:DD")),
            Some("AA:BB:CC:DD".to_string())
        );
        assert_eq!(bluetooth_device_label(None, Some(""), None), None);
    }

    #[test]
    fn parses_bluez_snapshot_with_and_without_adapters() {
        assert_eq!(parse_bluez_snapshot(&[], &[(true, "Mouse".into())]), None);

        let off = parse_bluez_snapshot(
            &[(false, true)],
            &[(true, "WH-1000XM5".into())],
        )
        .unwrap();
        assert!(off.present);
        assert!(!off.powered);
        assert!(!off.discovering);
        assert!(off.connected_devices.is_empty());

        let on = parse_bluez_snapshot(
            &[(true, true)],
            &[
                (true, "WH-1000XM5".into()),
                (false, "Disconnected Bud".into()),
                (true, "Keychron K2".into()),
                (true, "WH-1000XM5".into()),
            ],
        )
        .unwrap();
        assert!(on.present);
        assert!(on.powered);
        assert!(on.discovering);
        assert_eq!(
            on.connected_devices,
            vec!["Keychron K2".to_string(), "WH-1000XM5".to_string()]
        );
    }

    #[test]
    #[ignore]
    fn reads_current_system_state() {
        let conn = Connection::new_system().expect("system bus");
        let battery = read_battery(&conn);
        let wifi = read_wifi(&conn);
        println!("battery={battery:?} wifi={wifi:?}");
        assert!(battery.is_some() || wifi.is_some());
    }
}
