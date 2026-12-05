# System Mirror — Battery, Wi-Fi & Tray Icons in Notch

> **Status:** Approved — 2026-12-05
> **Date:** 2026-12-05
> **Platform:** Linux X11 (Cinnamon 6.6.9), Rust + GTK4 4.12
> **Scope:** Option 1 — compact mirror; Cinnamon remains authoritative

---

## 1. Intent

The user's ambient system state lives in Cinnamon's bottom-right panel: battery, Wi-Fi, and tray icons. Checking it costs a pointer trip to the corner, especially from a maximized IDE or terminal. Notch already owns top-center ambient attention (media, timer, clock). This feature adds a **mirror** of that system state to Notch:

- Battery and Wi-Fi are glanceable in the collapsed pill.
- Tray icons (StatusNotifierItems) are visible and activatable in the expanded HUD.
- Cinnamon keeps its panel, its tray, its notification daemon, and its authority.
- "Notification" here means **tray icons**, never notification messages, history, badges, or actions.

This is visibility, not authority. Notch must never own `org.freedesktop.Notifications`, never own `org.kde.StatusNotifierWatcher`, and never require the user to remove a Cinnamon applet.

---

## 2. Decisions at a glance

| Decision | Choice |
| :--- | :--- |
| Scope | Option A: mirror only; Cinnamon stays untouched |
| "Notification" | SNI tray icons only; no message center |
| Collapsed layout | Fixed `34px` system cluster replaces the clock; `224×34` / `288×34` unchanged |
| Expanded layout | `408×362` unchanged; tray strip lives in the Clipboard header |
| Tray capacity | 3 visible; when a 4th arrives, 2 icons + `+N` in the same fixed slot |
| Header targets | `24×24` buttons, `16px` icons, 6px gaps |
| Battery/Wi-Fi detail | `24×24` header buttons open compact popovers |
| Tray click | Left-click `Activate`; right-click context menu deferred |
| Notification messages | Out of scope |
| New crates | None; reuse `dbus 0.9`, `gtk4`, `gdk4`, `x11rb` |
| Tray mirror config | `mirror_tray=true` default; `false` escape hatch in `state.conf` |
| Clock | Replaced when the system cluster has content; returns when no source exists |

---

## 3. Goals

1. **Glanceable:** battery fill/charging state and Wi-Fi connection state are readable in the collapsed pill without opening it.
2. **Live:** state changes appear within ~1s for battery/Wi-Fi and ~2s for tray add/remove/update.
3. **Actionable:** expanding and clicking a tray icon activates the owning app; battery/Wi-Fi show detail popovers.
4. **Lightweight:** event-driven D-Bus; zero idle polling/wakeups; no animation loops; `NOTCH_PERF=1` clean.
5. **Non-intrusive:** exact existing shell geometry; fullscreen auto-hide still wins; Cinnamon notifications and panel remain functional.
6. **Graceful:** absent UPower/NetworkManager/tray watcher or missing icons degrade quietly, with no dialogs.

## 4. Non-goals

- Notification messages, history, badges, Do Not Disturb, or becoming the notification daemon.
- Taking ownership of `org.freedesktop.Notifications` or `org.kde.StatusNotifierWatcher`.
- Removing, hiding, or reconfiguring Cinnamon panel applets.
- Wi-Fi/Bluetooth toggles, airplane mode, or network editing inside Notch.
- XEmbed legacy tray icons; GTK4 cannot host them cleanly.
- Right-click DBusMenu parity in the first release.
- Tray icon reordering, pinning, persistence, or launch-on-click beyond `Activate`.
- A dedicated system rail, HUD height change, or new Bento card.
- Wayland runtime work.

## 5. Anti-goals

- Notch becoming a second panel or a settings surface.
- Duplicating notification *content* or exposing private message text.
- A green battery glyph that reads as "media playing" (green is reserved for active media).
- Urgent battery/notification events breaking fullscreen auto-hide.
- Visible flashes when a daemon restarts.
- Header reflow or layout jitter when tray icons come and go.

---

## 6. Constraints

- Collapsed: `224×34` single, `288×34` dual, 14px horizontal padding, 8px gaps, 16px status morph, 54px timer badge.
- Expanded: `408×362` outer, `406×360` inner, 1px border, `16px 10px 8px 10px` body padding, content width `386px`.
- `src/ui.rs` is the single UI owner; workers must never touch GTK objects.
- No blocking D-Bus/CLI calls on the GTK main thread.
- CSS must use explicit animatable properties (`background-color`, `border-color`, `color`, `opacity`); no `transition: all`.
- Follow the existing diff-guard and zero-wakeup rules (`set_text_if_changed`, `set_visible_if_changed`, `ControlFlow::Break`).
- xapp-sn-watcher quirks (verified on this machine):
  - Host registration is a no-op; `IsStatusNotifierHostRegistered` reflects a GSettings flag, not a host count.
  - `StatusNotifierItemUnregistered` is not emitted.
  - `StatusNotifierItemRegistered` carries the service without the object path.
  - Therefore `RegisteredStatusNotifierItems` is the authoritative list; refresh it on `PropertiesChanged` and reconcile by diff.
