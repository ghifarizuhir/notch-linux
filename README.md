# Notch (Linux X11)

Lightweight Dynamic Island / Bento HUD ambient micro-utility for Linux X11 built with **Rust + GTK4**.

## Features
- **Collapsed Pill (`224×34` / `288×34`):** Quiet-cluster clock, active Pomodoro badge, MPRIS2 track status, transient Volume/Brightness/Mic/Caps Lock OSDs, and imminent `<15m` calendar event glance.
- **Single Bento HUD (`408×382`):**
  - **Media Card:** MPRIS2 artwork, player switcher, play/pause/skip, and concentric seek scrubber.
  - **Pomodoro Card:** Focus/Break modes, `-1m / +1m` live adjustment, Auto-transition, and 4-dot session tracker.
  - **Clipboard & Dropzone Shelf (`Clipboard | Shelf`):** `XFixes` 10-item history with pinning, `1–9` quick copy, `Clear` + 4s `Undo`, plus drag-and-drop temporary file shelf (drag files onto Notch to hold across workspaces, drag rows out to any app).
  - **Top Bar:** Pin (`Super+N`), Caffeine Keep-Awake (`org.freedesktop.ScreenSaver`), Upcoming Calendar (`.ics`), Quick Controls (Volume/Brightness sliders + Audio Output switcher), Battery, Wi-Fi, Bluetooth (`org.bluez`), and SNI Tray strip.
- **Tray Menu:** `Show / Hide Notch`, `Hover to Expand`, `Start on Login` (`~/.config/autostart/notch.desktop`), `Switch Monitor`, `Clear Clipboard`, `Quit`.

## Build & Run
```bash
cargo check && cargo test
cargo run --release
```

## Package Release (`.tar.gz` + `.deb`)
```bash
bash scripts/package_release.sh
```
