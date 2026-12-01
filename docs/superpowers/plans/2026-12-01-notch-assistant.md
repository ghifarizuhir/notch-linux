# Notch — Linux AI Assistant Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build Notch, a Tauri v2 desktop app: a top-center, always-on-top notch on Linux Mint/X11 that expands into an OpenRouter chat assistant, to-do list, and reminder system that can create items via confirmed tool calls.

**Architecture:** A single frameless transparent Tauri window is positioned and resized by Rust (animated between a 224×60 collapsed pill and a 484×624 expanded panel). React/TypeScript renders the UI; all sensitive work (OpenRouter streaming, SQLite, notifications, scheduling, autostart, global shortcut) lives in Rust behind custom Tauri commands and events. Findings are persisted in SQLite; the API key stays in a 0600 config file and never reaches the webview.

**Tech Stack:** Tauri 2.13 (Rust), React + TypeScript + Vite, SQLite via rusqlite, reqwest streaming, tokio, chrono, UUID, Vitest + Testing Library.

**Spec:** `docs/superpowers/specs/2026-12-01-notch-assistant-design.md`

## Global Constraints

- Target Linux Mint 22.3 Cinnamon, **X11 only**. No Wayland support; do not add workarounds.
- App name **Notch**, identifier `com.ghifari.notch`, version `0.1.0`.
- Window metrics (logical px): collapsed window **224×60**, expanded **484×624**; visible pill **200×36**, panel **460×600**; 12 px transparent side margin, 24 px bottom margin; top edge at `y = 0`; bottom radii 18 px collapsed / 24 px expanded.
- Colors: bg `#0B0C0E`, panel `#101114`, border `rgba(255,255,255,.08)`, text `#F2F3F5`, muted `#8A8F98`, accent gradient `#7C9CFF → #B78CFF`.
- Default model `anthropic/claude-haiku-5.5`; default hotkey `Ctrl+Shift+Space`; default `launch_at_login = true`.
- Store all timestamps as UTC epoch milliseconds; display local time.
- API key: config file mode `0600`, never returned to the frontend, never logged.
- AI-created to-dos/reminders always require explicit confirmation. No auto-apply.
- Reminder scheduler polls every 30 s; overdue reminders fire once at startup.
- Chat context = system prompt + last 24 `user`/`assistant` messages; `note` messages are display-only.
- Custom commands are snake_case; multi-word JS arguments use camelCase (Tauri default). Structs serialize camelCase.
- Never hold a SQLite mutex guard across `.await`.
- Event names: `notch://state`, `notch://focus-chat`, `notch://open-settings`, `chat://delta`, `chat://done`, `chat://error`, `chat://actions`, `todos://changed`, `reminders://changed`.

## Review Focus

These are the ways this software is most likely to bite a real user. Each has a test in the task that owns the code.

1. **OpenRouter streams split in awkward places** — SSE events arriving mid-JSON or tool-call arguments split across chunks must still produce clean text and exactly one action. Tests: Task 5 (SSE decoder), Task 7 (tool-call accumulator + double-confirm).
2. **Reminder time handling** — DST-ambiguous local times, overdue-on-startup, and duplicate firing must behave predictably. Tests: Task 4 (`parse_local_in`, `due_now`, `mark_fired`).
3. **Fractional display scaling and window focus** — a 1.5× scale must still center the notch, and losing focus must collapse it without breaking internal navigation. Tests: Task 1 (geometry), Task 9 (shortcut policy + manual checklist).
4. **Markdown from the model** — scripts, event-handler attributes, and `javascript:` links must not execute. Tests: Task 6 (DOMPurify output and URL allow-list).
5. **Secrets and duplicate actions** — the key must never appear in frontend payloads, and confirming the same proposal twice must fail. Tests: Task 2 (public config redaction), Task 7 (pending action taken once).

---

## File Structure

```
notch-linux/
├── docs/superpowers/specs/2026-12-01-notch-assistant-design.md
├── docs/superpowers/plans/2026-12-01-notch-assistant.md
├── index.html
├── package.json
├── vite.config.ts
├── vitest.config.ts
├── tsconfig.json
├── assets/notch-icon.svg
├── src/
│   ├── main.tsx                  app entry; imports styles
│   ├── App.tsx                   notch shell, tab state, global listeners
│   ├── api.ts                    typed invoke/listen wrappers (only Tauri boundary)
│   ├── types.ts                  TS mirrors of Rust serialized types
│   ├── styles/
│   │   ├── theme.css             variables, base, transparent root
│   │   ├── notch.css             pill, panel, header, motion
│   │   ├── chat.css              messages, composer, markdown, action cards
│   │   └── settings.css          forms, toggles, model picker
│   ├── components/
│   │   ├── PanelHeader.tsx       tabs + settings affordance
│   │   ├── ChatTab.tsx           chat screen composition
│   │   ├── MessageList.tsx       message rendering + notes
│   │   ├── Composer.tsx          input, Enter/Shift+Enter, stop
│   │   ├── Markdown.tsx          marked + DOMPurify + link interception
│   │   ├── ActionCard.tsx        confirm/cancel proposal card
│   │   ├── TodosTab.tsx          to-do screen
│   │   ├── TodoRow.tsx           one to-do row
│   │   ├── RemindersTab.tsx      grouped reminders screen + add form
│   │   ├── ReminderRow.tsx       one reminder row
│   │   ├── SettingsTab.tsx       key, model, autostart, link
│   │   └── Toast.tsx             transient error feedback
│   ├── hooks/
│   │   ├── useChat.ts            messages, streaming, actions
│   │   ├── useTodos.ts           list + mutations
│   │   ├── useReminders.ts       list + mutations
│   │   └── useConfig.ts          public config + mutations
│   ├── lib/
│   │   ├── time.ts               formatDue, groupReminders, datetime-local helpers
│   │   └── models.ts             formatPrice
│   └── test/setup.ts             jest-dom setup
└── src-tauri/
    ├── Cargo.toml
    ├── build.rs
    ├── tauri.conf.json
    ├── capabilities/default.json
    ├── icons/                    generated by `tauri icon`
    └── src/
        ├── main.rs               calls notch_lib::run()
        ├── lib.rs                builder, plugin init, setup, handler registration
        ├── state.rs              AppState and runtime fields
        ├── models.rs             serialized structs + constants
        ├── config.rs             load/save/redact config
        ├── db.rs                 connection + migrations
        ├── validate.rs           title validation
        ├── time.rs               now_ms clock helper
        ├── window.rs             geometry + animated apply + toggle
        ├── todos.rs              to-do store
        ├── reminders.rs          reminder store, due logic, scheduler
        ├── messages.rs           chat message store
        ├── links.rs              external URL allow-list
        ├── models_cache.rs       OpenRouter model list proxy/cache (Task 8)
        ├── desktop.rs            tray, global shortcut, autostart (Task 9)
        ├── chat/
        │   ├── mod.rs            re-exports + chat runtime types
        │   ├── sse.rs            SSE line decoder
        │   ├── openrouter.rs     request body, stream parser, error mapping
        │   ├── prompt.rs         system prompt + context selection
        │   ├── tools.rs          tool schema + argument validation
        │   └── actions.rs        pending proposals, apply, notes
        └── commands/
            ├── mod.rs            re-exports
            ├── window.rs         set_expanded
            ├── config.rs         public config + key/model/last-tab
            ├── todos.rs          CRUD commands
            ├── reminders.rs      CRUD commands
            ├── chat.rs           send/cancel/messages/actions
            ├── models.rs         fetch_models (Task 8)
            └── links.rs          open_external (Task 6)
```

---

## Task 1: Tauri shell and the notch window

**Files:**
- Create: scaffold from `create-tauri-app` (root config files, `src/main.tsx`, `src-tauri/*`)
- Create: `src-tauri/src/window.rs`, `src-tauri/src/state.rs`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json`, `src/App.tsx`
- Create: `src/api.ts`, `src/types.ts`, `src/styles/theme.css`, `src/styles/notch.css`
- Create: `vitest.config.ts`, `src/test/setup.ts`, `src/App.test.tsx`

**Interfaces:**
- Consumes: nothing.
- Produces:
  - `window::geometry(monitor_logical_width: f64, expanded: bool) -> Geometry` with `Geometry { x: f64, y: f64, width: f64, height: f64 }`
  - `window::apply(app: &tauri::AppHandle, expanded: bool) -> Result<(), String>`
  - Tauri command `set_expanded(expanded: bool)`
  - `AppState { expanded: std::sync::atomic::AtomicBool, anim_epoch: std::sync::atomic::AtomicU64 }`
  - Frontend `setExpanded(expanded: boolean): Promise<void>` and `onNotchState(cb: (expanded: boolean) => void): Promise<UnlistenFn>` in `api.ts`
  - Event `notch://state` with `{ expanded: boolean }`

- [ ] **Step 1: Initialize the repo and commit the design**

```bash
cd /home/ghifari/notch-linux
git init -b main
printf 'node_modules/\ndist/\nsrc-tauri/target/\n*.log\n.DS_Store\n' > .gitignore
git add docs .gitignore
git commit -m "docs: notch assistant design"
```

- [ ] **Step 2: Scaffold the Tauri v2 React/TS app and copy it in**

```bash
cd /tmp/opencode
rm -rf notch-scaffold
npm create tauri-app@latest -- notch-scaffold --template react-ts --manager npm --identifier com.ghifari.notch --tauri-version 2 --yes
rsync -a --exclude .git /tmp/opencode/notch-scaffold/ /home/ghifari/notch-linux/
cd /home/ghifari/notch-linux
npm install
npm install marked dompurify lucide-react @fontsource/inter
npm install -D vitest jsdom @testing-library/react @testing-library/jest-dom @testing-library/user-event
```