- Cinnamon owns `org.freedesktop.Notifications`; Notch never calls or claims it.
- xapp-sn-watcher owns `org.kde.StatusNotifierWatcher`; Notch is a client host only.

---

## 7. Approaches considered

### Option 1 — Compact mirror (chosen)

Collapsed `224/288` with a fixed `34px` icon-only battery + Wi-Fi cluster in the clock slot. Expanded `408×362`; tray strip in the Clipboard header. No geometry change, all clipboard rows retained.

**Why chosen:** preserves the current silhouette and the "not a panel" guardrail; the header genuinely fits 3 tray icons; no FigCraft height or motion-spec churn. The cost is losing the redundant idle clock (already flagged as P2 in the UX audit) and 4px of title width.

### Option 2 — Keep the clock

Same as Option 1, but collapsed grows to `266×34` / `330×34` so the clock and cluster coexist. Rejected for the MVP: 42px wider pill and a more crowded header, for a clock Cinnamon already shows.

### Option 3 — Dedicated system rail

Expanded grows to `408×394` with a `386×24` SYSTEM rail (battery %, time, SSID, up to 5–6 tray icons). Clean and roomy, but adds 32px of height, changes the core spec, and reads closest to a second panel. Rejected unless tray counts regularly exceed 3.

### Rejected details

- `290/354` collapsed with a `"87%"` label: 24px wider than the icon-only cluster for redundant text.
- Shrinking Clipboard from `152` to `120` to fit a rail: loses a proven clipboard row.
- Putting tray icons in the collapsed pill: no room; would turn the notch into a status bar.
- Reusing the `Copied!` status label for system detail: collides with clipboard feedback.

---

## 8. Chosen layout

### 8.1 Collapsed pill — `224×34` / `288×34` unchanged

```
Single, no timer:
┌──────────────────────────────┐
│ ▮▮▮  Bohemian Rhapsody  🔋 ⌁ │   14px padding each side
└──────────────────────────────┘

Dual (media + timer):
┌──────────────────────────────────────┐
│ ▮▮▮  Bohemian Rhapsody  14:32  🔋 ⌁ │
└──────────────────────────────────────┘

Host slot (34×16), always present:
[ battery 16×10 + 2px nub ][ 4px ][ Wi-Fi 12 ][ clock if no system source ]
```

Exact width math:

- Single: inner `196 = 16 morph + 130 title + 34 host + 16 gaps (2×8)`; outer `224 = 196 + 28 padding`.
- Dual: inner `260 = 16 morph + 132 title + 54 timer badge + 34 host + 24 gaps (3×8)`; outer `288 = 260 + 28 padding`.
- Worst-case title is `130/132` (current `134/136`; -4px). Long titles still ellipsize.

The `34px` host is a cross-morph between the clock and the system cluster. It is **not** a click target; the whole pill keeps its current hover/click-to-pin behavior.

Cluster contents:

- Battery body `16×10` + `2px` nub, then `4px` gap, then Wi-Fi `12×12` = `34px`.
- Battery fill is neutral `#E5E7EB`; charging fill `#60A5FA` with an amber `#FCD34D` bolt; `≤20%` amber `#F59E0B`; `≤10%` red `#EF4444`; `0–1%` keeps a visible `2px` stub. Low/critical color wins over charging color, while the bolt still indicates charging. Shape and color both change; no pulse.
- Wi-Fi is three arcs. Connected (full internet) is neutral `#E5E7EB` (not media green); off (radio disabled) is `#9CA3AF` + slash; enabled-but-not-connected is dim gray arcs (alpha `0.18`, no slash, tooltip "Wi-Fi on · not connected"); connecting is dim blue arcs `#60A5FA`; limited/portal/no-internet is amber `#F59E0B` + a `2px` badge dot. Dim arcs mean the radio is on, not off.
- No system-cluster state uses the media-playing green `#34D399`. Green remains reserved for the Status Morph / Now Playing.
- If the host has no battery and no Wi-Fi source, the clock returns in the same slot. No width or title change.

### 8.2 Expanded HUD — `408×362` unchanged

```
408×362
┌ Media 196×176 ┐ 8 ┌ Pomodoro 182×176 ┐
│                │   │                  │
├ Clipboard card 386×152 ──────────────────────────────────┤
│ CLIPBOARD  …  [🔋][⌁] │ [▣][▣][+2]  [Clear]              │
│ clipboard rows unchanged (3 visible rows)                  │
└────────────────────────────────────────────────────────────┘
```

Clipboard header inner `364px`, height `24px`, 6px gaps:

