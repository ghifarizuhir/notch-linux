# Notch — Linux desktop AI assistant — design

**Date:** 2026-12-01
**Status:** awaiting approval

## Intent

A small, always-available "notch" pinned to the top center of the screen, like the
iPhone Dynamic Island / macOS notch. Click it (or hit a shortcut) and it expands
into a panel where you can:

- ask an AI anything (OpenRouter),
- keep a to-do list,
- set reminders that notify you when due,

and crucially, **tell the assistant to do those things for you**:
"remind me to call the dentist tomorrow at 9" or "add milk to my list".

The point is one instant place for the small stuff, instead of a browser tab, a
notes app and a reminder app. It should feel like part of the desktop, not a
window you manage.

## Why this shape

- The user works on Linux Mint 22.3 Cinnamon on **X11**, where a floating,
  always-on-top, precisely positioned window is reliable.
- The Cinnamon panel is at the **bottom**, so the top-center of the screen is free.
- The machine is memory-tight (7.5 GB total, ~1.5 GB available), so a native
  shell matters.

## Decisions already made by the user

- **Tauri v2**, Rust backend + web frontend.
- **OpenRouter** for AI answers (user supplies API key).
- The assistant **acts on requests**: creates to-dos and reminders via tool
  calls, with a **confirmation step** before anything is written.
- The notch lives at the top of the screen as an assistant hub.

## Goals

- A notch that is always visible, sits flush with the top edge, and expands
  smoothly into a useful panel.
- Chat with streaming answers and Markdown rendering.
- To-do list and reminders that persist across restarts.
- AI can propose to-dos and reminders; user confirms inline.
- Reminders fire desktop notifications while the app runs.
- Light footprint, quick cold start, no browser chrome, no taskbar entry.
- Installable as a normal desktop app (`.deb` and AppImage) plus a dev workflow.

## Non-goals (v1)

- Voice input / wake word.
- Image or file attachments.
- Multiple chat threads / conversation sidebar.
- Reminder recurrence (daily/weekly), calendar sync.
- Cloud sync, accounts, mobile or other OSes.
- Wayland support. The app targets X11 only and should warn if run on Wayland.
- Custom themes / light theme. The notch is always dark by design.
- Auto-applying AI actions without confirmation. Every created to-do or
  reminder is confirmed by the user in v1.
- Keychain storage for the API key (file permissions only in v1).
- Working while the app is quit. Reminders require the app running; autostart
  at login makes that the normal state.

## Anti-goals

- Not a full chat client or a dashboard. No sidebar, no settings maze.
- Must not block or steal normal screen interactions outside its own bounds.
- Must not become an Electron-class memory hog.
- Must not silently create reminders/todos; confirmation is always required
  in v1.

## Approaches considered

1. **Python + GTK3** — lightest (~80–120 MB), native, no build step, but
   animations are limited and UI iteration is slower. **Rejected by user** in
   favor of visual quality.
2. **Tauri v2 (chosen)** — HTML/CSS frontend gives the polished, springy notch
   feel; Rust backend handles HTTP streaming, storage and scheduling; WebKitGTK
   is already installed. ~150–250 MB.
3. **Electron** — easiest UI, but 300–500 MB shell on a memory-tight laptop.
   Rejected.

## Stack

- **Tauri v2** (Rust 2021 edition) with a **React + TypeScript + Vite** frontend.
- Hand-written CSS (no Tailwind/UI kit). Inter variable font bundled via
  `@fontsource`; system fallbacks.
- `lucide-react` for icons. `marked` + `dompurify` for assistant Markdown.
- Rust crates: `tauri` v2, `serde`/`serde_json`, `reqwest` (streaming),
  `tokio`, `rusqlite` (bundled SQLite), `chrono`, `thiserror`, `tokio-util`
  (cancellation), `uuid` if needed.
- Tauri plugins: `notification`, `autostart`, `global-shortcut`, `opener`
  (for the OpenRouter key page), plus built-in tray.
- App identifier `com.ghifari.notch`, product name **Notch**.
- Build host: Linux Mint 22.3, X11. `npm run tauri dev` for development,
  `npm run tauri build` → `.deb` + AppImage.

## Window & notch behavior

One frameless, transparent, always-on-top window. Never in the taskbar, not
user-resizable, no decorations. Positioned top-center on the primary monitor,
top edge flush with y=0. The window is larger than the visible pill by a ~12 px
transparent margin on the sides/bottom so the drop shadow has room.

- **Collapsed:** window 224×60 logical px, pill 200×36, only the bottom corners
  rounded (radius 18). Content: small spark glyph + status text ("Ask anything",
  or "Next: <reminder title> · 9:00" when the next reminder is within 24 h).