Expected: `package.json` shows Tauri CLI/API 2.x and React; `src-tauri/Cargo.toml` shows `tauri = { version = "2..." }`.

Rename the scaffold to the real app:

- `package.json`: `"name": "notch"`.
- `src-tauri/Cargo.toml`: `[package] name = "notch"`, `[lib] name = "notch_lib"`.
- `src-tauri/src/main.rs`: call `notch_lib::run()`.

- [ ] **Step 3: Configure the window, identity, and CSP**

Edit `src-tauri/tauri.conf.json`:

```jsonc
{
  "productName": "Notch",
  "version": "0.1.0",
  "identifier": "com.ghifari.notch",
  "app": {
    "windows": [{
      "label": "notch",
      "title": "Notch",
      "width": 224,
      "height": 60,
      "resizable": false,
      "decorations": false,
      "transparent": true,
      "alwaysOnTop": true,
      "skipTaskbar": true,
      "visible": false,
      "focus": false,
      "shadow": false
    }],
    "security": {
      "csp": "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src ipc: http://ipc.localhost",
      "devCsp": "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; connect-src ipc: http://ipc.localhost ws://localhost:1420 http://localhost:1420"
    }
  },
  "bundle": { "active": true, "targets": ["deb", "appimage"] }
}
```

Keep the scaffold's generated `$schema`, `build`, and `bundle.icon` entries.

Set `"packageManager": "npm"` only if the scaffold uses it; otherwise leave untouched.

Set `src-tauri/capabilities/default.json` permissions to just `core:default` (all plugins are driven from Rust; remove the scaffold's `opener:default`).

- [ ] **Step 4: Write the failing geometry test**

Create `src-tauri/src/window.rs` with the test and a stub:

```rust
use tauri::{AppHandle, Manager, Position, Size};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub fn geometry(_monitor_logical_width: f64, _expanded: bool) -> Geometry {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_collapsed_pill_on_the_screen() {
        assert_eq!(
            geometry(1440.0, false),
            Geometry { x: 608.0, y: 0.0, width: 224.0, height: 60.0 }
        );
    }

    #[test]
    fn centers_expanded_panel_with_fractional_offset() {
        let g = geometry(1439.0, true);
        assert_eq!((g.x, g.y, g.width, g.height), (477.5, 0.0, 484.0, 624.0));
    }
}
```

Add `mod window;` to `src-tauri/src/lib.rs` so the test compiles.

- [ ] **Step 5: Run the test to verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml window::tests -v`
Expected: FAIL — `not implemented` panic from `todo!()`.

- [ ] **Step 6: Implement geometry and the animated window apply**

In `window.rs`:

```rust
pub const COLLAPSED_WIDTH: f64 = 224.0;
pub const COLLAPSED_HEIGHT: f64 = 60.0;
pub const EXPANDED_WIDTH: f64 = 484.0;
pub const EXPANDED_HEIGHT: f64 = 624.0;

pub fn geometry(monitor_logical_width: f64, expanded: bool) -> Geometry {
    let (width, height) = if expanded {
        (EXPANDED_WIDTH, EXPANDED_HEIGHT)
    } else {
        (COLLAPSED_WIDTH, COLLAPSED_HEIGHT)
    };
    Geometry { x: (monitor_logical_width - width) / 2.0, y: 0.0, width, height }
}
```

`apply` must:

1. Get the `"notch"` window and `current_monitor()`; compute logical monitor width as `monitor.size().width as f64 / monitor.scale_factor()`.
2. Compute `from` from the window's current `outer_size`/`outer_position` and `to` from `geometry`.
3. Interpolate 10 steps over ~150 ms using `tauri::async_runtime::spawn` + `tokio::time::sleep(Duration::from_millis(15))`, calling `set_size(Size::Logical(...))` and `set_position(Position::Logical(...))` each step. Use an ease-out fraction `1.0 - (1.0 - t).powi(3)`.
4. Add an `anim_epoch: AtomicU64` to `AppState`; increment it at the start of every `apply`. Each frame checks that its epoch is still current and stops otherwise, so rapid toggles cannot fight.
5. Set `state.expanded` and emit `notch://state` at the start of the animation (the frontend renders the target layout immediately); the animation is purely visual. The final frame sets exact geometry. The epoch guard prevents an older animation from overwriting a newer one.

Add `set_expanded(app, expanded)` that returns immediately after spawning the animation, and a Tauri command wrapper in `src-tauri/src/commands/window.rs`:

```rust
#[tauri::command]
pub fn set_expanded(app: tauri::AppHandle, expanded: bool) -> Result<(), String> {
    crate::window::set_expanded(&app, expanded)
}
```

Ensure `window.set_visible_on_all_workspaces(true)`, show the window after the first positioning in setup, and register the command in `lib.rs`.

- [ ] **Step 7: Collapse on focus loss**

In `setup`, register `window.on_window_event`. When `WindowEvent::Focused(false)` arrives and `AppState.expanded` is true, call `set_expanded(&app, false)`. Do not collapse when already collapsed.

- [ ] **Step 8: Build the pill UI**

`App.tsx` renders:

- collapsed root: a button with accessible name "Ask anything", a spark icon, and the status text "Ask anything".
- expanded root: the 460×600 panel placeholder with a "Notch" wordmark and a close button (close = `setExpanded(false)`).
- click on the pill calls `setExpanded(true)` optimistically and sets local expanded state.
- Esc calls `setExpanded(false)`.
- listens to `notch://state` and follows the Rust state.

`api.ts`:

```ts
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export const setExpanded = (expanded: boolean) => invoke<void>("set_expanded", { expanded });
export const onNotchState = (cb: (expanded: boolean) => void): Promise<UnlistenFn> =>
  listen<{ expanded: boolean }>("notch://state", (e) => cb(e.payload.expanded));
```

Styles: transparent `html, body, #root`; the pill is 200×36 at the top with `border-radius: 0 0 18px 18px`; the panel is 460×600 with `border-radius: 0 0 24px 24px`; 12 px sides / 24 px bottom margin; shadow below. Use the colors from Global Constraints. Import Inter in `main.tsx` (`@fontsource/inter/400.css`, `500.css`, `600.css`; `400-italic.css` if used). Add a 150 ms content fade/slide keyed on expanded state.

- [ ] **Step 9: Set up Vitest and write the pill test**

Create `vitest.config.ts`:

```ts
import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  test: { environment: "jsdom", setupFiles: "./src/test/setup.ts", globals: true },
});
```

`src/test/setup.ts`: `import "@testing-library/jest-dom/vitest";`

Add `"test": "vitest run"` to `package.json` scripts.

`src/App.test.tsx`:

```tsx
import { render, screen, fireEvent } from "@testing-library/react";
import { vi, test, expect } from "vitest";
import App from "./App";
import * as api from "./api";

vi.mock("./api", () => ({
  setExpanded: vi.fn().mockResolvedValue(undefined),
  onNotchState: vi.fn().mockResolvedValue(() => {}),
}));

test("clicking the collapsed pill asks Rust to expand the window", () => {
  render(<App />);
  fireEvent.click(screen.getByRole("button", { name: /ask anything/i }));
  expect(api.setExpanded).toHaveBeenCalledWith(true);
});
```

Run: `npm test`
Expected: PASS.

- [ ] **Step 10: Verify on the real desktop**

Run: `npm run tauri dev`

Check: pill appears flush at top center (x≈608 on this 1440-wide screen), no decorations/taskbar entry, above normal windows, present on every Cinnamon workspace, expands/collapses, Esc works, clicking another app collapses it, and the transparent margins do not visibly block anything.

- [ ] **Step 11: Commit**

```bash
git add -A
git commit -m "feat: top-center notch window with animated expand"
```

---

## Task 2: Config and SQLite foundation

**Files:**
- Create: `src-tauri/src/config.rs`, `src-tauri/src/db.rs`, `src-tauri/src/models.rs`, `src-tauri/src/validate.rs`, `src-tauri/src/time.rs`
- Create: `src-tauri/src/commands/mod.rs`, `src-tauri/src/commands/config.rs`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/src/state.rs`, `src-tauri/Cargo.toml`
- Test: inline `#[cfg(test)]` modules

**Interfaces:**
- Consumes: `AppState` from Task 1.
- Produces:
  - `ConfigFile { api_key: Option<String>, model: String, launch_at_login: bool, hotkey: String, last_tab: String }` with `Default`
  - `config::{load_or_default, save, public, config_path}`
  - `PublicConfig { has_key, model, launch_at_login, hotkey, last_tab }` (camelCase on the wire)
  - `db::open(path: &Path) -> Result<rusqlite::Connection, String>` running migrations
  - `validate::title(input: &str) -> Result<String, String>` (trim, 1–200 chars)
  - `time::now_ms() -> i64` (UTC epoch milliseconds)
  - Commands: `get_public_config`, `save_api_key`, `clear_api_key`, `save_model`, `set_last_tab`
  - AppState gains `config_path: PathBuf`, `config: Mutex<ConfigFile>`, `db: Mutex<Connection>`

- [ ] **Step 1: Add dependencies**

In `src-tauri/Cargo.toml` add:

```toml
serde = { version = "1", features = ["derive"] }
serde_json = "1"
rusqlite = { version = "0.43", features = ["bundled"] }
chrono = "0.4"
uuid = { version = "1", features = ["v4"] }
[dev-dependencies]
tempfile = "3"
chrono-tz = "0.10"
```

- [ ] **Step 2: Write the failing config tests**

In `config.rs`, test:

```rust
#[test]
fn missing_file_loads_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = load_or_default(&dir.path().join("config.json")).unwrap();
    assert_eq!(cfg.model, "anthropic/claude-haiku-5.5");
    assert!(cfg.launch_at_login);
    assert_eq!(cfg.hotkey, "Ctrl+Shift+Space");
    assert!(cfg.api_key.is_none());
}

#[test]
fn save_round_trips_and_sets_owner_only_mode() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let cfg = ConfigFile { api_key: Some("sk-or-secret".into()), ..Default::default() };
    save(&path, &cfg).unwrap();
    assert_eq!(load_or_default(&path).unwrap().api_key.as_deref(), Some("sk-or-secret"));
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn public_config_never_contains_the_key() {
    let cfg = ConfigFile { api_key: Some("sk-or-secret".into()), ..Default::default() };
    let json = serde_json::to_string(&public(&cfg)).unwrap();
    assert!(!json.contains("sk-or-secret"));
    assert!(json.contains("\"hasKey\":true"));
}
```

- [ ] **Step 3: Run the tests to verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml config::tests -v`
Expected: FAIL — functions/types not found.

- [ ] **Step 4: Implement config with atomic 0600 writes**

- `load_or_default` returns `Default::default()` only on `NotFound`; other IO/parse errors return a readable error.
- `save` writes `config.json.tmp` in the same directory, sets mode `0600`, fsyncs, then renames over the target.
- `public` maps to `PublicConfig` and drops the key entirely.
- `config_path(app)` uses `app.path().app_config_dir()?.join("config.json")` and creates the directory.

- [ ] **Step 5: Write the failing DB migration tests**

In `db.rs`:

```rust
#[test]
fn migrates_to_version_one_and_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested/notch.db");
    {
        let conn = open(&path).unwrap();
        let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, 1);
        let count: i64 = conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('todos','reminders','messages')",
            [], |r| r.get(0)).unwrap();
        assert_eq!(count, 3);
    }
    open(&path).unwrap();
}
```

Run: `cargo test --manifest-path src-tauri/Cargo.toml db::tests -v`
Expected: FAIL — `open` missing.

- [ ] **Step 6: Implement the DB schema and migrations**

`db::open` creates parent dirs, opens the file, sets `PRAGMA journal_mode=WAL` and `PRAGMA foreign_keys=ON`, then migrates via `PRAGMA user_version`.

Schema v1:

```sql
CREATE TABLE todos (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  title TEXT NOT NULL,
  done INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL,
  completed_at INTEGER
);
CREATE TABLE reminders (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  title TEXT NOT NULL,
  due_at_utc INTEGER NOT NULL,
  fired_at INTEGER,
  done INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
);
CREATE TABLE messages (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  role TEXT NOT NULL,
  content TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
```

- [ ] **Step 7: Write the failing title-validation test**

In `validate.rs`:

```rust
#[test]
fn trims_and_rejects_bad_titles() {
    assert_eq!(title("  Buy milk  ").unwrap(), "Buy milk");
    assert!(title("   ").is_err());
    assert!(title(&"x".repeat(201)).is_err());
}
```

Run: `cargo test --manifest-path src-tauri/Cargo.toml validate::tests -v`
Expected: FAIL.

- [ ] **Step 8: Implement title validation**

Trim; reject empty and >200 chars; return the trimmed title.

- [ ] **Step 9: Add the shared clock helper**

`time.rs`:

```rust
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock before 1970")
        .as_millis() as i64
}