| Slot | Width | Behavior |
| :--- | ---: | :--- |
| `CLIPBOARD` label | 62 | measured at 10px/0.06em; keep current styling; never ellipsized |
| status flex (`Copied!` / `Undo`) | 77 | remainder, min 64; clipboard feedback only |
| battery button | 24 | opens battery popover |
| Wi-Fi button | 24 | opens Wi-Fi popover |
| hairline | 1 | fixed slot; opacity-only when tray group is non-empty |
| tray slot | 76 | fixed `3×24 + 2×2`; overflow also `3×24 + 2×2` = 76 |
| `Clear` | 64 | measured with current `min-width:48` + padding + border; keep styling |

Math: `62 + 77 + 24 + 24 + 1 + 76 + 64 + 6×6 = 364`.

The label and `Clear` keep their current fonts/padding; their measured 62/64px are the budget inputs. The status flex absorbs font-metric differences (min 64px, still enough for `Copied!`/`Undo`). All seven fixed slots plus six 6px gaps leave no free space; `Clear` stays anchored at the right edge. If the measured label exceeds 62px, reduce the status flex only; never ellipsize `CLIPBOARD` or shrink `Clear` below its current style.

Tray strip details:

- `16×16` icon inside a `24×24` transparent button; `2px` gap; 3 visible max.
- When a 4th item arrives, show 2 icons + a `24×18` `+N` chip in the **same 76px slot**. `N` counts the hidden items. Clicking `+N` opens a compact popover list with icons + names.
- The 76px slot is fixed so icon count changes never reflow the header. When empty, the slot is quiet: no icons, no hairline, no placeholder. The blank space is deliberate anti-jitter; it sits between Wi-Fi and `Clear`.
- Hover `background-color: rgba(255,255,255,.08)`; press 90ms; no plate around each icon. Focus ring uses `outline-offset: -2px` so it fits inside the 24px header.
- Left-click always calls `Activate` in the MVP. If an item has `ItemIsMenu=true` and a valid `Menu` path, still use `Activate` until a DBusMenu renderer exists. Never call `ContextMenu` without a renderer. Right-click is a no-op with a tooltip pointing to the Cinnamon panel. No fake chevrons.
- Tooltip = SNI `Title` (fallback `Id`) + status. Notch's own item is filtered.

Battery/Wi-Fi header buttons:

- `24×24`, icon-only, transparent, tooltip on hover; 16px battery / 12px Wi-Fi glyph centered.
- Click opens a popover above the trigger (`≤220px`), not inline text. The `Copied!` label is never reused.
- Battery popover: `%`, charging/discharging/full, time remaining/to full, health/cycles when available.
- Wi-Fi popover: SSID, signal, state, and an "Open Network Settings" button. If `nm-connection-editor` is missing, fall back to `cinnamon-settings network`; if both are missing, omit the button.

---

## 9. Data sources & behavior

### 9.1 Battery

- Source: system bus `org.freedesktop.UPower` at `/org/freedesktop/UPower`; call `GetDisplayDevice`, then `GetAll("org.freedesktop.UPower.Device")` on the returned path.
- Properties: `Percentage` (d), `State` (u: 1/5 charging, 2 discharging, 4 full), `IsPresent`, `TimeToEmpty`, `TimeToFull`, `WarningLevel`, `EnergyRate`, `Capacity`.
- Round once (`f64.round() as u8`, clamp 0–100).
- Hide the battery glyph when `IsPresent=false`; never show `0%` for unknown.
- Watch `PropertiesChanged` and `NameOwnerChanged`; coalesce ~250ms. No periodic polling.
- On UPower restart, resync without flashing the clock. If the service is absent for >3s, hide the glyph; if it returns, restore without a clock flash.
- Fallback only if UPower is absent: `/sys/class/power_supply/BAT*/capacity,status`; trigger reads from `udevadm monitor --subsystem-match=power_supply` (same pattern as backlight), not 1s polling. Support both `charge_*` and `energy_*` schemes; map `"Not charging"` + AC to full/plugged.
- Numeric percentage appears only in the popover and transient HUD; the collapsed glyph conveys bands, not exact digits.
- Color priority: `≤10%` red > `≤20%` amber > charging blue > neutral. The bolt always indicates charging, including at low percentage.

### 9.2 Wi-Fi

