# Wayland (`gtk4-layer-shell`) Feasibility Spike — Notch

> **Status:** Docs-only architectural evaluation (Slice 3)  
> **Scope:** Evaluates migrating Notch's X11 runtime ([src/x11.rs](file:///home/ghifari/notch-linux/src/x11.rs), [src/ui.rs](file:///home/ghifari/notch-linux/src/ui.rs), [src/hud.rs](file:///home/ghifari/notch-linux/src/hud.rs)) to Wayland via `gtk4-layer-shell` without modifying `Cargo.toml` or runtime dependencies.

---

## 1. Executive Decision: **No-Go for v0.2 Runtime · Conditional Go for v0.3+ (wlroots / KDE only)**

- **Immediate decision (Slice 3):** **No-Go** on adding `gtk4-layer-shell` or runtime Wayland branching right now. Notch's core value relies on ambient background listeners (unfocused clipboard history, global hotkey, fullscreen auto-hide, Caps Lock HUD) that lack universal Wayland protocol support—especially on GNOME Mutter (Ubuntu / Linux Mint Cinnamon-adjacent desktops), which is Notch's primary X11 target audience.
- **Future milestone recommendation (v0.3+):** **Conditional Go** scoped strictly to **`wlroots` compositors (Sway, Hyprland, River, Wayfire, Labwc) and KDE Plasma (KWin)**, where `zwlr-layer-shell-v1`, `zwlr-data-control-manager-v1`, and `zwlr-foreign-toplevel-manager-v1` are available. **GNOME Wayland (Mutter)** should remain **explicitly unsupported** unless Mutter adopts `ext-layer-shell` / `ext-data-control` parity.

---

## 2. Evaluation of `gtk4-layer-shell` (`Layer::Overlay`, `Edge::Top`)