#[test]
fn now_ms_tracks_the_system_clock() {
    let delta = (now_ms() - chrono::Utc::now().timestamp_millis()).abs();
    assert!(delta < 2_000);
}
```

Run: `cargo test --manifest-path src-tauri/Cargo.toml time::tests -v`
Expected: PASS.

- [ ] **Step 10: Extend AppState and load config/DB in setup**

`state.rs`:

```rust
pub struct AppState {
    pub expanded: AtomicBool,
    pub anim_epoch: AtomicU64,
    pub config_path: PathBuf,
    pub config: Mutex<ConfigFile>,
    pub db: Mutex<rusqlite::Connection>,
}
```

In `lib.rs` setup: resolve paths, load config, open DB, create `AppState`, then `app.manage(state)` **before** any window code that reads it.

- [ ] **Step 11: Implement the config commands and wire them**

- `get_public_config(state) -> PublicConfig`
- `save_api_key(app, state, key: String) -> Result<PublicConfig, String>` — trim, reject empty, save, return public.
- `clear_api_key(app, state) -> Result<PublicConfig, String>`
- `save_model(app, state, model: String) -> Result<PublicConfig, String>` — reject empty.
- `set_last_tab(app, state, tab: String) -> Result<(), String>` — accept only `chat|todos|reminders|settings`.

Emit no events for these yet. Register all in `generate_handler!`.

- [ ] **Step 12: Run the full Rust test suite and commit**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS.

```bash
git add -A
git commit -m "feat: config storage and sqlite foundation"
```

---

## Task 3: To-do list

**Files:**
- Create: `src-tauri/src/todos.rs`
- Create: `src-tauri/src/commands/todos.rs`
- Modify: `src-tauri/src/commands/mod.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/models.rs`
- Create: `src/components/TodosTab.tsx`, `src/components/TodoRow.tsx`, `src/hooks/useTodos.ts`
- Create: `src/components/TodoRow.test.tsx`
- Modify: `src/api.ts`, `src/types.ts`, `src/App.tsx`, styles

**Interfaces:**
- Consumes: `AppState`, `validate::title`.
- Produces:
  - `Todo { id: i64, title: String, done: bool, created_at: i64, completed_at: Option<i64> }` (camelCase wire)
  - `todos::{list, add, set_done, delete, clear_completed, open_titles}`
  - Commands: `list_todos() -> Vec<Todo>`, `add_todo(title) -> Todo`, `set_todo_done(id, done) -> Todo`, `delete_todo(id)`, `clear_completed_todos()`
  - Event `todos://changed` after every mutation
  - TS `Todo`, `listTodos`, `addTodo`, `setTodoDone`, `deleteTodo`, `clearCompletedTodos`, `onTodosChanged`

- [ ] **Step 1: Write the failing store tests**

In `todos.rs`:

```rust
fn db() -> (tempfile::TempDir, Connection) { /* db::open at dir.path().join("t.db") */ }

#[test]
fn add_list_toggle_and_delete() {
    let (_dir, conn) = db();
    let a = add(&conn, "  Buy milk ").unwrap();
    assert_eq!(a.title, "Buy milk");
    assert!(!a.done);
    let b = add(&conn, "Call mom").unwrap();
    let list = list(&conn).unwrap();
    assert_eq!(list.iter().map(|t| t.id).collect::<Vec<_>>(), vec![b.id, a.id]);
    let done = set_done(&conn, a.id, true).unwrap();
    assert!(done.done);
    assert!(done.completed_at.is_some());
    delete(&conn, b.id).unwrap();
    let c = add(&conn, "Walk dog").unwrap();
    assert_eq!(list(&conn).unwrap().len(), 2);
    assert_eq!(open_titles(&conn, 10).unwrap(), vec![c.title.clone()]);
}

#[test]
fn clear_completed_only_removes_done_rows() {
    let (_dir, conn) = db();
    let a = add(&conn, "done").unwrap();
    add(&conn, "open").unwrap();
    set_done(&conn, a.id, true).unwrap();
    clear_completed(&conn).unwrap();
    let left = list(&conn).unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].title, "open");
}
```

`db()` should return `(TempDir, Connection)` so the temporary directory outlives the connection.

Run: `cargo test --manifest-path src-tauri/Cargo.toml todos::tests -v`
Expected: FAIL.

- [ ] **Step 2: Implement the to-do store**

- `list`: `ORDER BY done ASC, created_at DESC, id DESC`.
- `add`: validate title, insert with `created_at = now_ms()`.
- `set_done`: update `done` and `completed_at` (now when true, NULL when false); return the row; error if id missing.
- `delete`: error if id missing.
- `clear_completed`: delete `done = 1`.
- `open_titles`: first `limit` open titles, newest first, for the prompt.

- [ ] **Step 3: Run the store tests to verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml todos::tests -v`
Expected: PASS.

- [ ] **Step 4: Implement commands and the change event**

Each mutation takes `app: AppHandle` and emits `todos://changed` after the write. Map errors to `String`. Register the commands.

- [ ] **Step 5: Write the failing TodoRow test**

`src/components/TodoRow.test.tsx`:

```tsx
import { render, screen, fireEvent } from "@testing-library/react";
import { test, expect, vi } from "vitest";
import { TodoRow } from "./TodoRow";

const todo = { id: 1, title: "Buy milk", done: false, createdAt: 0, completedAt: null };

test("checkbox toggles the row", () => {
  const onToggle = vi.fn();
  render(<TodoRow todo={todo} onToggle={onToggle} onDelete={() => {}} />);
  fireEvent.click(screen.getByRole("checkbox", { name: /buy milk/i }));
  expect(onToggle).toHaveBeenCalledWith(1, true);
});
```

Run: `npm test -- TodoRow`
Expected: FAIL — module missing.

- [ ] **Step 6: Implement TodoRow and the todos hook/screen**

- `TodoRow` props: `{ todo: Todo; onToggle(id: number, done: boolean): void; onDelete(id: number): void }`. Checkbox with `aria-label={todo.title}`; completed rows use a `done` class with line-through.
- `useTodos`: optimistic — update the local list immediately, call Rust, roll back on error; also refetch on `todos://changed`. Exposes `{ todos, loading, error, add, toggle, remove, clearDone }`.
- `TodosTab`: add input (Enter submits, trim, clear on success), open list, collapsible "Done" section with a "Clear" action, empty state "Nothing on your list.", count badge.