- Source: system bus `org.freedesktop.NetworkManager` at `/org/freedesktop/NetworkManager`.
- Manager: `State`, `Connectivity`, `WirelessEnabled`, `WirelessHardwareEnabled`, `PrimaryConnection`; `GetDevices` filter `DeviceType==2`.
- Device: `State`, `Managed`, `Interface`, `Wireless.ActiveAccessPoint`.
- Access point: `Ssid` (`ay` → UTF-8), `Strength` (`y`), optionally `Ip4Config` for the popover.
- Watch `PropertiesChanged` and `NameOwnerChanged` on manager/device/AP; re-subscribe when `ActiveAccessPoint` changes; coalesce 100ms. No periodic polling.
- If NetworkManager is absent for >3s, hide the Wi-Fi glyph and clear stale SSID/signal; on return, resync without a clock flash.
- Hide the Wi-Fi glyph when no Wi-Fi hardware exists. Show off/slashed when `WirelessEnabled=false`. Show connecting/limited states.
- Strength hysteresis: 4-point band + 2 samples / 3s dwell. 3 bars enter ≥66, leave <62; 2 bars enter ≥33, leave <29. 49↔51 does not flicker.
- Colors: connected neutral `#E5E7EB`, connecting `#60A5FA`, limited/portal/no-internet amber `#F59E0B`, disconnected dim gray, off gray `#9CA3AF` + slash. No media green.
- State mapping:
  - `WirelessEnabled=false` → **Off**: gray arcs + slash; tooltip "Wi-Fi off".
  - `WirelessEnabled=true`, no active AP, NM `State` connecting/scanning → **Connecting**: dim blue arcs, no slash.
  - `WirelessEnabled=true`, no active AP, NM idle/disconnected → **Disconnected**: dim gray arcs (alpha `0.18`), no slash; tooltip "Wi-Fi on · not connected". This is never shown as off.
  - Active AP + `Connectivity=FULL` → **Connected**: neutral arcs, 1/2/3 active by strength.
  - Active AP + `Connectivity=LIMITED/PORTAL/NONE` → **Limited/No internet**: amber arcs + `2px` dot; tooltip distinguishes "No internet" vs "Sign-in required".
- No toggle. "Open Network Settings" is a link, not a state mutation.
- Wi-Fi absent + battery present: cluster shows battery only. Both absent: clock returns. A Wi-Fi-only desktop loses the clock by design (Option 1 tradeoff; see §20).

### 9.3 Tray host

- Watcher: session bus `org.kde.StatusNotifierWatcher`, path `/StatusNotifierWatcher`; fallback `org.x.StatusNotifierWatcher`.
- Register a per-PID host name (`org.kde.StatusNotifierHost-<pid>`, `DO_NOT_QUEUE`; unique-name fallback) and call `RegisterStatusNotifierHost`. This is spec-compliant even though xapp ignores it.
- Enumerate `RegisteredStatusNotifierItems` (`as`); split each entry at the first `/` into service + path.
- Per item `GetAll("org.kde.StatusNotifierItem")`: `Id`, `Title`, `Status`, `IconName`, `IconPixmap`, `ToolTip`, `Menu`, `ItemIsMenu`, optional `IconThemePath`.
- Filter Notch's own item by service prefix `org.kde.StatusNotifierItem-<pid>-` and `Id=="com.notch.linux"`.
- Treat `Menu=="/NO_DBUSMENU"` or `/` as no menu; drop items that fail introspection.
- Signals: watcher `PropertiesChanged` is the authoritative refresh trigger; per-item `NewIcon` / `NewTitle` / `NewStatus` / `NewToolTip` debounce 50ms and re-fetch; item owner changes force re-fetch. No periodic refresh; standard SNI items emit these signals.
- Watcher restart: keep the last snapshot for up to 3s, then reconcile against the new property list. If the list returns within 3s, no empty flash. An empty list after 3s clears the strip.
- Icons: `IconName` via GTK `IconTheme`; `IconPixmap` choose the largest source ≤36px for 2x, convert ARGB32 network order to straight RGBA, create `gdk::MemoryTexture` on the UI thread; cache by `(item_key, icon_hash)`. Support optional `IconThemePath` by adding a search path and removing it when the item goes away. Fallback: a legible letter/shape tile.
- Clicks: UI sends a command over `async_channel`; a command thread owns its own session connection and performs `Activate(x,y)` with an ~800ms timeout. Middle-click `SecondaryActivate` is deferred. GTK never blocks.
- MVP click policy: left-click always calls `Activate`, including `ItemIsMenu=true` items, because no DBusMenu renderer ships. **The MVP never invokes `ContextMenu` at all.** Right-click is a no-op with a tooltip pointing to the Cinnamon panel.
- Right-click DBusMenu is deferred. The three current items expose no usable `ContextMenu`, so no fake menu is shown.

### 9.4 Absent/failure states

| Condition | Behavior |
| :--- | :--- |
| No battery hardware | battery glyph hidden; Wi-Fi remains; clock returns only if no Wi-Fi |
| UPower absent/restarting | keep last known glyph for ≤3s; after that hide; resync on return; no clock flash |
| No Wi-Fi hardware | Wi-Fi hidden; battery remains; clock returns only if no battery |
| NetworkManager absent/restarting | keep last known state for ≤3s; after that clear SSID/signal; resync; no error dialog |
| Wi-Fi off | slashed gray glyph; popover explains |
| Watcher absent | tray slot quiet; retry on `NameOwnerChanged`; no error dialog |
| Watcher restart / empty list | keep icons ≤3s; then clear; no empty flash if it recovers in time |
| Item fails introspection | skip it; never show a ghost |
| Icon missing/unreadable | letter/shape fallback; keep the slot stable |
| Popover open, pointer leaves | suppress the 420ms collapse until the popover closes; re-arm on close |
| Popover open, then collapse/fullscreen | `popdown_all()` before the shell moves; no orphan surface |
| Fullscreen | existing auto-hide wins; popovers close; no urgent exception; state updates hidden, no replay |

