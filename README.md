# Notch

A small assistant that lives in a notch at the top center of your screen, built for
**Linux Mint 22.3 Cinnamon on X11**. Click the pill (or press `Ctrl+Shift+Space`) to
ask OpenRouter a question, keep a to-do list, and set reminders that notify you when
they are due. The assistant can also create to-dos and reminders for you — always
with a confirmation step before anything is written.

```
 collapsed:                         expanded:
 ┌───────────────────────┐          ┌───────────────────────────────┐
 │  ✦  Ask anything      │          │  ✦ Notch   Chat To-dos  ⏰  ⚙ │
 └───────────────────────┘          │  ...                          │
                                    │  ┌─────────────────────────┐  │
                                    │  │ Ask anything…      ➤    │  │
                                    │  └─────────────────────────┘  │
                                    └───────────────────────────────┘
```

## Requirements

- Linux Mint 22.3 (Cinnamon) on **X11**. Wayland is not supported; the app warns if
  it starts there.
- An [OpenRouter](https://openrouter.ai/keys) API key.
- For building: Node 20+, Rust 1.77+, and the Tauri Linux dependencies
  (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `librsvg2-dev`, `patchelf`,
  `build-essential`).

## Install

Build the bundles first (see below), then either:

```bash
sudo dpkg -i src-tauri/target/release/bundle/deb/Notch_0.1.0_amd64.deb
```

or run the AppImage:

```bash
chmod +x src-tauri/target/release/bundle/appimage/Notch_0.1.0_amd64.AppImage
./src-tauri/target/release/bundle/appimage/Notch_0.1.0_amd64.AppImage
```

The notch appears at the top center. Open **Settings** and paste your OpenRouter key.
The default model is `anthropic/claude-haiku-5.5`; any tool-capable model from the
live list can be selected. "Start Notch at login" is on by default in installed
builds.

## Usage

- **Open:** click the pill, press `Ctrl+Shift+Space`, or use the tray icon.
- **Close:** `Esc`, the close button, or click another window.
- **Chat:** ask anything. Responses stream in Markdown; stop a reply or start a new
  chat from the Chat tab.
- **AI actions:** say "remind me to call the dentist tomorrow at 9" or "add milk to my
  list". The assistant proposes the action; review the card, then **Confirm** or
  **Cancel**. Nothing is written without confirmation.
- **To-dos:** add with Enter, tick to complete, delete on hover, clear completed.
- **Reminders:** choose a local date and time; overdue reminders are red. A desktop
  notification fires when due. Overdue items fire once when the app starts.
- **Tray:** Open, Settings, Quit. Left-click toggles where the desktop supports it.

The hotkey is shown in Settings. The notch stays on every workspace and is covered
naturally by fullscreen apps.

## Development

```bash
npm install
npm run tauri dev
```

Tests and production build:

```bash
npm test
cargo test --manifest-path src-tauri/Cargo.toml
npm run build
```

Release bundles:

```bash
npm run tauri build
```

Outputs:

- `src-tauri/target/release/bundle/deb/Notch_0.1.0_amd64.deb`
- `src-tauri/target/release/bundle/appimage/Notch_0.1.0_amd64.AppImage`

## Data

- Config: `~/.config/com.ghifari.notch/config.json` (file mode `0600`)
- Database: `~/.local/share/com.ghifari.notch/notch.db`
- The OpenRouter key is stored only in the config file, never returned to the
  webview, and never logged.
- Reset everything: quit Notch, delete the two files above, and relaunch.

## Limitations

- X11 only (Cinnamon). Window pinning on Wayland is not supported.
- Reminders require Notch to be running; start-at-login makes that automatic.
- No recurring reminders, voice input, attachments, or multiple chat threads.
- AI-created actions always require confirmation; pending proposals are in memory
  only and disappear if the app restarts.
- Keychain storage is not implemented in this version.

## Architecture

- **Tauri 2** shell + **Rust** backend (OpenRouter streaming, SQLite, notifications,
  reminder scheduler, autostart, global shortcut, X11 window control).
- **React + TypeScript + Vite** frontend styled with hand-written CSS.
- Single frameless, transparent, always-on-top window, animated between the
  collapsed pill and the expanded panel.
- The API key never crosses into the webview; confirmation cards call Rust commands
  that re-validate and persist the action.