- [ ] **Step 7: Run the frontend test**

Run: `npm test -- TodoRow`
Expected: PASS.

- [ ] **Step 8: Wire the tab into the shell**

Add a `PanelHeader` with tabs Chat / To-dos / Reminders and a settings gear. For now Chat and Reminders render placeholders. Tab changes call `setLastTab(tab)` and load the initial tab from `getPublicConfig().lastTab`. Keep the pill's collapsed status showing "Ask anything". Update the `vi.mock("./api")` object in `App.test.tsx` with `getPublicConfig` and `setLastTab` so the existing test still passes.

- [ ] **Step 9: Verify manually and commit**

Run `npm run tauri dev`; add/toggle/delete/clear to-dos, restart the app, confirm persistence.

```bash
git add -A
git commit -m "feat: persistent to-do list in the notch"
```

---

## Task 4: Reminders, scheduler, and notifications

**Files:**
- Create: `src-tauri/src/reminders.rs`
- Create: `src-tauri/src/commands/reminders.rs`
- Modify: `src-tauri/src/models.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/commands/mod.rs`, `src-tauri/Cargo.toml`
- Create: `src/components/RemindersTab.tsx`, `src/components/ReminderRow.tsx`, `src/hooks/useReminders.ts`
- Create: `src/lib/time.ts`, `src/lib/time.test.ts`
- Create: `src/components/RemindersTab.test.tsx`
- Modify: `src/api.ts`, `src/types.ts`, `src/App.tsx`, styles

**Interfaces:**
- Consumes: `AppState`, `validate::title`, `db`.
- Produces:
  - `Reminder { id, title, due_at_utc, fired_at, done, created_at }`
  - `reminders::{list, add, set_done, delete, due_now, mark_fired, parse_local_in, format_label_in, format_label, upcoming, spawn_scheduler}`
  - `parse_local_datetime(input: &str) -> Result<i64, String>` using `Local`
  - `upcoming(conn: &Connection, now_ms: i64, limit: usize) -> Result<Vec<Reminder>, String>` (not done, due after now, ascending)
  - `spawn_scheduler(app: AppHandle)` — 30 s loop + immediate startup pass
  - Commands: `list_reminders`, `add_reminder(title, local_datetime)`, `set_reminder_done`, `delete_reminder`
  - Event `reminders://changed`
  - TS `Reminder`, API wrappers, `formatDue`, `groupReminders`, `defaultReminderInput`, `nextReminderLabel`

- [ ] **Step 1: Write the failing datetime and due-logic tests**

In `reminders.rs`:

```rust
#[test]
fn parses_local_minute_precision_in_a_fixed_zone() {
    let tz = chrono::FixedOffset::east_opt(7 * 3600).unwrap();
    let ms = parse_local_in("2026-12-02T09:30", tz).unwrap();
    assert_eq!(ms, 1796178600000); // 2026-12-02T02:30:00Z
    assert!(parse_local_in("tomorrow 9", tz).is_err());
}

#[test]
fn rejects_nonexistent_and_ambiguous_dst_times() {
    let tz = chrono_tz::America::New_York;
    assert!(parse_local_in("2026-03-08T02:30", tz).is_err()); // spring forward
    assert!(parse_local_in("2026-11-01T01:30", tz).is_err()); // fall back
}

#[test]
fn due_now_selects_only_unfired_undone_past_due() {
    let (dir, conn) = test_db();
    let past = add_at(&conn, "past", 1_000);
    add_at(&conn, "future", 20_000);
    let done = add_at(&conn, "done", 500);
    set_done(&conn, done.id, true).unwrap();
    let due = due_now(&conn, 5_000).unwrap();
    assert_eq!(due.iter().map(|r| r.id).collect::<Vec<_>>(), vec![past.id]);
    mark_fired(&conn, &[past.id], 5_000).unwrap();
    assert!(due_now(&conn, 6_000).unwrap().is_empty());
    assert!(due_now(&conn, 10_000).unwrap().is_empty()); // past fired; future not due; done excluded
}
```

Also test `format_label_in(9_30am_utc, tz)` contains the local weekday/time.

Run: `cargo test --manifest-path src-tauri/Cargo.toml reminders::tests -v`
Expected: FAIL.

- [ ] **Step 2: Implement reminder storage and time handling**

- `list`: `ORDER BY done ASC, due_at_utc ASC`.
- `add`: validate title, insert with due ms; return row.
- `set_done`: update done, return row.
- `delete`: delete or error.
- `parse_local_in(input, tz)`: parse `%Y-%m-%dT%H:%M` as `NaiveDateTime`; convert with `.single()`; **error** on ambiguous/nonexistent DST times with "That local time doesn't exist or is ambiguous; pick another."
- `parse_local_datetime`: calls `parse_local_in(input, Local)` and converts to UTC ms.
- `due_now(now_ms)`: `due_at_utc <= ? AND fired_at IS NULL AND done = 0`.
- `upcoming(now_ms, limit)`: `done = 0 AND due_at_utc > ?` ordered by due ascending.
- `mark_fired(ids, now_ms)`: one transaction updating `fired_at` where it is still NULL.
- `format_label_in(due_at_utc, tz)`: local `%a %H:%M` for within 7 days, else `%b %-d, %H:%M`; `format_label` is the `Local` wrapper. Test `format_label_in` with the same fixed `+07:00` offset and assert it contains `Wed 09:30`.

- [ ] **Step 3: Run the reminder tests to verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml reminders::tests -v`
Expected: PASS.

- [ ] **Step 4: Implement commands and notifications**

- `add_reminder(title, local_datetime)` parses local time and returns the row.
- Every mutation emits `reminders://changed`.
- `spawn_scheduler`: loop forever, tick immediately then `sleep(30s)`. On each tick: `due_now`, `mark_fired`, then for each send `app.notification().builder().title("Reminder").body(&r.title).show()`, and emit `reminders://changed` if any fired. Log notification errors; never crash the loop. Never hold the DB guard while emitting.
- Initialize `tauri_plugin_notification::init()` in the builder and call `spawn_scheduler` in setup.

- [ ] **Step 5: Write the failing frontend time tests**

`src/lib/time.test.ts`:

```ts
import { formatDue, groupReminders, defaultReminderInput, nextReminderLabel } from "./time";
import type { Reminder } from "../types";

const now = new Date(2026, 11, 1, 16, 0).getTime();
const at = (d: Date) => d.getTime();

test("formats today, tomorrow, and overdue in local time", () => {
  expect(formatDue(at(new Date(2026, 11, 1, 18, 30)), now)).toBe("Today 18:30");
  expect(formatDue(at(new Date(2026, 11, 2, 9, 0)), now)).toBe("Tomorrow 09:00");
  expect(formatDue(at(new Date(2026, 11, 1, 15, 0)), now)).toBe("Overdue · 15:00");
});

test("groups overdue, today, upcoming", () => {
  const r = (id: number, due: Date): Reminder => ({
    id, title: `r${id}`, dueAtUtc: due.getTime(), firedAt: null, done: false, createdAt: 0,
  });
  const groups = groupReminders(
    [r(1, new Date(2026, 11, 1, 15, 0)), r(2, new Date(2026, 11, 1, 20, 0)), r(3, new Date(2026, 11, 3, 9, 0))],
    now,
  );
  expect(groups.overdue.map((x) => x.id)).toEqual([1]);
  expect(groups.today.map((x) => x.id)).toEqual([2]);
  expect(groups.upcoming.map((x) => x.id)).toEqual([3]);
});

test("default reminder input is the next hour", () => {
  expect(defaultReminderInput(new Date(2026, 11, 1, 16, 25))).toBe("2026-12-01T17:00");
});

test("pill shows the soonest reminder within 24 hours", () => {
  const now = new Date(2026, 11, 1, 9, 0).getTime();
  const soon: Reminder = {
    id: 1, title: "Stretch", dueAtUtc: new Date(2026, 11, 1, 10, 30).getTime(),
    firedAt: null, done: false, createdAt: 0,
  };
  expect(nextReminderLabel([soon], now)).toBe("Next: Stretch · 10:30");
  expect(nextReminderLabel([], now)).toBe("Ask anything");
});
```

Run: `npm test -- time`
Expected: FAIL.

- [ ] **Step 6: Implement time helpers**

- `formatDue(dueMs, nowMs)`: overdue if due < now and not same-minute; "Today HH:mm", "Tomorrow HH:mm", weekday within 7 days, else "Mon D, HH:mm". Use 24-hour local time with 2-digit minutes.
- `groupReminders(list, nowMs)`: done items excluded upstream; split overdue/today/upcoming, sorted by due.
- `defaultReminderInput(now)`: next top of the hour as `YYYY-MM-DDTHH:mm` local.
- `nextReminderLabel(reminders, nowMs)`: earliest not-done reminder with `dueAtUtc` in `[now, now + 24h]` → `Next: <title> · HH:mm`; otherwise `Ask anything`.

- [ ] **Step 7: Implement RemindersTab and ReminderRow**

- Add form: title input + `datetime-local` defaulting to `defaultReminderInput(new Date())`, Enter or button submits.
- Groups with headings Overdue / Today / Upcoming; overdue times in red; row checkbox marks done; delete on hover; empty state.
- The screen refetches on `reminders://changed` and on mount.

- [ ] **Step 8: Write and run the RemindersTab component test**