---

## 10. Interaction

### 10.1 Collapsed

- The cluster is read-only. The pill's existing hover (220ms), click-to-pin, `Super+N`, `Esc`, and fullscreen behavior are unchanged.
- Battery/Wi-Fi state updates only the glyph; no layout or title reflow.
- The cluster fades with the rest of `pill_bar` during expansion (`1.0 → 0.0` over `p: 0 → 0.35`) and hides during transient HUD; it restores after dismissal.

### 10.2 Expanded

- Battery/Wi-Fi buttons open popovers; they must be registered as interactive so a click does not count as whitespace and toggle pin/collapse.
- Tray buttons are interactive; click sends `Activate`. The shell must not collapse or unpin on these clicks.
- The overflow popover lists all tray items with names; clicking one activates it.
- `Clear`/`Undo`/clipboard rows keep their existing behavior and feedback.

### 10.3 Popover lifecycle

- Popovers are UI-owned; `popdown_all()` runs on every collapse start, fullscreen hide, pin/unpin transition, `Esc`, and before opening another popover.
- Clicking outside closes the popover only; it does not toggle pin or collapse the shell. If the pointer is then outside the shell, re-arm the normal 420ms leave timer.
- While any popover is open, the 420ms leave-collapse is suppressed. Closing re-arms it only if the pointer is outside.
- `Esc` closes the popover first, restores focus to its trigger, and only a second `Esc` collapses the HUD.
- Popovers open above the trigger with a top-right anchor, `≤220px`, and flip below if there is no monitor space. They must never float after the shell has moved or hidden.
- Tray overflow popover: closes on selection, `Esc`, or click-outside; focus returns to `+N`.

### 10.4 Keyboard & accessibility

- Natural widget-tree order is the focus order: battery → Wi-Fi → tray icons/`+N` → Clear → clipboard rows. This is deterministic and testable; do not claim a different order that GTK does not implement.
- `Enter`/`Space` opens popovers or activates a tray item. Pointer clicks use the pointer root coordinates; **keyboard activation uses the tray button's center mapped to root coordinates**, so the app opens at the icon, not at a parked cursor on another monitor.
- Tray buttons have accessible labels (`Title` or `Id`); battery/Wi-Fi buttons have labels and tooltips.
- `1–9` remain clipboard shortcuts; they do not select tray icons.
- Popovers restore focus to their trigger on close and trap `Tab` while open.
- No icon-only control without a tooltip/accessible name.
- Header buttons use `outline-offset: -2px` so the focus ring is visible inside the 24px header.
- No system-cluster state uses media green; connected Wi-Fi is neutral.

---

## 11. Motion — Flow I (System Mirror)

Use existing tokens only: spring `280/26`; damp `12/14/16/18/20 s⁻¹` (`eps 0.005`, RGB `0.003`); CSS `150/180/220ms ease`; HUD `18 s⁻¹` + `1500ms` dismiss. No new damping tokens.

