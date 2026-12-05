# System Mirror Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Mirror battery, Wi-Fi, and SNI tray icons into Notch while Cinnamon keeps its panel, tray, and notification daemon, and the `224/288×34` / `408×362` shell geometry stays exact.

**Architecture:** Two background D-Bus workers feed `async_channel` snapshots to the GTK main thread. `src/system.rs` owns UPower/NetworkManager; `src/trayhost.rs` owns StatusNotifierWatcher items and `Activate` commands. The UI adds a fixed `34px` collapsed cluster and a fixed `76px` tray slot inside the existing Clipboard header. No new crates.

**Tech Stack:** Rust 2021, GTK4 4.12, gdk4-x11, dbus 0.9, x11rb 0.13, async-channel 2.3.

**Spec:** [docs/superpowers/specs/2026-12-05-system-mirror-design.md](file:///home/ghifari/notch-linux/docs/superpowers/specs/2026-12-05-system-mirror-design.md)

## Global Constraints

- Collapsed `224×34` single / `288×34` dual; expanded `408×362`; title worst-case `130/132`; Clipboard header inner `364×24`.
- Header budget: `62 CLIPBOARD + 77 status + 24 battery + 24 Wi-Fi + 1 hairline + 76 tray + 64 Clear + 6×6 gaps = 364`. Keep the existing `CLIPBOARD`/`Clear` styling; the status flex absorbs font metrics (min `64`).
- Tray slot is always `76px`; 3 icons, or 2 icons + a `24×18` `+N` when a 4th exists. Slot width never animates.
- Buttons are `24×24` with `16×16` icons (battery glyph `16×10`, Wi-Fi `12×12`); focus ring uses `outline-offset: -2px`.
- No new dependencies. `Cargo.toml` stays unchanged.
- Never own `org.freedesktop.Notifications` or `org.kde.StatusNotifierWatcher`; never remove Cinnamon applets; no notification messages/history.
- Workers never touch GTK objects. No blocking D-Bus/CLI on the GTK thread.
- No periodic polling. Use D-Bus match rules and a blocking `process`; service-loss grace is a one-shot 3s deadline.
- Battery/Wi-Fi updates are diff-guarded; CSS uses explicit `opacity`/`background-color`/`border-color`/`color`; never `transition: all`.
- Green `#34D399` is reserved for media/Status Morph; no system-cluster state uses it.
- `cargo check && cargo test` after every Rust task.
- **Do not commit.** This working tree has a large unrelated uncommitted rewrite and all `src/*.rs` files are untracked. Do not create a git worktree either (it would omit the untracked implementation). Checkpoint with the task's verification commands and leave the tree intact.
- Do not touch `.env` files or unrelated code.

## Review Focus

1. **Header exactly 364px:** `CLIPBOARD` ~62px, `Clear` ~64px, 24px targets, 76px tray slot, 6px gaps. Any clipping or horizontal shift means the feature is broken.
2. **Popover orphaning:** collapse, fullscreen hide, and pin/unpin must call `popdown_all()`; no popover may float after the shell moves.
3. **Wi-Fi enabled-but-not-connected:** must show dim arcs, never an off slash; `WirelessEnabled=false` alone gets the slash.
4. **Tray ownership:** Notch's own item must be filtered by PID/Id; watcher restart must not flash an empty tray or leave ghosts.
5. **Keyboard Activate coordinates:** with the pointer parked on another monitor, keyboard activation must use the tray button's center, not the cursor.

---

### Task 1: FigCraft Flow I + motion spec

**Files:**
- Modify: `scripts/build_figcraft.py`
- Generated: `designs/notch.figcraft`
- Modify: `docs/MOTION_SPEC.md`

**Interfaces:**
- Consumes: the approved layout/metrics in the spec.
- Produces: Page 1 components and Page 4 Flow I frames used by later UI tasks; motion tokens stay the existing `12/14/16/18/20 s⁻¹` and CSS `150/180/220ms`.

- [ ] **Step 1: Add Page 1 components**

Add INSTANCE-only components/sets: `Battery Glyph` (Discharging/Charging/Full/20%/10%/Critical), `Wi-Fi Glyph` (3/2/1/Connecting/Disconnected/Limited-NoInternet/Off), `System Cluster`, `System Host / Clock`, `Tray Button` (Default/Hover/Press/Active), `Tray Overflow +N`, `System Detail Popover` (Battery|Wi-Fi), and `Clipboard Header` row widths `62/77/24/24/1/76/64` with `6px` gaps. Extend `System HUD Bar` with battery/Wi-Fi modes.

- [ ] **Step 2: Add Page 4 Flow I frames**

Add `Flow I · 1. Collapsed Clock→Cluster`, `2. Battery Charging`, `3. Battery Thresholds`, `4. Wi-Fi Strength & Hysteresis`, `5. Wi-Fi Off/Connecting/Disconnected/Limited`, `6. Low Battery / Wi-Fi Transient`, `7. Tray Populate / NewIcon`, `8. Tray Add/Remove/Overflow`, `9. Tray Hover/Press/Activate`, `10. Popovers & Keyboard`, `11. Expand / Fullscreen Coupling`.

- [ ] **Step 3: Build the file**

Run: `python3 scripts/build_figcraft.py`
Expected: `Generated .../designs/notch.figcraft` and exit 0.

- [ ] **Step 4: Render and inspect**

Run:
`figcraft-cli render --page "04 · Motion & Transition Storyboards" --out /tmp/notch-flow-i.png designs/notch.figcraft`
Expected: render succeeds; Flow I frames show 224/288/408×362 geometry, no clipped header, no orphan/missing instances.

- [ ] **Step 5: Update the motion spec**

Add the Flow I table to `docs/MOTION_SPEC.md` with the states, rates, and 3s grace/`popdown_all` notes. Mark it `Planned` (later tasks mark `Implemented`).

- [ ] **Step 6: Checkpoint (no commit)**

Run: `figcraft-cli info designs/notch.figcraft` and record page/node counts. Do not commit.

---

### Task 2: System data model + battery watcher

**Files:**
- Create: `src/system.rs`
- Modify: `src/main.rs` (`mod system;`)
- Test: `src/system.rs` (`#[cfg(test)] mod tests`)

**Interfaces:**
- Consumes: `async_channel::Sender<SystemEvent>`.
- Produces:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)] enum BatteryState { #[default] Unknown, Charging, Discharging, Full }`
  - `#[derive(Debug, Clone, PartialEq, Eq, Default)] struct BatteryInfo { present: bool, percent: u8, state: BatteryState, time_to_empty_secs: Option<u64>, time_to_full_secs: Option<u64>, health_percent: Option<u8>, cycles: Option<u32> }`
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)] enum WifiState { #[default] Off, Connecting, Disconnected, Connected, Limited, NoInternet }`
  - `#[derive(Debug, Clone, PartialEq, Eq, Default)] struct WifiInfo { present: bool, enabled: bool, state: WifiState, ssid: Option<String>, strength: Option<u8>, ipv4: Option<String> }`
  - `#[derive(Debug, Clone, PartialEq, Eq)] enum SystemEvent { Battery(Option<BatteryInfo>), Wifi(Option<WifiInfo>) }`
  - `fn spawn_battery_watcher(tx: Sender<SystemEvent>)` (spawns its own thread)
  - `fn clamp_percent(value: f64) -> u8`
  - `fn battery_state_from_upower(raw: u32) -> BatteryState`
  - `fn battery_from_upower(percent: f64, state: u32, present: bool, time_to_empty: i64, time_to_full: i64, capacity: f64, cycles: i32) -> Option<BatteryInfo>`
  - `fn parse_sysfs_battery(capacity: &str, status: &str, ac_online: bool) -> Option<BatteryInfo>`

- [ ] **Step 1: Write failing battery tests**

```rust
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
```

- [ ] **Step 2: Run the tests to confirm failure**

Run: `cargo test system::tests::clamps_battery_percentage`
Expected: FAIL because `system`/helpers do not exist.

- [ ] **Step 3: Implement the data model and pure helpers**

Implement the types and helpers in `src/system.rs`; add `mod system;` to `src/main.rs`. Map UPower `1/5` charging, `2` discharging, `4` full, everything else unknown. Clamp once, hide on `present == false`. Parse sysfs both `charge_*` and `energy_*`; status `"Not charging"` + AC is full.

- [ ] **Step 4: Run the tests**

Run: `cargo test system::tests`
Expected: all battery tests pass.

- [ ] **Step 5: Implement the UPower watcher**

Use a system-bus `dbus::blocking::Connection`. Read `GetDisplayDevice`, then `GetAll("org.freedesktop.UPower.Device")` on the returned path. Add match rules for `PropertiesChanged` and `NameOwnerChanged`; use a dirty flag and blocking `process` (no periodic poll). On owner loss start a one-shot 3s deadline; if it expires, send `Battery(None)`. Re-read and send only on change. If UPower is absent at startup, run the sysfs fallback with `udevadm monitor --subsystem-match=power_supply`.

- [ ] **Step 6: Verify compile and tests**

Run: `cargo check && cargo test`
Expected: PASS. No UI uses the channel yet; dead-code warnings are acceptable until Task 4.

- [ ] **Step 7: Checkpoint (no commit)**

Record `git status --short src/system.rs src/main.rs`; do not commit.

---

### Task 3: Wi-Fi watcher + combined system channel

**Files:**
- Modify: `src/system.rs`
- Test: `src/system.rs`

**Interfaces:**
- Consumes: `Sender<SystemEvent>`.
- Produces:
  - `fn spawn_wifi_watcher(tx: Sender<SystemEvent>)`
  - `fn spawn_system_watchers() -> async_channel::Receiver<SystemEvent>`
  - `fn wifi_state_from_nm(enabled: bool, nm_state: u32, connectivity: u32, has_ap: bool) -> WifiState`
  - `fn decode_ssid(bytes: &[u8]) -> String`
  - `fn next_signal_band(previous: u8, strength: u8) -> u8`

- [ ] **Step 1: Write failing Wi-Fi tests**

```rust
#[test]
fn maps_wifi_states_without_confusing_off_and_disconnected() {
    assert_eq!(wifi_state_from_nm(false, 30, 0, false), WifiState::Off);
    assert_eq!(wifi_state_from_nm(true, 30, 0, false), WifiState::Disconnected);
    assert_eq!(wifi_state_from_nm(true, 70, 0, false), WifiState::Connecting);
    assert_eq!(wifi_state_from_nm(true, 100, 4, true), WifiState::Connected);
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
```

- [ ] **Step 2: Run the tests to confirm failure**

Run: `cargo test system::tests::maps_wifi_states`
Expected: FAIL because the Wi-Fi helpers do not exist.

- [ ] **Step 3: Implement the Wi-Fi helpers**

Map `enabled == false` to `Off`; `nm_state` `40..=90` to `Connecting`; `100` with `connectivity == 4` to `Connected`, `2/3` to `Limited`, `0/1` to `NoInternet` when an AP exists; otherwise `Disconnected`. Decode `ay` as UTF-8 lossily and trim trailing NULs. Implement the 4-point/2-sample bands: 3 enters ≥66, leaves <62; 2 enters ≥33, leaves <29.

- [ ] **Step 4: Run the helper tests**

Run: `cargo test system::tests`
Expected: PASS.

- [ ] **Step 5: Implement the NetworkManager watcher**

Read manager `State`, `Connectivity`, `WirelessEnabled`, `WirelessHardwareEnabled`, `PrimaryConnection`; enumerate `GetDevices`, keep `DeviceType == 2`, read device `State`, `Managed`, `Interface`, `Wireless.ActiveAccessPoint`; read AP `Ssid`, `Strength`, optional `Ip4Config`. Add match rules for manager/device/AP `PropertiesChanged` and `NameOwnerChanged`; re-subscribe when `ActiveAccessPoint` changes; coalesce 100ms; 3s one-shot grace on owner loss. Re-read and send only on change.

- [ ] **Step 6: Add the combined spawner**

```rust
pub fn spawn_system_watchers() -> async_channel::Receiver<SystemEvent> {
    let (tx, rx) = async_channel::unbounded();
    spawn_battery_watcher(tx.clone());
    spawn_wifi_watcher(tx);
    rx
}
```

`spawn_battery_watcher`/`spawn_wifi_watcher` each spawn exactly one background thread and return; keep the public signatures.

- [ ] **Step 7: Verify**

Run: `cargo check && cargo test`
Expected: PASS. Manual sanity: `upower -d` and `nmcli device status` show the same values Notch will read; no `0%`/off fabrication for missing hardware.

- [ ] **Step 8: Checkpoint (no commit)**

Record `git status --short src/system.rs`; do not commit.

---

### Task 4: Collapsed battery/Wi-Fi cluster + clock handoff

**Files:**
- Modify: `src/ui.rs`
- Modify: `src/style.css`
- Modify: `src/main.rs`
- Test: `src/ui.rs` (`#[cfg(test)] mod tests`)

**Interfaces:**
- Consumes: `Receiver<SystemEvent>`, `BatteryInfo`, `WifiInfo`.
- Produces:
  - `build_ui(..., system_rx: async_channel::Receiver<SystemEvent>)`
  - `fn pill_system_visible(has_battery: bool, has_wifi: bool) -> bool`
  - `fn pill_clock_visible(has_battery: bool, has_wifi: bool) -> bool`
  - `fn battery_fill_fraction(percent: u8) -> f64`
  - `fn battery_tone(percent: u8, state: BatteryState) -> (f64, f64, f64)`

- [ ] **Step 1: Write failing UI tests**

```rust
#[test]
fn clock_and_cluster_are_mutually_exclusive() {
    assert!(pill_system_visible(true, true));
    assert!(!pill_clock_visible(true, true));
    assert!(pill_clock_visible(false, false));
    assert!(pill_system_visible(false, true));
}

#[test]
fn battery_fill_is_clamped() {
    assert_eq!(battery_fill_fraction(0), 0.0);
    assert_eq!(battery_fill_fraction(50), 0.5);
    assert_eq!(battery_fill_fraction(100), 1.0);
}

#[test]
fn low_battery_tone_wins_over_charging() {
    assert_eq!(battery_tone(9, BatteryState::Charging), (0.937, 0.267, 0.267));
    assert_eq!(battery_tone(20, BatteryState::Discharging), (0.961, 0.620, 0.043));
}
```

- [ ] **Step 2: Run the tests to confirm failure**

Run: `cargo test ui::tests::clock_and_cluster_are_mutually_exclusive`
Expected: FAIL because the helpers do not exist.

- [ ] **Step 3: Add the 34×16 host and CSS**

In `build_ui`, replace the direct `clock_label` append with a fixed `34×16` `Overlay` host: clock label child + `34×16` Cairo `DrawingArea` cluster overlay. Add CSS `.pill-system`, `.pill-system-hidden`, `.pill-clock`, `.pill-clock-hidden` with `opacity 180ms ease`. The host must be `can_target(false)` so pill clicks still pin/expand. Draw battery at x=0 (`16×10` + `2px` nub), Wi-Fi at x=22 (`12×12`); neutral connected Wi-Fi, dim disconnected arcs, blue connecting, amber limited + dot, gray off + slash; battery neutral/charging blue/amber/red with low/critical priority. No media green.

- [ ] **Step 4: Wire the system channel**

Pass `system_rx` from `main.rs` into `build_ui`. Consume it with `glib::spawn_future_local`; store the latest `BatteryInfo`/`WifiInfo`; on each event, update the drawing state and queue a redraw only when values change. Add `SystemGlyphAnim` display cells and `ensure_system_anim` with the existing `damp_toward` rates (`12 s⁻¹` fill/color, `18 s⁻¹` bolt/arcs); snap when there is no data. No tick loop after convergence.

- [ ] **Step 5: Verify geometry manually**

Run: `cargo run --release` (or the existing dev command). With media/timer active, confirm:
- collapsed stays `224` (single) / `288` (dual);
- title remains readable (~130/132);
- clock is replaced only when a source exists;
- cluster clicks still pin/expand;
- no repaint or title jitter on battery/Wi-Fi state changes.

- [ ] **Step 6: Verify compile and tests**

Run: `cargo check && cargo test`
Expected: PASS.

- [ ] **Step 7: Checkpoint (no commit)**

No commit; record the changed files.

---

### Task 5: Battery/Wi-Fi transient HUD

**Files:**
- Modify: `src/ui.rs`
- Modify: `src/style.css`
- Test: `src/ui.rs`

**Interfaces:**
- Consumes: previous/next `BatteryInfo`/`WifiInfo`.
- Produces:
  - `enum BatteryHud { Plugged, Unplugged, Low(u8), Critical(u8) }`
  - `enum WifiHud { Off, Connecting, Limited, Connected }`
  - `fn battery_hud_event(prev: Option<&BatteryInfo>, next: &BatteryInfo) -> Option<BatteryHud>`
  - `fn wifi_hud_event(prev: Option<&WifiInfo>, next: &WifiInfo) -> Option<WifiHud>`
  - `HudBarIcon::Battery { percent: u8 }`, `HudBarIcon::Wifi { state: WifiState }`

- [ ] **Step 1: Write failing HUD tests**

```rust
#[test]
fn battery_hud_fires_once_per_threshold() {
    let battery = |percent, state| BatteryInfo { present: true, percent, state, ..Default::default() };
    assert_eq!(battery_hud_event(Some(&battery(22, BatteryState::Discharging)), &battery(19, BatteryState::Discharging)), Some(BatteryHud::Low(19)));
    assert_eq!(battery_hud_event(Some(&battery(19, BatteryState::Discharging)), &battery(17, BatteryState::Discharging)), None);
    assert_eq!(battery_hud_event(Some(&battery(12, BatteryState::Discharging)), &battery(9, BatteryState::Discharging)), Some(BatteryHud::Critical(9)));
}

#[test]
fn wifi_hud_does_not_fire_on_every_strength_tick() {
    let wifi = |state, strength| WifiInfo { present: true, enabled: true, state, ssid: Some("Home".into()), strength: Some(strength), ipv4: None };
    assert_eq!(wifi_hud_event(Some(&wifi(WifiState::Connected, 80)), &wifi(WifiState::Connected, 70)), None);
    assert_eq!(wifi_hud_event(Some(&wifi(WifiState::Connected, 80)), &wifi(WifiState::Off, 0)), Some(WifiHud::Off));
}
```

- [ ] **Step 2: Run the tests to confirm failure**

Run: `cargo test ui::tests::battery_hud_fires_once_per_threshold`
Expected: FAIL.

- [ ] **Step 3: Implement the trigger helpers**

Fire plugged/unplugged on `Charging ↔ Discharging`, low on a downward 20% crossing, critical on a downward 10% crossing, once per discharge cycle (reset when charging/full). Fire Wi-Fi HUD on state transitions only, once per 60s for drop/reconnect; ignore strength-only changes.

- [ ] **Step 4: Extend the HUD renderer**

Add `HudBarIcon::Battery`/`Wifi`, draw the 18×18 icons in the existing vector style, use `hud_pct_label` for `18%`/`OFF`/`CONNECTING`/`NO INTERNET`, and the bar progress for battery percent or Wi-Fi strength. Reuse `hud_opacity` `18 s⁻¹`, `hud_display_progress` `20 s⁻¹`, `hud_display_color` `14 s⁻¹`, and `1500ms` dismiss. Fullscreen suppresses; never force-show.

- [ ] **Step 5: Verify manually**

Plug/unplug the charger; cross 20%/10%; turn Wi-Fi off/on. Confirm one HUD per event/threshold, 1500ms dismissal, and no HUD while fullscreen.

- [ ] **Step 6: Verify compile and tests**

Run: `cargo check && cargo test`
Expected: PASS.

- [ ] **Step 7: Checkpoint (no commit)**

No commit.

---

### Task 6: SNI tray host worker

**Files:**
- Create: `src/trayhost.rs`
- Modify: `src/main.rs` (`mod trayhost;`)
- Test: `src/trayhost.rs`

**Interfaces:**
- Consumes: session bus + `org.kde.StatusNotifierWatcher`.
- Produces:
  - `enum TrayIcon { Name(String), Pixmap { width: i32, height: i32, argb: Vec<u8> } }`
  - `struct TrayItem { key: String, id: String, title: String, status: String, icon: Option<TrayIcon>, item_is_menu: bool, icon_theme_path: Option<String> }`
  - `enum TrayEvent { Snapshot(Vec<TrayItem>) }`
  - `enum TrayCommand { Activate { key: String, x: i32, y: i32 } }`
  - `fn spawn_tray_host(enabled: bool) -> (async_channel::Receiver<TrayEvent>, async_channel::Sender<TrayCommand>)`
  - `fn split_item_key(raw: &str) -> (String, String)`
  - `fn is_own_item(own_pid: u32, item_owner_pid: Option<u32>, id: &str) -> bool`
  - `fn argb_to_rgba(argb: &[u8]) -> Vec<u8>`
  - `fn select_pixmap(pixmaps: &[(i32, i32, Vec<u8>)], max: i32) -> Option<(i32, i32, Vec<u8>)>`

- [ ] **Step 1: Write failing tray tests**

```rust
#[test]
fn splits_watcher_keys_with_or_without_paths() {
    assert_eq!(split_item_key(":1.72/StatusNotifierItem"), (":1.72".into(), "/StatusNotifierItem".into()));
    assert_eq!(split_item_key(":1.2"), (":1.2".into(), "/StatusNotifierItem".into()));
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
    let picks = vec![(16, 16, vec![0; 1024]), (32, 32, vec![0; 4096]), (64, 64, vec![0; 16384])];
    assert_eq!(select_pixmap(&picks, 36).unwrap().0, 32);
}
```

- [ ] **Step 2: Run the tests to confirm failure**

Run: `cargo test trayhost::tests::splits_watcher_keys`
Expected: FAIL.

- [ ] **Step 3: Implement the pure helpers and data model**

Use `split_once('/')`; default the path to `/StatusNotifierItem`. Convert ARGB32 network order to straight RGBA. Pick the largest pixmap `<= max` (36), fallback to the smallest larger source, then `None`. Keep watcher order; no sorting.

- [ ] **Step 4: Implement the watcher thread**

Request `org.kde.StatusNotifierHost-<pid>` with `do_not_queue=true` (unique-name fallback), call `RegisterStatusNotifierHost`, and keep the connection alive. Enumerate `RegisteredStatusNotifierItems`, read each item's `Id`, `Title`, `Status`, `IconName`, `IconPixmap`, `Menu`, `ItemIsMenu`, optional `IconThemePath`. Filter Notch by owner PID then Id. Add match rules for watcher `PropertiesChanged`, `NameOwnerChanged`, and item `NewIcon`/`NewTitle`/`NewStatus`/`NewToolTip`; debounce 50ms; send a full `Snapshot` on change. Keep the last snapshot for a 3s watcher restart grace; then clear. No periodic polling.

- [ ] **Step 5: Implement the command thread**

Share `Arc<Mutex<HashMap<String, (String, String)>>>` from the watcher. On `TrayCommand::Activate`, call `Activate(x, y)` with an ~800ms timeout. The MVP never calls `ContextMenu`; `ItemIsMenu=true` still uses `Activate`. On `enabled == false`, spawn no threads and return closed channels.

- [ ] **Step 6: Add an ignored integration test**

```rust
#[test]
#[ignore]
fn lists_current_tray_items() {
    let (rx, _tx) = spawn_tray_host(true);
    let snapshot = rx.recv_blocking().expect("snapshot");
    assert!(snapshot.iter().all(|item| item.id != "com.notch.linux"));
}
```

Run: `cargo test trayhost::tests::lists_current_tray_items -- --ignored`
Expected: PASS on this Cinnamon session; snapshot contains Blueman/Hex, not Notch.

- [ ] **Step 7: Verify compile and tests**

Run: `cargo check && cargo test`
Expected: PASS (the ignored test is skipped by default).

- [ ] **Step 8: Checkpoint (no commit)**

No commit.

---

### Task 7: Expanded header — system buttons + read-only tray strip

**Files:**
- Modify: `src/ui.rs`
- Modify: `src/style.css`
- Modify: `src/main.rs`
- Test: `src/ui.rs`

**Interfaces:**
- Consumes: `Receiver<TrayEvent>`, `TrayItem`, `TrayIcon`.
- Produces:
  - `fn tray_visible_policy(item_count: usize) -> (usize, usize)` — `(visible, overflow)`
  - `fn clipboard_header_budget() -> i32` — returns `364`
  - `struct ClipboardCardWidgets { card: gtk4::Box, fixed: gtk4::Fixed, empty_label: gtk4::Label, status: gtk4::Label, clear_btn: gtk4::Button, battery_btn: gtk4::Button, wifi_btn: gtk4::Button, hairline: gtk4::Box, tray_slot: gtk4::Box, overflow_btn: gtk4::Button }`
  - `fn sync_tray_strip(...)` and `fn texture_for_icon(...)` (UI-private)

- [ ] **Step 1: Write failing layout tests**

```rust
#[test]
fn tray_policy_keeps_three_or_uses_two_plus_overflow() {
    assert_eq!(tray_visible_policy(0), (0, 0));
    assert_eq!(tray_visible_policy(3), (3, 0));
    assert_eq!(tray_visible_policy(4), (2, 2));
    assert_eq!(tray_visible_policy(5), (2, 3));
}

#[test]
fn clipboard_header_budget_is_exact() {
    assert_eq!(clipboard_header_budget(), 364);
}
```

- [ ] **Step 2: Run the tests to confirm failure**

Run: `cargo test ui::tests::tray_policy_keeps_three`
Expected: FAIL.

- [ ] **Step 3: Implement the policy/budget helpers**

`visible = count.min(3)` when `count <= 3`; otherwise `visible = 2`, `overflow = count - 2`. Budget constants: `62 + 77 + 24 + 24 + 1 + 76 + 64 + 6*6 = 364`.

- [ ] **Step 4: Add the header slots**

Change `build_clipboard_card` to return `ClipboardCardWidgets`; insert battery `24×24`, Wi-Fi `24×24`, fixed `1px` hairline, fixed `76×24` tray slot, and keep `Clear` at `64px`. Add `.system-btn`, `.tray-slot`, `.tray-btn`, `.tray-overflow` CSS; transparent default, hover `rgba(255,255,255,.08)`, focus ring inset. The status flex stays `Copied!`/`Undo` only.

- [ ] **Step 5: Render the read-only tray strip**

Create 3 reusable tray buttons + one `+N` button inside the 76px slot. Consume `TrayEvent::Snapshot`; filter Notch defensively; apply `tray_visible_policy`; set each button's tooltip to `Title`/`Id`; resolve `IconName` via `IconTheme` or `IconPixmap` via `MemoryTexture` on the UI thread; apply optional `IconThemePath` via `IconTheme::add_search_path`; cache by `(key, icon_hash)`; fall back to a letter tile. Hide the hairline only via opacity; never change slot widths. No click handler yet; the `+N` popover is wired in Task 8.

- [ ] **Step 6: Verify manually**

Run the app; start/stop Blueman and Hex. Confirm icons appear/remove within ~2s, Notch is absent, `+N` uses the same 76px slot, and the header does not shift or clip. Check `CLIPBOARD` is full and `Clear` stays right-aligned.

- [ ] **Step 7: Verify compile and tests**

Run: `cargo check && cargo test`
Expected: PASS.

- [ ] **Step 8: Checkpoint (no commit)**

No commit.

---

### Task 8: Interactions — Activate, popovers, keyboard/focus, popdown lifecycle

**Files:**
- Modify: `src/ui.rs`
- Modify: `src/x11.rs`
- Modify: `src/style.css`
- Test: `src/ui.rs`, `src/x11.rs` (pure helper)

**Interfaces:**
- Consumes: `Sender<TrayCommand>`, `FullscreenMonitor`, `BatteryInfo`, `WifiInfo`.
- Produces:
  - `FullscreenMonitor::pointer_root() -> Option<(i32, i32)>`
  - `FullscreenMonitor::window_origin(xid: u32) -> Option<(i32, i32)>`
  - `fn resolve_activate_coords(pointer: (i32, i32), button_rect: (i32, i32, i32, i32)) -> (i32, i32)`
  - `fn popdown_all(popovers: &Rc<RefCell<Vec<Popover>>>)`
  - `popover_open: Rc<Cell<bool>>` guard used by the 420ms leave handler

- [ ] **Step 1: Write the failing coordinate test**

```rust
#[test]
fn keyboard_activation_uses_button_center_when_pointer_is_outside() {
    let rect = (100, 50, 24, 24);
    assert_eq!(resolve_activate_coords((500, 500), rect), (112, 62));
    assert_eq!(resolve_activate_coords((110, 60), rect), (110, 60));
}
```

- [ ] **Step 2: Run the test to confirm failure**

Run: `cargo test ui::tests::keyboard_activation_uses_button_center`
Expected: FAIL.

- [ ] **Step 3: Implement X11 coordinate helpers**

Add `pointer_root()` via `QueryPointer(self.root)` and `window_origin(xid)` via `translate_coordinates(xid, self.root, 0, 0)`. In `ui.rs`, compute the tray button's root rect from `compute_bounds(&window)` + `window_origin`; if the pointer is inside, use pointer coords, otherwise use the button center. Test the pure resolver.

- [ ] **Step 4: Wire tray Activate**

On tray button click, send `TrayCommand::Activate { key, x, y }` using the resolver. `is_interactive_descendant` must treat these `Button`s as interactive so the shell does not pin/collapse. The command thread performs `Activate` with an 800ms timeout; the GTK thread never blocks. Right-click is a no-op with a tooltip; never call `ContextMenu`.

- [ ] **Step 5: Add battery/Wi-Fi popovers**

Add `24×24` header buttons with tooltips. Build `Popover`s anchored above the trigger (`≤220px`, no arrow, top-right), with battery detail (`%`, state, time, health/cycles), Wi-Fi detail (SSID, signal, state, "Open Network Settings" with `nm-connection-editor` → `cinnamon-settings network` fallback), and the `+N` tray overflow grid (icons + names; selecting sends `Activate` and closes). Click-outside closes only the popover; it must not toggle pin/collapse. Opening one popdowns the other.

- [ ] **Step 6: Add the popdown lifecycle and leave guard**

Store open popovers in `Rc<RefCell<Vec<Popover>>>`. Call `popdown_all()` on every collapse start, fullscreen hide, pin/unpin transition, and `Esc`. While any popover is open, suppress the 420ms leave-collapse; on close, restore focus to the trigger and re-arm the leave timer only if the pointer is outside. `Esc` closes the popover first; a second `Esc` collapses.

- [ ] **Step 7: Add keyboard/focus behavior**

Natural tree order: battery → Wi-Fi → tray buttons/`+N` → Clear → clipboard rows. `Enter`/`Space` opens popovers or activates the focused tray item. `Tab` cycles inside an open popover and restores focus on close. Focus rings use `outline-offset: -2px`. No new digit shortcuts.

- [ ] **Step 8: Verify manually**

- Click every new control; shell never collapses/pins unexpectedly.
- Open a popover, move the pointer outside; shell stays; `Esc` closes and restores focus.
- Collapse/fullscreen while a popover is open; no floating surface.
- With 4+ tray items, open `+N`, select one; it activates and the popover closes.
- Keyboard-activate a tray icon with the mouse on another monitor; the app opens at the icon.
- Right-click a tray icon; no fake menu, tooltip points to Cinnamon.

- [ ] **Step 9: Verify compile and tests**

Run: `cargo check && cargo test`
Expected: PASS.

- [ ] **Step 10: Checkpoint (no commit)**

No commit.

---

### Task 9: Config, docs, performance, and final QA

**Files:**
- Modify: `src/state.rs`
- Modify: `src/main.rs`
- Modify: `src/ui.rs` (tray enabled wiring)
- Modify: `docs/PRODUCT_BRIEF.md`, `docs/UX_AUDIT.md`, `docs/MOTION_SPEC.md`
- Test: `src/state.rs`, `src/ui.rs`

**Interfaces:**
- Consumes: all prior tasks.
- Produces:
  - `PersistedState { mirror_tray: bool }` default `true`; `state.conf` key `mirror_tray=true|false`.
  - `spawn_tray_host(persisted.mirror_tray)`; false hides the strip and skips the worker.

- [ ] **Step 1: Write failing state tests**

```rust
#[test]
fn mirror_tray_defaults_on_and_round_trips() {
    let state = PersistedState::default();
    assert!(state.mirror_tray);
    let encoded = encode_state(&state);
    assert!(encoded.contains("mirror_tray=true"));
    let decoded = decode_state(&encoded);
    assert!(decoded.mirror_tray);
    let off = decode_state("mirror_tray=false\n");
    assert!(!off.mirror_tray);
}
```

- [ ] **Step 2: Run the test to confirm failure**

Run: `cargo test state::tests::mirror_tray_defaults_on`
Expected: FAIL.

- [ ] **Step 3: Implement the config and wiring**

Add `mirror_tray` to `PersistedState`, `Default`, `encode_state`, and `decode_state`; keep the existing header/version. Pass it to `spawn_tray_host`; when false, keep the fixed 76px slot quiet and do not start the tray thread. Battery/Wi-Fi remain on.

- [ ] **Step 4: Update the docs**

Update `PRODUCT_BRIEF.md` baseline (System & Tray row), `UX_AUDIT.md` interaction map/remaining gaps, and `MOTION_SPEC.md` Flow I with the implemented rates and FigCraft frame names. Note the clock tradeoff and `mirror_tray` escape hatch.

- [ ] **Step 5: Run the final verification**

Run:
```bash
cargo check
cargo test
python3 scripts/build_figcraft.py
figcraft-cli render --page "04 · Motion & Transition Storyboards" --out /tmp/notch-flow-i.png designs/notch.figcraft
```
Expected: all pass; render is visually correct; 0 missing instances.

- [ ] **Step 6: Manual acceptance checklist**

- `224/288×34` and `408×362` unchanged; title 130/132; no input-region change.
- Battery/Wi-Fi ≤1s; absent hardware hides; no clock flash on daemon restart.
- Tray set matches watcher minus Notch ≤2s; add/remove/update; `+N` at 4+; no ghosts.
- Left-click `Activate` including `ItemIsMenu=true`; right-click no-op; no shell collapse.
- Popovers popdown on collapse/fullscreen/pin; click-outside closes only the popover; `Esc` order correct.
- Flow E transients once per event/threshold; fullscreen wins.
- Cinnamon notifications/panel/Notch tray menu still work.
- `NOTCH_PERF=1` 60s idle: zero wakeups; no 60s poll.
- Reduced motion: instant glyph swaps, no scale/stagger.

- [ ] **Step 7: Final checkpoint (no commit)**

Run: `git status --short` and record the modified/created files. Do not commit.

---

## Self-Review

- **Spec coverage:** battery (§9.1) → Tasks 2/4/5; Wi-Fi (§9.2) → Tasks 3/4/5; tray host (§9.3) → Tasks 6/7/8; failure states (§9.4) → Tasks 2/3/6/8; motion (§11) → Tasks 1/4/5/7/8; architecture/files (§12) → all; config (§13) → Task 9; testing/acceptance (§14/§16) → all; FigCraft (§19) → Task 1/9.
- **Step scan:** each step names an exact file, signature, test, command, or visual acceptance. No "handle edge cases" steps.
- **Type consistency:** `SystemEvent`, `BatteryInfo`, `WifiInfo`, `TrayItem`, `TrayIcon`, `TrayCommand`, `resolve_activate_coords`, and `ClipboardCardWidgets` are defined once and reused with the same names.
- **Review Focus:** header budget (Task 7 Step 4 + tests), popover orphan (Task 8 Step 6 + manual), Wi-Fi disconnected (Task 3 Step 1 + Task 4), tray ownership/restart (Task 6 Steps 4/6), keyboard coords (Task 8 Steps 1/3).
- **Proportion:** tests and interfaces are explicit; long bodies are left to the implementer. No code transcript.