```tsx
import { render, screen, fireEvent } from "@testing-library/react";
import { test, expect, vi } from "vitest";
import { RemindersTab } from "./RemindersTab";

const now = new Date(2026, 11, 1, 16, 0).getTime();
const overdue = {
  id: 1, title: "Stretch", dueAtUtc: now - 60_000, firedAt: null, done: false, createdAt: 0,
};

test("groups overdue items and toggles them", () => {
  const onToggle = vi.fn();
  render(
    <RemindersTab
      reminders={[overdue]} now={now} loading={false} error={null}
      onAdd={vi.fn()} onToggle={onToggle} onDelete={vi.fn()}
    />,
  );
  expect(screen.getByText("Overdue")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("checkbox", { name: /stretch/i }));
  expect(onToggle).toHaveBeenCalledWith(1, true);
});
```

Run: `npm test -- RemindersTab`
Expected: PASS.

- [ ] **Step 9: Show the next reminder in the collapsed pill**

`App` loads reminders on mount, listens to `reminders://changed`, and renders `nextReminderLabel(reminders, Date.now())` as the pill status (falling back to "Ask anything"). Keep the spark glyph. Update the `App.test.tsx` api mock with `listReminders` and `onRemindersChanged`.

- [ ] **Step 10: Verify notification behavior manually and commit**

Run the app, add a reminder one minute in the future, check that a desktop notification appears (both with the notch focused and unfocused), that it is not duplicated after 30 s, and that restarting the app over an overdue reminder fires it once.

```bash
git add -A
git commit -m "feat: reminders with scheduled desktop notifications"
```

---

## Task 5: OpenRouter streaming backend

**Files:**
- Create: `src-tauri/src/messages.rs`
- Create: `src-tauri/src/chat/mod.rs`, `sse.rs`, `openrouter.rs`, `prompt.rs`
- Create: `src-tauri/src/commands/chat.rs` (chat send/cancel/messages only; tools in Task 7)
- Modify: `src-tauri/src/state.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/commands/mod.rs`, `src-tauri/src/models.rs`, `src-tauri/Cargo.toml`
- Test: inline module tests

**Interfaces:**
- Consumes: `AppState`, config, DB, `open_titles`, `reminders::upcoming`.
- Produces:
  - `Message { id, role, content, created_at }`
  - `messages::{list, append, clear, recent_context}`
  - `SseDecoder::push(&mut self, chunk: &[u8]) -> Vec<String>` (SSE `data:` payloads, including `[DONE]`)
  - `openrouter::{build_body, stream_completion, friendly_http_error, ToolCallAccumulator}`
  - `prompt::system_prompt(now: DateTime<FixedOffset>, todos: &[String], reminders: &[(String, i64)]) -> String`
  - Commands: `send_chat(content)`, `cancel_chat()`, `list_messages()`, `new_chat()`
  - Events `chat://delta { text }`, `chat://done { cancelled }`, `chat://error { message }`
  - AppState gains `http: reqwest::Client`, `streaming: AtomicBool`, `chat_cancel: Mutex<Option<CancellationToken>>`

- [ ] **Step 1: Add streaming dependencies**

```toml
reqwest = { version = "0.12", default-features = false, features = ["json", "stream", "rustls-tls"] }
futures-util = "0.3"
tokio = { version = "1", features = ["time", "sync", "macros"] }
tokio-util = "0.7"
log = "0.4"
env_logger = "0.11"
```

Initialize `env_logger` once in `run()`.

- [ ] **Step 2: Write the failing SSE decoder tests**

In `chat/sse.rs`:

```rust
#[test]
fn decodes_events_split_across_chunks_and_crlf() {
    let mut d = SseDecoder::default();
    assert_eq!(d.push(b"data: {\"a\":1}\n\ndata: {\"b\""), vec!["{\"a\":1}".to_string()]);
    assert_eq!(d.push(b":2}\r\n\r\n"), vec!["{\"b\":2}".to_string()]);
}

#[test]
fn passes_through_done_and_ignores_other_fields() {
    let mut d = SseDecoder::default();
    assert_eq!(d.push(b"event: message\nid: 7\ndata: [DONE]\n\n"), vec!["[DONE]".to_string()]);
}

#[test]
fn holds_an_incomplete_event_until_its_terminator() {
    let mut d = SseDecoder::default();
    assert!(d.push(b"data: {\"par").is_empty());
    assert_eq!(d.push(b"tial\":true}\n\n"), vec!["{\"partial\":true}".to_string()]);
}

#[test]
fn keeps_multibyte_utf8_split_across_chunks() {
    let mut d = SseDecoder::default();
    let all = "data: {\"t\":\"é\"}\n\n".as_bytes();
    let cut = all.iter().position(|&b| b == 0xC3).unwrap() + 1;
    assert!(d.push(&all[..cut]).is_empty());
    assert_eq!(d.push(&all[cut..]), vec!["{\"t\":\"é\"}".to_string()]);
}
```

Run: `cargo test --manifest-path src-tauri/Cargo.toml chat::sse::tests -v`
Expected: FAIL.

- [ ] **Step 3: Implement SseDecoder**

Accumulate raw bytes in a `Vec<u8>`; find the earliest complete event terminator (`\n\n` or `\r\n\r\n`) on the byte buffer; decode only complete event slices to UTF-8 (partial multibyte characters stay in the buffer). For each event take all lines beginning `data:` (strip one optional space), join with `\n`; skip empty payloads. Keep the remainder buffered.

- [ ] **Step 4: Write the failing message-store and prompt tests**

`messages.rs`:

```rust
#[test]
fn context_keeps_last_24_excludes_notes_and_orders_oldest_first() {
    let (dir, conn) = test_db();
    for i in 0..40 {
        append(&conn, if i % 5 == 0 { "note" } else { "user" }, &format!("m{i}")).unwrap();
    }
    let ctx = recent_context(&conn, 24).unwrap();
    assert_eq!(ctx.len(), 24);
    assert!(ctx.iter().all(|m| m.role != "note"));
    let ids: Vec<i64> = ctx.iter().map(|m| m.id).collect();
    assert!(ids.windows(2).all(|w| w[0] < w[1]));
}
```

`chat/prompt.rs`:

```rust
#[test]
fn prompt_includes_local_time_and_open_items_but_not_notes() {
    let now = chrono::FixedOffset::east_opt(7 * 3600).unwrap()
        .with_ymd_and_hms(2026, 12, 1, 16, 21, 0).unwrap();
    let p = system_prompt(now, &["Buy milk".into()], &[("Call dentist".into(), 1_796_178_600_000)]);
    assert!(p.contains("UTC+07:00"));
    assert!(p.contains("Buy milk"));
    assert!(p.contains("Call dentist"));
    assert!(!p.to_lowercase().contains("role: note"));
}
```

Run: `cargo test --manifest-path src-tauri/Cargo.toml messages::tests -v` and `cargo test --manifest-path src-tauri/Cargo.toml chat::prompt::tests -v`
Expected: FAIL.

- [ ] **Step 5: Implement messages, context, and the system prompt**

- `messages::append(role, content)` uses `now_ms()`; `list` returns the last 100 ascending; `clear` deletes all.
- `recent_context` selects the newest 24 with `role IN ('user','assistant')`, then returns them oldest-first.
- System prompt must state: concise desktop assistant; current local date/time and UTC offset; use the provided to-dos and reminders; when the user asks to create something, call a tool and never claim it was created (confirmation follows); answer "what's on my plate" from the snapshot. Include at most 20 todos and 10 upcoming reminders.
- `Local::now().fixed_offset()` is used in production; tests pass a fixed offset.

- [ ] **Step 6: Write the failing OpenRouter body/error tests**

`chat/openrouter.rs`:

```rust
#[test]
fn body_is_openrouter_compatible() {
    let body = build_body("anthropic/claude-haiku-5.5", &[
        ChatMessage { role: "system".into(), content: "sys".into() },
        ChatMessage { role: "user".into(), content: "hi".into() },
    ], &[]);
    assert_eq!(body["model"], "anthropic/claude-haiku-5.5");
    assert_eq!(body["stream"], true);
    assert_eq!(body["messages"][1]["role"], "user");
}

#[test]
fn maps_common_http_failures_to_advice() {
    assert!(friendly_http_error(401, "").contains("API key"));
    assert!(friendly_http_error(402, "").contains("credits"));
    assert!(friendly_http_error(429, "").contains("rate"));
    assert!(friendly_http_error(500, "boom").contains("boom"));
}
```

Run: `cargo test --manifest-path src-tauri/Cargo.toml chat::openrouter::tests -v`
Expected: FAIL.

- [ ] **Step 7: Write the failing tool-call accumulator test**

In `chat/openrouter.rs`:

```rust
#[test]
fn merges_tool_call_fragments_by_index() {
    let mut a = ToolCallAccumulator::default();
    a.push(0, Some("call_1"), Some("add_reminder"), Some("{\"title\":\"Call "));
    a.push(0, None, None, Some("dentist\",\"local_datetime\":\"2030-01-02T09:00\"}"));
    let calls = a.finish();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].name, "add_reminder");
    assert_eq!(
        calls[0].arguments,
        "{\"title\":\"Call dentist\",\"local_datetime\":\"2030-01-02T09:00\"}"
    );
}
```

Run: `cargo test --manifest-path src-tauri/Cargo.toml chat::openrouter::tests -v`
Expected: FAIL.

- [ ] **Step 8: Implement the tool-call accumulator**

`ToolCallAccumulator` keeps `BTreeMap<usize, ToolCall>`; `push(index, id, name, args_fragment)` merges the first non-empty id/name and appends argument fragments; `finish()` returns calls in index order as `Vec<ToolCall { id, name, arguments }>`.

- [ ] **Step 9: Implement request building and streaming**