1. **Clock ↔ cluster handoff.** One persistent `34×16` host whose content crossfades at `18 s⁻¹` (~39ms to 50%, ~180ms to 96%); the host never changes size, so the pill width and title do not reflow. Reverse only when neither source exists. Snap when hidden and not springing. This is content crossfade inside one object, not a second shell/header object.
2. **Battery.** Fill width and RGB damp `12 s⁻¹`; bolt opacity `18 s⁻¹`; neutral fill (`#E5E7EB`), charging blue (`#60A5FA`) + amber bolt, `≤20%` amber, `≤10%` red, `2px` stub at `≤1%`. Hysteresis 1% (amber clears >21, red clears >11); low/critical color wins over charging. No pulse or blink.
3. **Wi-Fi.** Three arcs; inactive alpha `0.18`, active `1.0`, damp `18 s⁻¹`; RGB `12 s⁻¹`; off/limited opacity `20 s⁻¹`. Connected is neutral `#E5E7EB`, connecting `#60A5FA`, disconnected dim gray (alpha `0.18`, no slash), limited/no-internet amber + dot, off gray + slash. Hysteresis 4 points + 2 samples/3s. Connecting is static (no loop). Reconnect: slash `1→0` at `20 s⁻¹`, arcs `0.18→1` at `18 s⁻¹`.
4. **Transient HUD.** Extend Flow E with `BatteryLow{pct}` and `Wifi{Off|Connecting|Limited}`; numeric percentage only here. Reuse `18/20/14 s⁻¹` and `1500ms`. Re-arm low battery once per threshold per discharge cycle; Wi-Fi drop/reconnect once per 60s. Fullscreen suppresses; no force-show.
5. **Tray strip.** Fixed 76px slot; initial populate opacity `0→1` `180ms` with 20ms stagger (max 40ms); add `150ms` crossfade in place; remove `150ms` fade then later icons crossfade in place (no glide/reorder); `NewIcon` `120ms` in-place crossfade; `+N` opacity + `0.9→1` scale `180ms`; hover/press `150ms`/`90ms`; Activate mint flash `0.20` for `120ms`; slot width never animates. When the 4th item arrives, the third icon crossfades into `+N` in place; no width change.
6. **Popovers.** Anchor top-right above the trigger, `≤220px`, no arrow; flip below only when there is no monitor space. Open opacity `0→1` + scale `0.96→1` `180ms ease-out`; close `150ms ease-in`. Overflow grid max 4 columns. Enter/Space opens; Esc closes and restores focus; Tab cycles. Suppress the 420ms collapse while open; `popdown_all()` on collapse/fullscreen/pin changes.
7. **Coupling.** Cluster lives in `pill_bar` and fades with the pill cross-morph. While `hud_active`, cluster/clock opacity 0; restore after dismiss. Fullscreen slides normally; hidden-state updates do not replay on return.
8. **Reduced motion / CPU.** `gtk-enable-animations=false` → 0ms fades, no scale/stagger, instant glyph swaps, HUD static `1500ms`. Event-driven one-shot ticks only; no polling ticker; cached glyph surfaces; diff-guarded labels/CSS.

---

## 12. Architecture & files

### New

- `src/system.rs`
  - `BatteryState`, `BatteryInfo`, `WifiState`, `WifiInfo`, `SystemEvent`.
  - `spawn_system_watchers() -> async_channel::Receiver<SystemEvent>`.
  - One thread per subsystem, each with `dbus::blocking::Connection::new_system()`; initial snapshot, then a blocking `process` wait driven by match rules (no short polling timeout), with coalesced re-read on events. No GTK calls, no periodic polling, no UI-to-worker refresh channel.
  - Pure helpers for parsing/clamping/hysteresis/formatting so they are unit-testable.
- `src/trayhost.rs`
  - `TrayIcon` (`Name(String)` / `Pixmap { width, height, argb: Vec<u8> }`), `TrayItem`, `TrayEvent`, `TrayCommand`.
  - `spawn_tray_host() -> (Receiver<TrayEvent>, Sender<TrayCommand>)`.
  - Watcher/host connection thread; command thread for `Activate` with timeout.
  - Pure helpers for key splitting, own-item filtering, ARGB→RGBA conversion, icon selection.

### Modified

- `src/ui.rs`
  - `pill_system` host in `pill_bar` before the clock slot; clock/cluster crossfade.
  - Clipboard header: battery/Wi-Fi buttons, fixed hairline, fixed 76px tray slot, overflow chip.
  - Popovers and tray button rendering; `is_interactive_descendant` recognizes new `Button`s.
  - `popdown_all()` on collapse/fullscreen/pin changes; `popover_open` guard for the 420ms leave timer.
  - Consume `SystemEvent`/`TrayEvent` via `glib::spawn_future_local`; diff-guard labels/visibility/CSS.
  - Keep exact `EXPANDED_HEIGHT`, `COLLAPSED_WIDTH`, `COLLAPSED_DUAL_WIDTH`.
- `src/x11.rs`: `pointer_root()` for pointer clicks and `button_center_root()` for keyboard activation.
- `src/main.rs`: `mod system; mod trayhost;`; create channels; pass receivers/senders into `ui::build_ui`.
- `src/state.rs`: `mirror_tray` bool (default `true`), encode/decode; no state version bump required.
- `src/style.css`: `.pill-system`, `.system-btn`, `.tray-slot`, `.tray-btn`, `.tray-overflow`, `.system-popover`, `.tray-popover`; explicit properties only; `outline-offset: -2px` on header buttons.
- `Cargo.toml`: **no changes.**
- `scripts/build_figcraft.py` + `designs/notch.figcraft`: Page 1 components and Page 4 Flow I; 0 orphans.
- `docs/MOTION_SPEC.md`, `docs/PRODUCT_BRIEF.md`, `docs/UX_AUDIT.md`: sync after implementation slices.

### Data flow

```
UPower/NM threads ──SystemEvent──▶ async_channel ──▶ UI (glib future) ──▶ pill/header diff
xapp watcher/items ──TrayEvent───▶ async_channel ──▶ UI (glib future) ──▶ tray buttons
UI click ──TrayCommand──▶ command thread ──▶ Activate on session bus
```

---

## 13. Persistence & configuration

