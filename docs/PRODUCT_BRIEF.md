# Product Brief — Notch (Linux X11)

> **Version:** `v0.5.0` (`408×382` Single Bento HUD + Top Bar + Dropzone Shelf)  
> **Platform:** Linux X11 (Ubuntu / Linux Mint / XFCE / Cinnamon / X11 WMs) · Rust + GTK4

---

## 1. Problem & Value
Linux desktop power users interrupt their workflow constantly for tiny tasks: checking a focus timer, pausing/seeking media, grabbing a recent clipboard snippet, holding a file across workspaces, or tweaking volume/brightness.

**Notch** places a single, top-center ambient pill (`224×34` / `288×34`) that expands into a compact Bento HUD (`408×382`) for **1–2 click actions** without leaving the current window, and auto-hides during fullscreen apps.

---

## 2. Target User
- Linux X11 power users and developers who want macOS Dynamic Island–style ambient awareness and quick micro-utilities without dedicating permanent panel space or running heavy background apps.

---

## 3. Product Guardrails
- **In Scope:** Glanceable collapsed pill, 1–2 click expanded Bento actions, keyboard shortcuts (`Super+N`, `Esc`, `Space`, `1`–`9`), fullscreen auto-hide, zero polling on system watchers.
- **Non-Goals:** Multi-page navigation, AI chat, full desktop panel/settings replacement, `org.freedesktop.Notifications` daemon, or multi-step forms.

---

## 4. What's in `v0.5.0` (Current Release)
| Surface | Capabilities | Source |
| :--- | :--- | :--- |
| **Collapsed Pill** | Quiet-cluster clock, active Pomodoro badge, MPRIS2 track status, transient Volume/Brightness/Mic/Caps Lock OSDs, imminent `<15m` calendar glance, drag-over dropzone aura | [src/ui.rs](file:///home/ghifari/notch-linux/src/ui.rs), [src/hud.rs](file:///home/ghifari/notch-linux/src/hud.rs), [src/calendar.rs](file:///home/ghifari/notch-linux/src/calendar.rs) |
| **Top Bar (`386×32`)** | Left: Pin (`Super+N`), Caffeine Keep-Awake (`org.freedesktop.ScreenSaver`), Upcoming `.ics` Calendar. Right: Quick Controls (Volume/Brightness sliders + Audio Output switcher), Battery, Wi-Fi, Bluetooth (`org.bluez`), `1px` hairline, SNI Tray strip | [src/ui.rs](file:///home/ghifari/notch-linux/src/ui.rs), [src/system.rs](file:///home/ghifari/notch-linux/src/system.rs), [src/trayhost.rs](file:///home/ghifari/notch-linux/src/trayhost.rs) |
| **Media Card (`196×176`)** | MPRIS2 metadata, cached album art (`Arc::ptr_eq`), multi-player switcher, Prev/PlayPause/Next, concentric seek scrubber | [src/media.rs](file:///home/ghifari/notch-linux/src/media.rs) |
| **Pomodoro Card (`182×176`)** | Focus/Break modes (configurable defaults), `-1m / +1m` live adjustment, `Auto` transition toggle, 4-dot session counter, D-Bus notifications | [src/timer.rs](file:///home/ghifari/notch-linux/src/timer.rs) |
| **Clipboard & Shelf (`386×152`)** | `Clipboard \| Shelf` toggle: `XFixes` 10-item history (5 pinned, `1–9` quick copy, `Clear` + 4s `Undo`) and session-only Dropzone File Shelf (drag files onto Notch, drag rows out to any app, copy path) | [src/clipboard.rs](file:///home/ghifari/notch-linux/src/clipboard.rs), [src/shelf.rs](file:///home/ghifari/notch-linux/src/shelf.rs) |
| **Tray & Packaging** | `Show / Hide Notch`, `Hover to Expand`, `Start on Login` (`notch.desktop`), `Switch Monitor`, `Clear Clipboard`, `Quit`; `.deb` + `.tar.gz` release script | [src/tray.rs](file:///home/ghifari/notch-linux/src/tray.rs), [src/state.rs](file:///home/ghifari/notch-linux/src/state.rs), [scripts/package_release.sh](file:///home/ghifari/notch-linux/scripts/package_release.sh) |

---

## 5. Exact Expanded Box Math (`408×382` outer)
- **Outer shell:** `408×382` (`1px` `.notch-shell` border → `406×380` inner).
- **Vertical:** `4px` top + `32px` Top Bar + `2px` gap + `336px` Bento (`176 + 8 + 152`) + `6px` bottom = `380px`.
- **Horizontal (`10px` side padding → `386px`):** `196×176` Media + `8px` gap + `182×176` Pomodoro; `386×152` Clipboard/Shelf below.

---

## 6. Success Criteria
1. Common actions (pause media, copy snippet, start timer, hold/drop file) take **≤ 2 seconds**.
2. Zero focus stealing on hover, reliable fullscreen auto-hide, smooth spring morphs (`NOTCH_PERF=1` verified).
3. All visual/UI changes are designed in [scripts/build_figcraft.py](file:///home/ghifari/notch-linux/scripts/build_figcraft.py) → [designs/notch.figcraft](file:///home/ghifari/notch-linux/designs/notch.figcraft) before editing `src/`.