- `build_body(model, messages, tools)` returns JSON with `model`, `messages`, `stream: true`, `tools` (omit when empty), and `usage: { include: true }` omitted for now.
- `stream_completion(client, key, model, messages, tools, cancel, on_delta) -> Result<StreamOutcome, String>`:
  - `POST https://openrouter.ai/api/v1/chat/completions`, headers `Authorization: Bearer <key>`, `Content-Type: application/json`, `X-Title: Notch`.
  - If status is not success: read the body and return `friendly_http_error(status, body)`.
  - Iterate `resp.bytes_stream()` with `StreamExt`; feed raw bytes to `SseDecoder`; parse complete payloads.
  - For each parsed payload except `[DONE]`, parse JSON; extract `choices[0].delta.content` and call `on_delta(&text)`; feed `delta.tool_calls` into `ToolCallAccumulator`.
  - On `[DONE]` or EOF, `finish()` the accumulator into `StreamOutcome`.
  - Use `tokio::select!` against `cancel.cancelled()`; on cancel return `StreamOutcome` with `cancelled: true`.
  - `StreamOutcome { text: String, tool_calls: Vec<ToolCall>, cancelled: bool }`.
  - Ignore malformed individual events (log at debug) rather than killing the stream; a malformed JSON that never terminates still ends at EOF.

- [ ] **Step 10: Implement send/cancel/messages commands**

`send_chat(app, content)` is a sync command:

1. Trim content; reject empty and >4000 chars.
2. If `streaming` is true, return "A reply is already streaming."
3. Read key (error "Add your OpenRouter key in Settings.") and model from config.
4. Append the user message; build context + system prompt; append the new user turn.
5. Set `streaming = true`; create a `CancellationToken`; store it.
6. Spawn an async task: call `stream_completion`; on each delta emit `chat://delta`; persist the accumulated assistant text at the end if non-empty; emit `chat://done { cancelled }` or `chat://error { message }`; clear streaming/cancel; if cancelled, keep partial text persisted.
7. Return `()` immediately.

`cancel_chat` triggers the stored token (no-op if idle). `new_chat` clears messages and pending actions (Task 7). `list_messages` returns `messages::list`.

- [ ] **Step 11: Run the Rust suite and commit**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS.

```bash
git add -A
git commit -m "feat: openrouter streaming chat backend"
```

---

## Task 6: Chat UI

**Files:**
- Create: `src/components/ChatTab.tsx`, `MessageList.tsx`, `Composer.tsx`, `Markdown.tsx`
- Create: `src/hooks/useChat.ts`
- Create: `src/components/Markdown.test.tsx`, `src/components/Composer.test.tsx`, `src/components/ChatTab.test.tsx`
- Create: `src-tauri/src/links.rs`, `src-tauri/src/commands/links.rs`
- Modify: `src/api.ts`, `src/types.ts`, `src/App.tsx`, `src/styles/chat.css`, `src-tauri/src/lib.rs`, `src-tauri/src/commands/mod.rs`, `src-tauri/Cargo.toml`

**Interfaces:**
- Consumes: chat commands/events from Task 5, `PublicConfig`.
- Produces:
  - `Message { id, role, content, createdAt }` TS type
  - `listMessages`, `sendChat`, `cancelChat`, `newChat`, `onChatDelta`, `onChatDone`, `onChatError`, `openExternal`
  - `Markdown({ content, onOpenLink? })`, `Composer({ disabled, streaming, onSend, onStop })`
  - `useChat(): { messages, draft, streaming, error, send, stop, clear }`
  - `links::validate_external_url(url: &str) -> Result<(), String>`; command `open_external(url)`

- [ ] **Step 1: Write the failing Markdown sanitization test**

```tsx
import { render } from "@testing-library/react";
import { test, expect } from "vitest";
import { Markdown } from "./Markdown";

test("renders markdown but strips scripts and event handlers", () => {
  const { container } = render(
    <Markdown content={'<img src=x onerror="alert(1)"><script>alert(1)</script>**hi** [x](javascript:alert(1))'} />,
  );
  expect(container.querySelector("script")).toBeNull();
  expect(container.querySelector("img")?.getAttribute("onerror")).toBeNull();
  expect(container.innerHTML).toContain("<strong>hi</strong>");
  expect(container.querySelector('a[href^="javascript:"]')).toBeNull();
});
```

Run: `npm test -- Markdown`
Expected: FAIL.

- [ ] **Step 2: Implement Markdown**

Use `marked.parse(content, { async: false, breaks: true, gfm: true })` and `DOMPurify.sanitize(html, { USE_PROFILES: { html: true } })`; render with `dangerouslySetInnerHTML`. Delegate clicks on anchors: prevent default and call `onOpenLink(href)` only for `http:`/`https:` URLs.

Run: `npm test -- Markdown`
Expected: PASS.

- [ ] **Step 3: Write the failing Composer test**

```tsx
import { render, screen, fireEvent } from "@testing-library/react";
import { test, expect, vi } from "vitest";
import { Composer } from "./Composer";

test("Enter sends, Shift+Enter does not", () => {
  const onSend = vi.fn();
  render(<Composer disabled={false} streaming={false} onSend={onSend} onStop={() => {}} />);
  const box = screen.getByPlaceholderText(/ask anything/i);
  fireEvent.change(box, { target: { value: "hello" } });
  fireEvent.keyDown(box, { key: "Enter", shiftKey: true });
  expect(onSend).not.toHaveBeenCalled();
  fireEvent.keyDown(box, { key: "Enter" });
  expect(onSend).toHaveBeenCalledWith("hello");
});
```

Run: `npm test -- Composer`
Expected: FAIL.

- [ ] **Step 4: Implement Composer**

Auto-growing textarea (max ~5 rows), placeholder "Ask anything…", Enter sends (Shift+Enter newline), send button when idle, stop button while streaming, disabled when no key? Keep disabled only during streaming/missing; ChatTab handles key setup. Clear on successful send (the hook returns confirmed success or throws).

- [ ] **Step 5: Implement the chat hook and screen**

- `useChat` loads messages on mount; listens to `chat://delta`, `chat://done`, `chat://error`; maintains `draft` (assistant streaming text) separate from persisted messages; on done reloads messages and clears draft; on error reloads messages and clears draft (the backend may have persisted partial text); stop calls `cancelChat`; clear calls `newChat`.
- `ChatTab`: empty state with greeting and three example prompts that populate the composer; message list; action cards slot (Task 7); error banner with dismiss; missing-key setup card with an "Open settings" button.
- Assistant messages render Markdown with `onOpenLink` calling `openExternal`; user messages plain text; `note` messages as small centered chips.
- Auto-scroll to bottom on new content unless the user scrolled up.

- [ ] **Step 6: Write and run the ChatTab test**

```tsx
import { render, screen, fireEvent } from "@testing-library/react";
import { test, expect, vi } from "vitest";
import { ChatTab } from "./ChatTab";
import type { Message } from "../types";

const base = {
  messages: [] as Message[], draft: "", streaming: false, error: null, hasKey: true,
  onSend: vi.fn(), onStop: vi.fn(), onClear: vi.fn(), onOpenSettings: vi.fn(),
  proposals: [], onConfirm: vi.fn(), onCancel: vi.fn(), onOpenLink: vi.fn(),
};

test("an example prompt fills the composer", () => {
  render(<ChatTab {...base} />);
  fireEvent.click(screen.getByRole("button", { name: /remind me to/i }));
  expect(screen.getByPlaceholderText(/ask anything/i)).toHaveValue("Remind me to ");
});

test("a note renders as a chip", () => {
  render(<ChatTab {...base} messages={[
    { id: 1, role: "note", content: "Reminder added: Stretch", createdAt: 0 },
  ]} />);
  expect(screen.getByText(/reminder added: stretch/i)).toHaveClass("note-chip");
});
```

Pass messages and callbacks directly to `MessageList`/`ChatTab` props to keep the test Tauri-free. `ChatTab` must render the composer with a ref so example prompts can populate it.

Run: `npm test -- ChatTab`
Expected: PASS.

- [ ] **Step 7: Write the failing URL allow-list test**

`src-tauri/src/links.rs`:

```rust
#[test]
fn external_urls_must_be_http_or_https() {
    assert!(validate_external_url("https://openrouter.ai/keys").is_ok());
    assert!(validate_external_url("http://example.com").is_ok());
    assert!(validate_external_url("file:///etc/passwd").is_err());
    assert!(validate_external_url("javascript:alert(1)").is_err());
}
```

Run: `cargo test --manifest-path src-tauri/Cargo.toml links::tests -v`
Expected: FAIL.

- [ ] **Step 8: Implement `open_external`**

Add `url = "2"` to Cargo, initialize `tauri_plugin_opener::init()` in the builder, implement `validate_external_url` with `url::Url` (only `http`/`https`), and the command:

```rust
#[tauri::command]
pub fn open_external(app: tauri::AppHandle, url: String) -> Result<(), String> {
    crate::links::validate_external_url(&url)?;
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}
```

Register the command. In `ChatTab`, pass `onOpenLink={openExternal}` to Markdown.

Run: `cargo test --manifest-path src-tauri/Cargo.toml links::tests -v`
Expected: PASS.

- [ ] **Step 9: Verify streaming manually**

Add a temporary key to the config file or wait for Task 8; run the app, ask "Say hello in five words", confirm tokens appear progressively, stop mid-stream works, "New chat" clears, and the history survives a restart.

- [ ] **Step 10: Commit**

```bash
git add -A
git commit -m "feat: streaming chat interface with markdown"
```

---

## Task 7: AI-created items with confirmation

**Files:**
- Create: `src-tauri/src/chat/tools.rs`, `src-tauri/src/chat/actions.rs`
- Modify: `src-tauri/src/chat/mod.rs`, `openrouter.rs`, `prompt.rs`, `commands/chat.rs`, `state.rs`, `lib.rs`
- Create: `src/components/ActionCard.tsx`, `src/components/ActionCard.test.tsx`
- Modify: `src/hooks/useChat.ts`, `src/components/ChatTab.tsx`, `src/types.ts`, `src/api.ts`, `src/styles/chat.css`