- `~/.config/notch/state.conf` gains `mirror_tray=true|false` (default `true`).
- Setting `mirror_tray=false` hides the tray strip and stops the tray host thread; battery/Wi-Fi remain.
- No notification state, no tray ordering, no icon cache persistence, no read/unread tracking.
- Existing keys (`auto_transition`, `focus_minutes`, `break_minutes`, `hover_expand`, `monitor`, `pinned`) are unchanged.

---

## 14. Testing

### Unit tests

- Battery percentage clamp/round; state mapping (charging/discharging/full/unknown); time formatting; threshold hysteresis.
- Wi-Fi state mapping (off / connecting / disconnected / connected / limited-no-internet); SSID byte decoding; signal hysteresis (49↔51 stays stable; 66/62 and 33/29 boundaries).
- Watcher key split (`:1.72/StatusNotifierItem`, well-known + path); own-item filter by PID/Id; `Menu` sentinel handling.
- ARGB→RGBA pixel conversion; icon source selection (largest ≤36, fallback).
- Clock/cluster presence decision; header width budget with measured `CLIPBOARD` and `Clear` widths.
- Overflow policy: 0/1/2/3 items = no chip; 4+ = 2 icons + `+N`; slot stays 76px.

### Manual verification

- Plug/unplug charger; verify glyph, bolt, popover, and one transient per event.
- Low/critical battery thresholds; verify one HUD per threshold per discharge cycle, and low/critical color wins while charging.
- Wi-Fi off/on/connecting/disconnected/limited/no-internet; verify dim arcs are not a slash, connected is neutral, hysteresis holds, and transients fire.
- Start/stop Blueman and Hex; verify tray add/remove/update, Notch filtered, no ghosts.
- Overflow with >3 items (extra SNI app or a temporary test service); verify `+N`, no width change, popover, Activate.
- Render the 364px header and measure: full `CLIPBOARD`, `Clear` right edge, `+N` visible, no shift when hairline/tray appear or disappear.
- Click every new control; shell must not collapse/unpin.
- Popover open + pointer leave; shell stays expanded until close; Esc restores focus. Collapse/fullscreen while open must pop it down, never leave it floating.
- Keyboard-activate a tray icon with the mouse parked on another monitor; the app must open at the icon, not the cursor.
- `ItemIsMenu=true` item: left-click still calls `Activate` and does not dead-click.
- Fullscreen video; HUD stays hidden, state updates silently, no orphan popover.
- UPower/NM/watcher restart; 3s grace, then clear; no clock flash, no stale "5%"/"connected" forever.
- `cargo check && cargo test`; `NOTCH_PERF=1` 60s idle shows zero wakeups (no 60s poll).
- Cinnamon notifications still toast; Cinnamon tray icons still present.
- No system-cluster state uses media green `#34D399`.

---

## 15. Slices

1. **Battery + Wi-Fi ambient** — `src/system.rs`, collapsed cluster, clock handoff, Flow E battery/Wi-Fi transients. Demo: unplug → bolt clears + HUD; Wi-Fi off → slash + HUD.
2. **Read-only tray mirror** — `src/trayhost.rs`, fixed header slot, icons, tooltips, overflow, own-item filter, watcher reconciliation. Demo: start/stop Blueman/Hex; icons appear/vanish; Notch excluded.
3. **Interactions** — tray `Activate`, battery/Wi-Fi popovers, keyboard/focus, `mirror_tray` config. Demo: click Hex → window raises; click battery → detail popover.
4. **Motion/FigCraft/docs + QA** — Flow I storyboards, FigCraft sync, `MOTION_SPEC.md`, perf/fullscreen/restart checks, docs update.

Right-click DBusMenu is a later, separately approved slice.

---

## 16. Acceptance criteria

1. Collapsed stays `224×34` single / `288×34` dual; expanded stays `408×362`; title worst-case `130/132`; no input-region change.
2. Battery and Wi-Fi update within ~1s, event-driven, with no idle polling/wakeups; absent sources hide their glyph without panic or clock flash.
3. Tray set equals `RegisteredStatusNotifierItems` minus Notch within ~2s; add/remove/update/overflow work; no ghosts after watcher/item restart.
4. Tray left-click always invokes `Activate` in the MVP, including `ItemIsMenu=true` items, without blocking GTK; `ContextMenu` is never called without a renderer; right-click is a harmless no-op with a tooltip.
5. Battery/Wi-Fi header buttons open popovers; the `Copied!` status label remains clipboard-only; popovers suppress collapse while open and restore focus.
6. `popdown_all()` runs on every collapse/fullscreen/pin change; no popover survives the shell; click-outside closes only the popover.
7. New controls are interactive; clicking them never collapses/unpins the shell; `Esc` closes the popover first, then collapses.
8. Flow E transients fire once per event/threshold; fullscreen auto-hide is never overridden.
9. Cinnamon notifications, panel tray, and Notch's own tray menu remain functional; Notch never owns `org.freedesktop.Notifications` or `org.kde.StatusNotifierWatcher`.
10. `cargo check && cargo test` pass; `NOTCH_PERF=1` idle is clean; reduced-motion mode is instant.
11. The 364px header renders with full `CLIPBOARD`, `Clear` at the right edge, `+N` visible at 4+ items, and no shift when hairline/tray appear/disappear.
12. No system-cluster state uses media green `#34D399`.
13. FigCraft Page 1 components and Page 4 Flow I are synced with 0 orphans; `MOTION_SPEC.md` matches implemented tokens.