| Requirement | Current X11 Implementation | Wayland (`gtk4-layer-shell`) Assessment | Parity |
| :--- | :--- | :--- | :--- |
| **Top-center shell placement** | `X11Surface` in `connect_realize` / `connect_map` sets `override_redirect = 1`, `StackMode::ABOVE`, `x = mon.x + (mon.width - width) / 2`, `y = mon.y`, plus 500ms `FullscreenMonitor::ensure_top_center` drift guard ([src/x11.rs](file:///home/ghifari/notch-linux/src/x11.rs), [src/ui.rs](file:///home/ghifari/notch-linux/src/ui.rs)) | `gtk4_layer_shell::Layer::Overlay`, `set_anchor(Edge::Top, true)`, `set_exclusive_zone(-1)`, `set_monitor(&gdk_mon)`. Compositor natively anchors top-center without `override_redirect` or position polling. | **Better on wlroots/KDE; unsupported on GNOME Mutter** (`zwlr-layer-shell-v1` missing) |
| **Click-through outside capsule** | `surface.set_input_region(&Region)` via `update_input_region` / `clear_input_region` ([src/ui.rs](file:///home/ghifari/notch-linux/src/ui.rs)) | `gdk::Surface::set_input_region` works on Wayland layer surfaces so collapsed `224×34`/`288×34` never blocks window titlebars outside the capsule. | **Full parity** |
| **Keyboard focus on Pin / `Super+N`** | `FullscreenMonitor::focus_window` + `restore_input_focus` (`SetInputFocus`) ([src/x11.rs](file:///home/ghifari/notch-linux/src/x11.rs)) | `set_keyboard_mode(KeyboardMode::None)` when collapsed/hover-preview, switching to `KeyboardMode::OnDemand` (or `Exclusive` while `Esc`/`1`–`9` active) when expanded & pinned. Compositor restores focus automatically when `KeyboardMode::None` is restored. | **Cleaner than X11** |

---

## 3. X11-Coupled Blockers Across `src/`

### 3.1 `override_redirect` & `X11Surface` Downcasts ([src/ui.rs](file:///home/ghifari/notch-linux/src/ui.rs), [src/x11.rs](file:///home/ghifari/notch-linux/src/x11.rs))
- **Current coupling:** `src/ui.rs` imports `gdk4_x11::{X11Display, X11Surface}` and guards startup/map/hotkey positioning on `surface.downcast::<X11Surface>()`. On Wayland, that downcast fails silently and the shell is treated as a regular floating window by the compositor.
- **Migration path:** Introduce a small `WindowBackend` abstraction (`X11` vs `LayerShell`) behind display-type detection (`gdk::Display::is::<X11Display>()`), only mapping `gtk4-layer-shell` calls when running on Wayland.

### 3.2 Global Shortcut (`Super+N` / `Ctrl+Alt+N` via `GrabKey`) ([src/x11.rs](file:///home/ghifari/notch-linux/src/x11.rs))
- **Current coupling:** `run_hotkey_loop` / `try_grab_combo` opens an X11 connection and calls `conn.grab_key(...)` on the root window for `ModMask::M4` (`Super+N`) or `ModMask::CONTROL | ModMask::M1` (`Ctrl+Alt+N`).
- **Wayland blocker:** Wayland's security model prohibits arbitrary client key grabs (`GrabKey` does not exist).
- **Migration path:** Support `org.freedesktop.portal.GlobalShortcuts` (XDG Desktop Portal, requires compositor/portal backend support) and/or expose a lightweight single-instance D-Bus action (`org.notch.App.Toggle` or `gapplication` action) so users can bind `Super+N` in Sway/Hyprland/KDE settings.

### 3.3 Fullscreen Auto-Hide (`_NET_ACTIVE_WINDOW` + `_NET_WM_STATE_FULLSCREEN`) ([src/x11.rs](file:///home/ghifari/notch-linux/src/x11.rs), [src/ui.rs](file:///home/ghifari/notch-linux/src/ui.rs))
- **Current coupling:** `FullscreenMonitor::is_active_window_fullscreen` polls `_NET_ACTIVE_WINDOW` every 500ms, inspects `_NET_WM_STATE` for `_NET_WM_STATE_FULLSCREEN`, and checks `rects_intersect` against Notch's `MonitorRect`.
- **Wayland blocker:** Core Wayland provides zero visibility into other clients' window states or coordinates—and `Layer::Overlay` renders *above* fullscreen windows by default, so missing detection would cover fullscreen video/games.
- **Migration path:** Listen to `zwlr_foreign_toplevel_manager_v1` (wlroots) or `org.kde.KWin` / compositor IPC for fullscreen state per output, falling back to `Layer::Top` or manual tray toggle if unsupported.

### 3.4 Background Clipboard Monitoring (`gdk::Clipboard` vs `zwlr-data-control-manager-v1`) ([src/ui.rs](file:///home/ghifari/notch-linux/src/ui.rs))
- **Current coupling:** `clipboard.connect_changed` + `cb.read_text_future()` in `src/ui.rs` relies on `gdk::Clipboard` (`WidgetExt::display(&window).clipboard()`). On X11, GDK receives global selection notifications via `XFixes` even while Notch has no keyboard focus.
- **Wayland blocker:** Core `wl_data_device` restricts clipboard selection events to the surface holding **keyboard focus**. Whenever Notch is collapsed or in hover preview, copies made in terminals, browsers, or IDEs will never reach `gdk::Clipboard::connect_changed`.
- **Migration path:** Implement a Wayland background watcher speaking `zwlr_data_control_manager_v1` (or `ext-data-control-v1`), available on wlroots and KDE Plasma (Wayland) 6+, **not** available on stock GNOME Mutter.

### 3.5 Caps Lock Transient HUD (`XKB STATE_NOTIFY`) ([src/hud.rs](file:///home/ghifari/notch-linux/src/hud.rs))
- **Current coupling:** `watch_capslock` opens an `x11rb` XKB connection (`xkb_select_events` with `StatePart::MODIFIER_LOCK`) and reacts to `Event::XkbStateNotify` (`ModMask::LOCK`).
- **Wayland blocker:** Wayland only delivers keyboard modifier state to the focused surface.
- **Migration path:** Replace with a sysfs LED watcher (`udevadm monitor --udev --subsystem-match=leds` reading `/sys/class/leds/input*::capslock/brightness`), matching the zero-poll pattern already used for `/sys/class/backlight` in `src/hud.rs`.

---

## 4. Portable Subsystems (Zero Wayland Blockers)

- **Media (`src/media.rs`):** D-Bus MPRIS2 (`org.mpris.MediaPlayer2.*`), background album art fetching, and `Arc<Vec<u8>>` texture caching are display-server agnostic.
- **Audio & Backlight (`src/hud.rs`):** `pactl subscribe` + `wpctl` (`@DEFAULT_AUDIO_SINK@` / `@DEFAULT_AUDIO_SOURCE@`) and `udevadm monitor` + `/sys/class/backlight` work identically on Wayland.
- **Timer, Persistence, Tray, Perf (`src/timer.rs`, `src/state.rs`, `src/tray.rs`, `src/perf.rs`):** Pure Rust / D-Bus `ksni` StatusNotifierItem (requires `AppIndicator` extension on GNOME, native on KDE/Waybar).

---

## 5. Summary Recommendation

1. **Keep `Cargo.toml` clean in v0.2 / Slice 3:** Do not add `gtk4-layer-shell` or Wayland protocol crates yet.
2. **If prioritized for v0.3+:** Target **`wlroots` + KDE Plasma** first (`zwlr-layer-shell-v1` + `zwlr-data-control-manager-v1` + `zwlr-foreign-toplevel-manager-v1` + `xdg-desktop-portal` GlobalShortcuts / D-Bus toggle + sysfs Caps Lock LEDs) behind a clean platform module (`src/platform/`), keeping X11 as first-class and explicitly documenting GNOME Wayland as unsupported until upstream protocol parity exists.