**Interfaces:**
- Consumes: `StreamOutcome.tool_calls`, `validate::title`, `parse_local_datetime`, `todos::add`, `reminders::add`, `messages::append`.
- Produces:
  - `ActionKind { AddTodo, AddReminder }` (wire `addTodo` / `addReminder`)
  - `ActionProposal { id, kind, title, due_at_local: Option<String>, label }`
  - `tools::{definitions() -> serde_json::Value, validate(name, args) -> Result<ValidatedAction, String>}`
  - `actions::{PendingActions, apply}` where `PendingActions::insert(&self, p)` and `take(&self, id) -> Option<ActionProposal>`
  - Commands: `confirm_action(id) -> Message`, `cancel_action(id)`
  - Event `chat://actions { proposals: ActionProposal[] }`
  - `ActionCard({ proposal, onConfirm, onCancel, busy })`
  - AppState gains `pending_actions: PendingActions`

- [ ] **Step 1: Write the failing tool validation tests**

```rust
#[test]
fn validates_add_todo_and_trims() {
    let a = validate("add_todo", r#"{"title":"  Buy milk "}"#).unwrap();
    assert_eq!(a.title, "Buy milk");
    assert!(a.due_at_local.is_none());
}

#[test]
fn validates_add_reminder_and_rejects_bad_input() {
    let a = validate("add_reminder", r#"{"title":"Call dentist","local_datetime":"2030-01-02T09:00"}"#).unwrap();
    assert_eq!(a.title, "Call dentist");
    assert_eq!(a.due_at_local.as_deref(), Some("2030-01-02T09:00"));
    assert!(validate("add_reminder", r#"{"title":"No time"}"#).is_err());
    assert!(validate("add_reminder", r#"{"title":"Bad","local_datetime":"tomorrow"}"#).is_err());
    assert!(validate("delete_everything", "{}").is_err());
}
```

Run: `cargo test --manifest-path src-tauri/Cargo.toml chat::tools::tests -v`
Expected: FAIL.

- [ ] **Step 2: Implement tool definitions and validation**

OpenAI-compatible schema for `add_todo` and `add_reminder`, both `additionalProperties: false`. Validation parses JSON, validates title, parses the local datetime with `parse_local_datetime` (future-dated is not required; past reminders are allowed and will fire on the next tick), and returns `ValidatedAction { kind, title, due_at_local, due_at_utc }`.

- [ ] **Step 3: Run the tool tests and the new prompt test**

Add to `prompt.rs`: the system prompt mentions both tools and states "never say it is created; the user must confirm." Test that the prompt contains `add_todo` and `add_reminder`.

Run: `cargo test --manifest-path src-tauri/Cargo.toml chat::tools::tests -v` and `cargo test --manifest-path src-tauri/Cargo.toml chat::prompt::tests -v`
Expected: PASS.

- [ ] **Step 4: Write the failing action-store tests**

```rust
#[test]
fn a_proposal_can_only_be_taken_once() {
    let store = PendingActions::default();
    store.insert(ActionProposal { id: "a1".into(), ..sample_todo_proposal() });
    assert!(store.take("a1").is_some());
    assert!(store.take("a1").is_none());
}

#[test]
fn applying_a_reminder_writes_the_row_and_a_note() {
    let (dir, conn) = test_db();
    let proposal = sample_reminder_proposal(1_800_000_000_000);
    let note = apply(&conn, &proposal).unwrap();
    assert_eq!(note.role, "note");
    assert!(note.content.contains("Reminder added"));
    assert_eq!(crate::reminders::list(&conn).unwrap().len(), 1);
}
```

Run: `cargo test --manifest-path src-tauri/Cargo.toml chat::actions::tests -v`
Expected: FAIL.

- [ ] **Step 5: Implement pending actions and apply**

- `PendingActions` wraps `Mutex<HashMap<String, ActionProposal>>`.
- `apply(conn, proposal)` dispatches to `todos::add` or `reminders::add` and appends a `note` message (`"To-do added: …"` / `"Reminder added: … · <label>"`); returns the note.
- Proposals get `id = Uuid::new_v4().to_string()`, `label = title` for to-dos and `reminders::format_label(due_at_utc)` for reminders.
- The Tauri layer inserts proposals after validation and emits `chat://actions`; `confirm_action` takes (removing it), applies, emits `todos://changed` or `reminders://changed`, and returns the note; a second call returns `"That action was already handled."`; `cancel_action` removes silently.
- `send_chat`: pass `tools::definitions()` into the request; after the stream ends, validate each tool call (max 5), store proposals, emit `chat://actions` before `chat://done`. Invalid tools are dropped and logged; the assistant text still shows.
- Ensure the prompt snapshot is built before the user message is added, so it reflects the list as of the question.

- [ ] **Step 6: Run Rust tests**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS.

- [ ] **Step 7: Write the failing ActionCard test**

```tsx
import { render, screen, fireEvent } from "@testing-library/react";
import { test, expect, vi } from "vitest";
import { ActionCard } from "./ActionCard";

const reminder = {
  id: "a1", kind: "addReminder" as const, title: "Call dentist",
  dueAtLocal: "2030-01-02T09:00", label: "Call dentist · Wed 09:00",
};

test("shows the proposal and confirms it", () => {
  const onConfirm = vi.fn();
  render(<ActionCard proposal={reminder} busy={false} onConfirm={onConfirm} onCancel={() => {}} />);
  expect(screen.getByText("Call dentist")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: /confirm/i }));
  expect(onConfirm).toHaveBeenCalledWith("a1");
});
```

Run: `npm test -- ActionCard`
Expected: FAIL.

- [ ] **Step 8: Implement ActionCard and wire it into chat**

- Card copy: "Add to-do" / "Add reminder", the title, the human label for reminders, Confirm and Cancel buttons, busy state disabling both.
- `useChat` listens to `chat://actions`, keeps `proposals`, `confirm(id)` calls `confirmAction`, appends the returned note to messages, removes the card, and refreshes list data via the change events; `cancel(id)` removes locally and calls Rust.
- Clear proposals when a new message is sent, on new chat, and on app reload — **not** on `chat://done`, because `chat://actions` is emitted just before done.

- [ ] **Step 9: Verify the full assistant flow manually**

With a key set: type "remind me to call the dentist tomorrow at 9". Expect the assistant reply plus a confirmation card; Confirm → note chip + reminder in the Reminders tab + one notification at the due time; Cancel → nothing created. Repeat with "add milk to my list". Confirm twice quickly → only one row.

- [ ] **Step 10: Commit**

```bash
git add -A
git commit -m "feat: AI-created todos and reminders with confirmation"
```

---

## Task 8: Settings and model picker

**Files:**
- Create: `src-tauri/src/commands/models.rs` (or extend `commands/chat.rs`)
- Create: `src-tauri/src/models_cache.rs` (or inside `chat/openrouter.rs`)
- Create: `src/components/SettingsTab.tsx`, `src/lib/models.ts`, `src/lib/models.test.ts`
- Create: `src/components/SettingsTab.test.tsx`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/src/state.rs`, `src-tauri/src/commands/mod.rs`, `src/api.ts`, `src/types.ts`, `src/App.tsx`, styles
- Test: inline Rust model-parsing tests

**Interfaces:**
- Consumes: config commands, `ConfigFile`, `AppState`, `open_external` (Task 6).
- Produces:
  - `ModelInfo { id, name, context_length, prompt_price, completion_price }`
  - `fetch_models() -> Vec<ModelInfo>` (Rust proxy, 1 h cache)
  - `save_model(model) -> PublicConfig`
  - `formatPrice(perToken: string) -> string`
  - `SettingsTab({ config, models, onSaveKey, onClearKey, onSaveModel, ... })`

- [ ] **Step 1: Write the failing model-list parsing test**

Use a small fixture with one tool-capable model, one non-tool model, and pricing strings:

```rust
#[test]
fn keeps_only_tool_capable_models_and_reads_prices() {
    let json = r#"{"data":[
      {"id":"a/with-tools","name":"With Tools","context_length":100000,
       "supported_parameters":["tools","temperature"],
       "pricing":{"prompt":"0.0000001","completion":"0.0000005"}},
      {"id":"b/no-tools","name":"No Tools","context_length":8000,
       "supported_parameters":["temperature"],
       "pricing":{"prompt":"0","completion":"0"}}
    ]}"#;
    let models = parse_models(json).unwrap();
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].id, "a/with-tools");
    assert_eq!(models[0].prompt_price, "0.0000001");
}
```

Run: `cargo test --manifest-path src-tauri/Cargo.toml models_cache::tests -v`
Expected: FAIL.

- [ ] **Step 2: Implement model fetching**

`GET https://openrouter.ai/api/v1/models` with a 10 s timeout; parse `data[]`; keep models whose `supported_parameters` contains `"tools"`; fall back to including all models if the field is absent everywhere; sort by name; cache in `AppState.models_cache: Mutex<Option<ModelsCache { at: Instant, models: Vec<ModelInfo> }>>` for 3600 s. No API key required.

- [ ] **Step 3: Run Rust tests**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS.

- [ ] **Step 4: Write the failing price-formatting test**

`src/lib/models.test.ts`:

```ts
import { expect, test } from "vitest";
import { formatPrice } from "./models";

test("formats per-token prices per million with two decimals", () => {
  expect(formatPrice("0.0000001")).toBe("$0.10 / 1M");
  expect(formatPrice("0.0000005")).toBe("$0.50 / 1M");
  expect(formatPrice("0.000000003")).toBe("$0.003 / 1M");
});
```