---

## 17. Risks

| Risk | Impact | Mitigation |
| :--- | :--- | :--- |
| xapp watcher quirks | Stale/missing tray icons | Treat property list as truth; diff + owner change; 3s restart grace; re-register on change |
| Icon quality/alpha | Ugly or invisible tray icons | IconName via theme; ARGB→RGBA with largest source; letter fallback; cache |
| Header budget overflow | `CLIPBOARD`/`Clear` clip or shift | Measured 62px label + 64px Clear; fixed 76px tray slot; status flex absorbs; render/measure acceptance |
| Header density | Clipboard header feels crowded | 24px targets, 6px gaps, 3-icon cap, +N replaces third; no labels; visual QA |
| Clock loss | User misses the clock | User approved Option 1; Cinnamon keeps its clock; optional `266/330` later |
| Duplicate tray | Confusion with Cinnamon | Read-only mirror at first; tooltip "Managed in Cinnamon"; `mirror_tray=false` |
| Popover orphaning | Floating popover after collapse/fullscreen | `popdown_all()` on every shell transition; acceptance test |
| Popover vs hover leave | Popover closes while reading | Suppress 420ms leave while open; re-arm on close if outside |
| Keyboard Activate coords | App opens at parked cursor | Keyboard path uses button center mapped to root; pointer path uses click coords |
| D-Bus restart | Ghost state / stale 5% | 3s grace, then clear; resync on owner change; no errors |
| Right-click expectation | Icons feel half-working | Tooltip/README note; ship Activate first; DBusMenu as later slice |

---

## 18. Out of scope / deferred

- Notification messages, history, badges, DND, actions.
- Notification daemon ownership or replacement.
- DBusMenu right-click menus (deferred, separate approval).
- XEmbed legacy tray icons.
- Wi-Fi/Bluetooth toggles, airplane mode, network editing.
- Tray ordering, pinning, persistence, custom icons.
- A dedicated system rail / `408×394` layout.
- Cinnamon panel applet removal or configuration.
- Wayland runtime work.
- New dependencies.

---

## 19. FigCraft & docs sync

- Page 1 Foundation components:
  - `Battery Glyph` set: Discharging / Charging / Full / 20% / 10% / Critical
  - `Wi-Fi Glyph` set: 3 / 2 / 1 / Connecting / Disconnected / Limited-NoInternet / Off
  - `System Cluster`, `System Host / Clock`
  - `Tray Button` set: Default / Hover / Press / Active
  - `Tray Overflow +N` (`24×18`)
  - `System Detail Popover` (Battery | Wi-Fi)
  - `Clipboard Header` row with widths `62/77/24/24/1/76/64` and `6px` gaps
  - Extend `System HUD Bar` modes with battery/Wi-Fi
- Page 4 storyboards:
  - `Flow I · 1. Collapsed Clock→Cluster`
  - `2. Battery Charging`
  - `3. Battery Thresholds`
  - `4. Wi-Fi Strength & Hysteresis`
  - `5. Wi-Fi Off/Connecting/Limited`
  - `6. Low Battery / Wi-Fi Transient`
  - `7. Tray Populate / NewIcon`
  - `8. Tray Add/Remove/Overflow`
  - `9. Tray Hover/Press/Activate`
  - `10. Popovers & Keyboard`
  - `11. Expand / Fullscreen Coupling`
- All instances from Page 1 components; 0 orphans.
- Run `python3 scripts/build_figcraft.py`; verify with `figcraft-cli render` to `/tmp`.
- Update `docs/MOTION_SPEC.md` Flow I table and `docs/PRODUCT_BRIEF.md` / `docs/UX_AUDIT.md` baseline after the slices land.

---

## 20. Open questions

None blocking. The user already chose Option 1 and tray icons (not notification messages). Defaults chosen here:

- Clock is replaced when the cluster has content. **Explicit Option 1 tradeoff:** a Wi-Fi-only desktop (no battery) loses the clock; the user approved the clock replacement. If that becomes a problem, a future `pill_clock=always` option can restore the `266/330` layout.
- Tray mirror defaults on; `mirror_tray=false` disables it.
- Battery glyph is neutral, not green; green remains reserved for media. Connected Wi-Fi is neutral too.
- Right-click menus are deferred; left-click `Activate` ships first. `ItemIsMenu=true` items fall back to `Activate` until a DBusMenu renderer exists.
