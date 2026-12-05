# Notch (Linux X11 · Rust + GTK4) — Project Agents & Rules

## Core Product Guardrails
- **Source of Truth:** [docs/PRODUCT_BRIEF.md](docs/PRODUCT_BRIEF.md), [docs/UX_AUDIT.md](docs/UX_AUDIT.md), and [docs/MOTION_SPEC.md](docs/MOTION_SPEC.md).
- **Philosophy:** Strictly lightweight ambient micro-utilities (glanceable collapsed status + 1–2 click actions). Reject heavy apps, AI chat, or full desktop panel replacements.
- **Visual Spec & Exact Box Math:** Expanded HUD is ONE Single Bento HUD at `408×382` outer (`406×380` inner inside `1px` `.notch-shell` borders = `4px` top padding + `32px` Top Bar (left `28×28` Pin toggle button; right Battery/Wi-Fi/Bluetooth, `1px` hairline, SNI tray strip; `28–32px` targets, `16px` glyphs) + `0px` gap + `336px` Bento (`176+8+152`) + `8px` bottom = `380px`; NO detail pages, NO `16px` PINNED strip, NO whitespace click-to-pin; see PRODUCT_BRIEF §5b). `10px` side padding → `386px` Bento width: `196×176` Media + `8px` gap + `182×176` Pomodoro, `8px` gutter, `386×152` Clipboard below; `pill_bar` overlays at `y=0` and cross-morphs `1.0 → 0.0` over `p: 0.0 → 0.35` with zero duplicate compact header when expanded. Account for `.section-card` `20px` padding + `2px` border (`<= 160px` Pomodoro inner with CSS `min-width: 0` on compact controls, `<= 364px` Clipboard row width). Keep [scripts/build_figcraft.py](scripts/build_figcraft.py) and [designs/notch.figcraft](designs/notch.figcraft) synced using Page 1 Foundation `COMPONENT` / `COMPONENT_SET` `INSTANCE`s (`0` orphans).
- **Design & Motion First (FigCraft Before Code):** For any UI, icon, layout, CSS token, or transition change, update [scripts/build_figcraft.py](scripts/build_figcraft.py) → [designs/notch.figcraft](designs/notch.figcraft) and visually verify with `figcraft-cli render` **before** changing `src/`. Sketch transitions in `04 · Motion & Transition Storyboards`, and prefer single-object morphing (1 object reforming, e.g. 3-bar Equalizer ↔ Status Dot, concentric Scrubber bloom, identity Clipboard row glide) over crossfading two separate layers.
- **Performance & GTK4/X11 Hygiene:**
  - Profile lag with `NOTCH_PERF=1 cargo run --release` ([src/perf.rs](src/perf.rs)) before fixing.
  - Never use `thread::sleep()` or blocking network calls (`curl`) in interactive command workers — use `mpsc::Receiver::recv_timeout(...)` and background art fetching.
  - Cache decoded `gdk::Texture` by `Arc::ptr_eq` on `art_bytes`; diff-guard GTK4 CSS/labels/visibility (`set_css_class_if`, `set_text_if_changed`, `set_visible_if_changed` checking `widget.get_visible()` rather than ancestor-dependent `is_visible()`); snap shared animation targets when switching `HudMode`; reuse the persistent X11 connection (`FullscreenMonitor`) instead of opening fresh sockets.
  - Never pass negative values to `set_margin_top` (use `gtk4::Fixed::move_` inside `Overflow::Hidden`), never toggle `expanded_body.set_visible(true)` mid-spring (keep realized inside `ScrolledWindow` `PolicyType::External`), use `background-color:` (not `background:` shorthand) for GTK4 CSS transitions, and never put `transition: all` on `.notch-shell`.
- **Verification:** Always run `cargo check && cargo test` after Rust changes.

## Workspace Role Skills
Activate the matching skill under `.agents/skills/` depending on the task:
- `product-owner` — Scope guardrails, problem statements, acceptance criteria, and backlog prioritization.
- `product-designer` — UX audits, Bento layout/spacing, visual tokens in [src/style.css](src/style.css), and FigCraft sync.
- `motion-designer` — Visual transition keyframe storyboards in FigCraft (`04 · Motion & Transition Storyboards`) before code, plus [docs/MOTION_SPEC.md](docs/MOTION_SPEC.md).
- `rust-gtk-engineer` — Rust + GTK4 + X11 (`x11rb`, `dbus`, `ksni`) implementation in `src/`.
- `ux-qa-reviewer` — UX/code review, edge cases (X11 input region, focus, fullscreen auto-hide), and build/test verification.