Run: `npm test -- models`
Expected: FAIL.

- [ ] **Step 5: Implement formatPrice and SettingsTab**

- Format: `perToken * 1e6`, trim trailing zeros but keep at least two decimals up to four significant decimals; the three assertions above are the spec.
- Settings: API key field (password) with Save/Clear and "key set" indicator; model search input + listbox showing name and price; autostart toggle arrives in Task 9 (leave the slot); hotkey shown read-only; "Get a key" opens `https://openrouter.ai/keys` through `openExternal`.
- Saving the key displays a neutral confirmation; none of the saved key is echoed back.

- [ ] **Step 6: Write and run the SettingsTab test**

Test that entering a key and clicking Save calls `onSaveKey("sk-or-new")`, and that when `hasKey` is true the placeholder says "Key saved" and no key value is rendered.

Run: `npm test -- SettingsTab`
Expected: PASS.

- [ ] **Step 7: Verify with a real key and commit**

Settings → paste an OpenRouter key → Chat asks a question → streamed answer. Model picker shows live models; selecting another model persists across restart.

```bash
git add -A
git commit -m "feat: settings and openrouter model picker"
```

---

## Task 9: Tray, global shortcut, autostart, and display changes

**Files:**
- Create: `src-tauri/src/desktop.rs`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/src/state.rs`, `src-tauri/src/window.rs`, `src-tauri/src/commands/config.rs`, `src-tauri/src/commands/mod.rs`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`
- Modify: `src/App.tsx`, `src/components/SettingsTab.tsx`, `src/api.ts`
- Modify: `src-tauri/src/window.rs` (shortcut-policy test)

**Interfaces:**
- Consumes: `window::set_expanded`, `AppState`, `config`.
- Produces:
  - `desktop::{setup_tray, register_shortcut, apply_autostart}`
  - `window::shortcut_action(expanded: bool, focused: bool) -> ShortcutAction` (`Expand`, `Collapse`, `Refocus`)
  - Command `set_launch_at_login(enabled) -> PublicConfig`
  - Tray menu ids `open`, `settings`, `quit`
  - Event `notch://focus-chat`, `notch://open-settings`

- [ ] **Step 1: Write the failing shortcut-policy test**

```rust
#[test]
fn shortcut_expands_when_hidden_and_refocuses_when_open_elsewhere() {
    assert_eq!(shortcut_action(false, false), ShortcutAction::Expand);
    assert_eq!(shortcut_action(true, false), ShortcutAction::Refocus);
    assert_eq!(shortcut_action(true, true), ShortcutAction::Collapse);
}
```

Run: `cargo test --manifest-path src-tauri/Cargo.toml window::tests -v`
Expected: FAIL.

- [ ] **Step 2: Implement the policy and the global shortcut**

Add `tauri-plugin-global-shortcut = "2"`. In setup, register the plugin with `Builder::new().with_shortcuts(["ctrl+shift+space"])` and a handler that dispatches `shortcut_action`:

- `Expand` → `set_expanded(true)` + focus window + emit `notch://focus-chat`.
- `Refocus` → focus window + emit `notch://focus-chat` (stay open).
- `Collapse` → `set_expanded(false)`.

Log registration failure and continue (click still works).

- [ ] **Step 3: Implement the tray**

`tauri = { version = "2.13", features = ["tray-icon"] }`. Build a tray icon from `app.default_window_icon()`, menu with **Open**, **Settings**, **Quit**:

- Open → expand + focus.
- Settings → expand + emit `notch://open-settings`.
- Quit → `app.exit(0)`.
- Left-click the tray toggles the notch. If Cinnamon's AppIndicator tray does not deliver left-click events, the menu's **Open** item covers it.

- [ ] **Step 4: Implement autostart**

Add `tauri-plugin-autostart = "2"` with `Builder::new().build()`. On setup, if `cfg!(not(debug_assertions))`, apply `config.launch_at_login` via `app.autolaunch().enable()/disable()`; in dev, log "autostart skipped in dev". `set_launch_at_login` saves the config always and applies only in release. Wire the Settings toggle.

- [ ] **Step 5: Warn once when launched on Wayland**

In setup, if `XDG_SESSION_TYPE` equals `wayland` or `WAYLAND_DISPLAY` is set, log a warning and send one notification: "Notch is built for X11 — window pinning may not work on Wayland." Do not attempt workarounds.

- [ ] **Step 6: Recenter on display/scale changes**

In the window event handler, on `WindowEvent::ScaleFactorChanged { .. }` call `window::apply(&app, current_expanded)`. Keep `y = 0`. Do not react to `Moved` (the animation itself moves the window).

- [ ] **Step 7: Handle `notch://focus-chat` and `notch://open-settings` in React**

`App` listens: focus-chat selects the Chat tab (or keeps the current tab but focuses the composer — spec says opens chat); open-settings selects Settings. Both after expansion. Update the `App.test.tsx` api mock with the two new listener wrappers.

- [ ] **Step 8: Run the tests and manual checklist**

Run: `cargo test --manifest-path src-tauri/Cargo.toml && npm test`
Expected: PASS.

Manual:

1. `Ctrl+Shift+Space` expands from any workspace and focuses the composer.
2. Pressing it while expanded and focused collapses; while expanded and unfocused it refocuses without collapsing.
3. Trigger a reminder while on another workspace: notification fires; clicking it is not required.
4. Focus loss collapses; clicking inside does not.
5. Tray Open/Settings/Quit work; left-click toggles.
6. Fullscreen video covers the notch; exiting fullscreen reveals it.
7. In a release build, unchecking/checking "Start at login" edits `~/.config/autostart/`.
8. Changing Cinnamon's display scale keeps the notch centered.

- [ ] **Step 9: Commit**

```bash
git add -A
git commit -m "feat: tray, global shortcut, autostart, display handling"
```

---

## Task 10: Polish, README, icons, and packaging

**Files:**
- Create: `README.md`, `assets/notch-icon.svg`
- Modify: `src/styles/*.css`, `src/components/*.tsx` (polish only), `src-tauri/tauri.conf.json` (bundle icons)
- Generate: `src-tauri/icons/*` via `npm run tauri icon`

**Interfaces:**
- Consumes: everything.
- Produces: shippable `.deb` and AppImage, documented install/run.

- [ ] **Step 1: Create the app icon**

Write a simple SVG: a black rounded-bottom notch shape with a periwinkle spark. Run:

```bash
npm run tauri icon assets/notch-icon.svg
```

Expected: `src-tauri/icons/` contains `32x32.png`, `128x128.png`, `icon.png`, `icon.ico`, `icon.icns` and the bundle config references them.

- [ ] **Step 2: Finish the polish pass**

- Copy button on Markdown code blocks using `navigator.clipboard.writeText`, with a hidden-textarea `execCommand("copy")` fallback.
- Missing-key setup card links to Settings.
- Dismissible error banner with retry for chat; toasts for persistence errors.
- Reduced-motion media query disables the panel slide/fade.
- Keyboard: Esc collapse, Tab order sane, visible focus rings, aria labels on icon-only buttons.
- Copy button on code blocks (optional; skip if it adds scope).
- Empty states for chat, to-dos, reminders.
- Confirm all copy is sentence case and matches the design.

- [ ] **Step 3: Write the README**

Include: what it is with a short screenshot note; requirements (Linux Mint 22.3, X11, OpenRouter key); install (`sudo dpkg -i` the `.deb` or run the AppImage); dev (`npm install`, `npm run tauri dev`); build (`npm run tauri build`); usage (shortcut, tabs, AI confirmations); data locations (`~/.config/com.ghifari.notch/config.json`, `~/.local/share/com.ghifari.notch/notch.db`); limitations (X11 only, reminders require the app running, no recurrence, confirmations always required); reset instructions (delete config/DB).

- [ ] **Step 4: Run the complete automated suite**

```bash
npm test
cargo test --manifest-path src-tauri/Cargo.toml
npm run build
```

Expected: all tests PASS; Vite build succeeds.

- [ ] **Step 5: Build the bundles**

Run: `npm run tauri build`
Expected: `src-tauri/target/release/bundle/deb/notch_0.1.0_amd64.deb` and `.../appimage/notch_0.1.0_amd64.AppImage` exist.

Verify:

```bash
ls -l src-tauri/target/release/bundle/deb/*.deb src-tauri/target/release/bundle/appimage/*.AppImage
```

- [ ] **Step 6: Smoke-test the shipped build**

Run the AppImage (or install the deb), then check:

1. Notch appears at top center and expands.
2. Settings accepts a key; chat streams and renders Markdown.
3. "Remind me to stretch in 2 minutes" → confirm → notification arrives.
4. "Add buy coffee to my list" → confirm → to-do appears.
5. Restart: chat history, to-dos, reminders persist; key remains set.
6. Tray Quit exits; relaunch shows the notch.
7. No key appears in the webview (check with devtools closed; verify the Settings tab only says "Key saved").

- [ ] **Step 7: Commit**

```bash
git add -A
git commit -m "chore: polish, docs, icons, and release bundles"
```

---

## Self-review notes

- Spec coverage: window behavior, visuals, chat, todos, reminders, notifications, tools/confirmation, settings, storage, autostart, tray, shortcut, packaging and README all have owning tasks.
- Deliberately excluded per spec: auto-apply, Wayland, recurrence, voice, attachments, multi-thread UI, keychain.
- The `note` role is stored and rendered but excluded from model context; the assistant's system prompt carries the fresh list snapshot instead.
- Pending action proposals are in-memory only; after a restart the user simply asks again. This matches the spec's confirmation model and avoids stale writes.