- **Expanded:** window 484×624, panel 460×600, bottom corners radius 24.
- **Expand/collapse:** driven by a Rust command that animates the window size
  and x-position over ~160 ms (ease-out, ~60 fps) to keep it centered; content
  fades/slides in behind it. Avoids resizing jank from the webview side.
- **Dismiss:** Esc, clicking outside (window blur), or the close affordance.
- **Global shortcut:** `Ctrl+Shift+Space` toggles expand + focuses the chat
  input. Registration failure is logged and click still works.
- **Hover:** subtle brightness lift on the pill and a soft accent glow.
- On display/resolution change, re-center; primary monitor only.
- **Workspaces:** the notch is sticky (`_NET_WM_STATE_STICKY`, via Tauri's
  `set_visible_on_all_workspaces`), so it and the expanded panel are on every
  Cinnamon workspace. The global shortcut works from any workspace.
- **Fullscreen:** a normal always-on-top window. Muffin stacks fullscreen apps
  above it, so the notch is naturally covered during fullscreen video/games;
  the app does not try to override that. Maximized windows sit beneath the
  pill — the notch intentionally overlays the top-center strip. No strut or
  reserved screen space.
- Collapsing keeps the app alive; closing is only via tray → Quit.

```
 collapsed, top center:                 expanded:
 ┌───────────────────────┐              ┌───────────────────────────────┐
 │  ✦  Ask anything      │              │  ✦ Notch    Chat To-dos  ⏰  ⚙ │
 └───────────────────────┘              │                               │
  (flush to screen top,                 │  ... messages ...             │
   rounded bottom only)                 │                               │
                                        │  ┌─────────────────────────┐  │
                                        │  │ Ask anything…      ➤    │  │
                                        │  └─────────────────────────┘  │
                                        └───────────────────────────────┘
```

## Visual language

- Always dark. Background `#0B0C0E`, panel `#101114`, hairline border
  `rgba(255,255,255,.08)`, text `#F2F3F5`, muted `#8A8F98`.
- Accent: soft periwinkle → violet gradient (`#7C9CFF` → `#B78CFF`) for active
  tab, send button, focus ring, spark glyph.
- Typography: bundled Inter; monospace stack for times/code.
- Layered shadow below the pill/panel; 1 px inner highlight on the top edge to
  read as a physical notch.
- No `backdrop-filter` dependency (unreliable in WebKitGTK/X11); use
  high-opacity surfaces with a hint of translucency.
- Motion: 120–200 ms ease-out for panels, tab underline, message entry; no
  bouncy or slow animations. Respect `prefers-reduced-motion`.

## Panel layout

Expanded top bar: spark + "Notch" wordmark, segmented tabs **Chat / To-dos /
Reminders**, settings gear. Tab state remembered for the session; opening via
shortcut always lands in Chat.

### Chat

