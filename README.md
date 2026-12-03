# Notch (Linux X11 · Rust + GTK4)

A lightweight, always-on-top Dynamic Island / Notch utility for Linux X11 desktops.

## MVP Scope
1. **Shell:** Top-center frameless transparent pill, hover/click expand & collapse, fullscreen auto-hide, tray icon.
2. **Timer:** Quick presets (`5m` / `15m` / `25m`), live countdown in the collapsed pill, D-Bus desktop notification on finish.
3. **Clipboard:** Last 10 text items via X11 `XFixes` selection listener, click to re-copy.
4. **Media:** D-Bus MPRIS2 now-playing info and playback controls.

## Prerequisites (Ubuntu / Linux Mint)
```bash
sudo apt update && sudo apt install -y libgtk-4-dev pkg-config build-essential
```

## Build & Run
```bash
cargo run
```