- Streaming assistant messages with Markdown, code blocks, copy button.
- User bubbles right-aligned; assistant left-aligned, no bubble chrome.
- Input with Enter to send, Shift+Enter newline, stop button while streaming.
- "New chat" clears the visible thread and model context.
- Action confirmation cards appear inline (see AI actions).
- Empty state: greeting + 3 example prompts ("Remind me to…", "Add … to my
  list", "What's on my plate today?").
- Missing/invalid key: inline setup card linking to Settings; errors as a
  dismissible banner above the input.

### To-dos

- Add field at top; Enter adds.
- Open items with round checkbox; completed items in a collapsed "Done"
  section, strikethrough, can be restored or cleared.
- Delete on hover. Count badge on the tab and in the pill status if relevant.
- Optimistic UI; errors roll back with a toast.

### Reminders

- Add form: title + `datetime-local` (defaults to next hour), Enter submits.
- List grouped: Overdue (red), Today, Upcoming. Each row shows time and a done
  check; delete on hover.
- Due reminders trigger a system notification and are marked fired; fired
  reminders remain visible until marked done.
- On app start, overdue unfired reminders fire once immediately.

### Settings

- OpenRouter API key: password field, save, clear. After save the UI only shows
  "key set" (the key is never returned to the frontend).
- Model: searchable dropdown loaded from OpenRouter's live model list, showing
  name and price; default `anthropic/claude-haiku-5.5`.
- Toggles: "Start at login" (default on); the global shortcut shown read-only.
  There is no auto-apply toggle in v1 — confirmations are always required.
- Link to openrouter.ai/keys.

## AI actions (tool calling)

Rust owns the OpenRouter call so the key never reaches the webview and streaming
stays smooth.

- Request: `POST https://openrouter.ai/api/v1/chat/completions`, `stream: true`,
  `tools` defined for:
  - `add_todo { title }`
  - `add_reminder { title, local_datetime }` where `local_datetime` is
    `YYYY-MM-DDTHH:MM` in the user's local timezone.
- System prompt includes persona, current local date/time/timezone, and a short
  snapshot of open to-dos and upcoming reminders so "what's on my plate?"
  works without extra tool calls.
- Stream parsing: text deltas → `chat://delta` events; tool-call deltas are
  accumulated and emitted as `chat://actions` when the stream ends.
- **Nothing executes automatically.** The UI renders each proposed action as a
  confirmation card ("Add reminder — Call dentist — Tue 9:00" with
  Confirm/Cancel). Confirm calls the same Rust commands the manual UI uses,
  then appends a local note chip ("Reminder added"). No second model call.
- If the key is missing, the model is unreachable, or the model returns no
  tool call, the user simply gets text; actions are never guessed.
- Conversation persistence: a single thread in SQLite, last 24 non-note
  messages plus the system prompt sent as context. Notes are stored for display
  but excluded from context.
- Cancellation: stop button aborts the HTTP stream via an abort handle.
- Model list: proxied through Rust (`fetch_models`) to avoid CORS, cached for
  one hour.

## Data & storage

- SQLite at Tauri's app data dir:
  `~/.local/share/com.ghifari.notch/notch.db`. `rusqlite`, WAL mode,
  `user_version` migrations.
  - `todos(id, title, done, created_at, completed_at)`
  - `reminders(id, title, due_at_utc, fired_at, done, created_at)`
  - `messages(id, role, content, created_at)` where role ∈
    `user | assistant | note`
- Config JSON at `~/.config/com.ghifari.notch/config.json`, mode `0600`:
  `api_key`, `model`, `launch_at_login`, `hotkey`, `last_tab`. Loaded/saved
  through Rust commands; API key write-only from the UI's perspective.
- IDs and times stored as UTC epoch milliseconds; displayed in local time.

## Reminders & notifications

- A Tokio background task polls every 30 s for `due_at_utc <= now AND
  fired_at IS NULL AND done = 0`, sets `fired_at`, sends a desktop notification
  via `tauri-plugin-notification`, and emits `reminders://changed` so the UI
  refreshes.
- Overdue items on startup fire once.
- Notification title "Reminder", body = title. Clicking focuses/expands the
  notch where the plugin supports it; otherwise notification only.
- Limitation stated in README: quitting the app stops reminders.

## Start at login & tray

- `tauri-plugin-autostart` writes a standard XDG autostart entry. Default on;
  toggle in Settings.
- Tray icon: **Open**, **Settings**, **Quit**. Left-click toggles the notch.
  (If the Cinnamon systray can't host it, the app still works; quit is then
  available from Settings.)

## Keyboard & accessibility

- Esc collapses; global `Ctrl+Shift+Space` toggles.
- Fully tab-navigable, visible focus rings, `aria` labels on icon buttons.
- Minimum contrast for muted text; respect reduced motion.

## Security

- OpenRouter key stored only on disk in a `0600` config file, never sent to the
  webview, never logged.
- All AI actions require explicit confirmation.
- No arbitrary URL opening from model output; links open via the opener plugin
  only after user click.

## Error handling

- Network/HTTP errors → human-readable banner with retry; 401 → "check key",
  402 → "check OpenRouter credits", 429 → "rate limited, try again".
- SQLite errors → surfaced toast, no silent data loss; writes are transactional.
- Invalid tool arguments → that action card is rejected with an explanation.
- If window positioning fails (e.g. Wayland), show a one-time notice.

## Testing & verification

- Rust unit tests: reminder due selection, tool-argument validation, config
  key redaction, SQLite migrations.
- Manual checklist on this machine: notch position/always-on-top, sticky across
  workspace switching, fullscreen apps covering the notch, expand/collapse,
  streaming, confirm-add flows, reminder notification with the app
  focused/unfocused, restart persistence, autostart, tray.
- Build check: `npm run tauri build` produces a `.deb` and AppImage that launch
  and show the notch.
- Mock OpenRouter in dev (fixture SSE) so UI can be tested without spending
  credits; real-key smoke test at the end.

## Phases (for the plan)

1. Scaffold Tauri v2 + React/TS + window shell: transparent top-center notch,
   collapsed/expanded animation, Esc/blur dismiss.
2. SQLite store + config + To-dos and Reminders UI.
3. OpenRouter streaming chat (Rust proxy, events, cancel, Markdown).
4. Tool calling + confirmation cards + note chips.
5. Reminder scheduler, notifications, autostart, global shortcut, tray.
6. Polish (empty/error/setup states, motion, icons), README, `.deb`/AppImage.

## Left to the builder

- Exact spacing, copy, icon shapes, shadow tuning, animation curves.
- React state structure and component breakdown.
- SSE/tool-call parsing implementation details and retry policy.
- Autostart entry specifics and whether the tray menu needs extras.
- README wording and packaging metadata.
- Final default model if Haiku 5.5 is unavailable by build time; pick the
  closest cheap tool-capable model from the live list.
