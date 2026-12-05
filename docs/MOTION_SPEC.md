# Motion & Transition Continuity Spec — Notch (Linux X11 · Rust + GTK4 4.12)

> **Owners:** Motion & Interaction Designer / Product Designer  
> **Target Implementer:** `rust-gtk-engineer`  
> **References:** [src/ui.rs](file:///home/ghifari/notch-linux/src/ui.rs), [src/style.css](file:///home/ghifari/notch-linux/src/style.css), [src/hud.rs](file:///home/ghifari/notch-linux/src/hud.rs), [src/media.rs](file:///home/ghifari/notch-linux/src/media.rs), [src/timer.rs](file:///home/ghifari/notch-linux/src/timer.rs), [src/clipboard.rs](file:///home/ghifari/notch-linux/src/clipboard.rs), [designs/notch.figcraft](file:///home/ghifari/notch-linux/designs/notch.figcraft)  
> **Visual Storyboards:** Page `04 · Motion & Transition Storyboards` in [scripts/build_figcraft.py](file:///home/ghifari/notch-linux/scripts/build_figcraft.py) → [designs/notch.figcraft](file:///home/ghifari/notch-linux/designs/notch.figcraft) (Hero Flow H + Flows A–J, all composed from Page 1 Foundation `COMPONENT`s / `COMPONENT_SET`s, `0` orphans).

---

## 0. Core Principle: Single-Object Morphing Continuity (Object Permanence)

True fluid continuity (Apple Dynamic Island / Fluid Interface feel) comes from **1 persistent object reforming into another**, never cross-fading two separate objects (e.g., fading out Equalizer Object A while fading in Dot Object B):

1. **Unified `Status Morph` (`16×16`, `Bar 1`, `Bar 2`, `Bar 3`):**
   - Both the Pill Header (`Pill Bar`) and `Media Card` share ONE persistent `Status Morph` geometry (`Bar 1`, `Bar 2`, `Bar 3`).
   - On Pause/Stop, the 3 dancing bars **pull horizontally inward toward center, shorten/round their corners, and merge into a single `7×7` circle** (`Bar 1` & `Bar 3` collapse to center with `opacity = 0`, while `Bar 2` reforms into the `7×7` `r = 3.5` circle). On Play, that same single dot **blooms outward** back into 3 dancing bars.

   | State | `Bar 1` `(x, y, w, h, r, op, fill)` | `Bar 2` `(x, y, w, h, r, op, fill)` | `Bar 3` `(x, y, w, h, r, op, fill)` |
   | :--- | :--- | :--- | :--- |
   | **`Playing`** | `(1.5, 4.0, 3.0, 8.0, 1.5, 1.0, #34D399)` | `(6.5, 1.5, 3.0, 13.0, 1.5, 1.0, #34D399)` | `(11.5, 5.0, 3.0, 6.0, 1.5, 1.0, #34D399)` |
   | **`Converging`** (`t=120ms`) | `(4.5, 4.5, 4.0, 7.0, 2.0, 0.75, #4CB7CB)` | `(5.5, 3.5, 5.0, 9.0, 2.5, 1.0, #4CB7CB)` | `(7.5, 5.0, 4.0, 6.0, 2.0, 0.75, #4CB7CB)` |
   | **`DotPaused`** | `(4.5, 4.5, 7.0, 7.0, 3.5, 0.0, #60A5FA)` | `(4.5, 4.5, 7.0, 7.0, 3.5, 1.0, #60A5FA)` | `(4.5, 4.5, 7.0, 7.0, 3.5, 0.0, #60A5FA)` |
   | **`DotIdle`** | `(4.5, 4.5, 7.0, 7.0, 3.5, 0.0, #64748B)` | `(4.5, 4.5, 7.0, 7.0, 3.5, 1.0, #64748B)` | `(4.5, 4.5, 7.0, 7.0, 3.5, 0.0, #64748B)` |
   | **`DotFocus`** | `(4.5, 4.5, 7.0, 7.0, 3.5, 0.0, #F59E0B)` | `(4.5, 4.5, 7.0, 7.0, 3.5, 1.0, #F59E0B)` | `(4.5, 4.5, 7.0, 7.0, 3.5, 0.0, #F59E0B)` |
   | **`DotBreak`** | `(4.5, 4.5, 7.0, 7.0, 3.5, 0.0, #2DD4BF)` | `(4.5, 4.5, 7.0, 7.0, 3.5, 1.0, #2DD4BF)` | `(4.5, 4.5, 7.0, 7.0, 3.5, 0.0, #2DD4BF)` |

2. **Concentric `Scrubber` Thumb Bloom (`Scrubber`):**
   - In `State=Default`, `Scrubber Thumb` rests collapsed at `(x=76.5, y=12.5, 3×3, r=1.5, op=0)` concentrically inside the fill tip (`x=78, y=14`) while track height is `3px`. On hover (`State=Hover`), the thumb blooms concentrically outward (`3×3 → 10×10, r=5, op=1`) as track height morphs `3px → 5px`.
3. **Identity-Based Clipboard Row Glide (`Clipboard Card`):**
   - Clipboard rows keep persistent identity names (`Clip Row · A`, `Clip Row · B`, `Clip Row · C`). Pinning Row B physically glides `Clip Row · B` upward (`y: 72 → 40`) while sliding `Clip Row · A` downward (`y: 40 → 72`), rather than swapping text in static slots.
4. **In-Place Shell & Button Reform (v0.4.1 Fixed `408×382` Single Bento HUD + Top Bar):**
   - `Notch Shell` reforms continuously from `224×34` (`288×34` dual-activity), `r = 17` → **`408×382, r = 20`** (inner `406×380` inside `1px` borders; single Bento HUD — zero detail pages); `Btn Clear` reforms in place (`Style=Default "Clear"` ↔ `Style=Undo "Undo"`).
   - **Zero Redundant Header Strip (`pill_bar` ↔ `Top Bar` Cross-Morph):** The compact `34px` `pill_bar` overlays at `y = 0` and cross-morphs smoothly out (`opacity = (1.0 - p / 0.35).clamp(0.0, 1.0)`, i.e. `1.0 → 0.0` as spring `p: 0.0 → 0.35`, hidden/non-targetable once settled) while the `32px` `Top Bar` (`y = 5..37`) fades in on the exact inverse curve (`(p / 0.35).clamp(0.0, 1.0)`) and the `386×336` Bento (`y = 37..373`) blooms into place with `4px` top / `10px` side / `8px` bottom padding inside `1px` borders (`11px` outer horizontal offsets, `8px` gutters):

   | Element | Shell Bounds / Offset | Dimensions | Notes |
   | :--- | :--- | :--- | :--- |
   | **Collapsed Shell** | Top-center (`y = 6`) | `224×34` (idle/single) · `288×34` (dual), `r = 17` | `pill_bar` `opacity = 1.0`; `34×16` right slot shows clock by default, abnormal Battery/Wi-Fi only (never Bluetooth) |
   | **Expanded Shell (v0.4.1)** | Top-center (`y = 6`) | **`408×382`**, `r = 20` (inner `406×380`) | Single Bento HUD (`0px` resize); `pill_bar` overlaid at `y = 0`, `opacity = 0.0` (`p ≥ 0.35`) |
   | **`Top Bar`** | `x = 11, y = 5` | `386×32` | Left: `28×28` Pin toggle (`.pin-btn` / `.pin-btn-active`) · Right: `28×28` Battery, `28×28` Wi-Fi, `28×28` Bluetooth, `1px` hairline, `88×28` SNI Tray (3 icons or `2+N`) |
   | **`Media Card`** | `x = 11, y = 37` | `196×176` (`r = 14`) | `5px` top (`1px` border + `4px` top pad + `32px` Top Bar = `37`) / `10px` left padding |
   | **`Pomodoro Card`** | `x = 215, y = 37` | `182×176` (`r = 14`) | `8px` horizontal gutter (`11 + 196 + 8 = 215`), `11px` right |
   | **`Clipboard Card`** | `x = 11, y = 221` | `386×152` (`r = 14`) | `8px` vertical gutter (`37 + 176 + 8 = 221`), `9px` bottom (`8px` pad + `1px` border → `382`); header = title + `Copied!` + `Clear` only |

   - **v0.4.1 Pinned Interaction & Indicator (Top Bar Pin Button + Quiet Border):**
     - Removes the `16px` `PINNED` top strip, `.pin-badge` text pill, and whitespace click-to-pin completely.
     - Pinning is toggled via the Top Bar `28×28` Pin icon button (`.pin-btn` ↔ `.pin-btn-active`, `150ms ease`), `Super+N` hotkey, or clicking the collapsed pill to expand pinned.
     - When pinned, `.notch-shell-pinned` displays a quiet `1px` amber border (`#F59E0B6B`, `transition: border-color 180ms ease`) paired with `.pin-btn-active` (no text badge).
     - **Collapsed Pill Hover (`220ms`):** Expands into **Hover Preview** (`.notch-shell-hover`, `#FFFFFF3D` border, `.pin-btn` inactive). While unpinned, `mouseLeave` (`420ms` delay) or `Escape` collapses. While pinned, clicking the Top Bar Pin button, pressing `Super+N`, or pressing `Escape` (popover first → collapse/unpin) collapses (`SpringState` target `0.0`).

---

## 1. Motion Philosophy & Shared Timing Architecture

### Motion Thesis (Slice 4)
1. **Focal Continuity & Object Permanence:** Every transition explains state by reforming or anchoring one spatial reference—`MEDIA` + `Status Morph` stay locked at `opacity = 1.0` across active/empty media (`0px` shift), `Status Morph` reforms 3 bars ↔ `7×7` circle, `Scrubber` blooms concentrically from the fill tip, and Volume/Muted reforms a single `18×18` speaker cone + wave arcs/mute slash.
2. **Empty ↔ Active Media Cross-Morph:** Inside the fixed `196×176` slot, `media_ui_opacity` (`14.0 s⁻¹`) and `empty_overlay` (`1.0 - media_ui_opacity`) cross-morph inversely with zero layout jump and disabled controls when empty.
3. **Faster Exits Than Entrances:** Pill `pill_bar` exits over `p: 0.0 → 0.35` (~110ms) while Bento cards bloom over `p: 0.18 → 1.0` (~340ms); `pill_badge` exits faster (`20.0 s⁻¹`) than it enters (`16.0 s⁻¹`); transient HUD dismissal (`18.0 s⁻¹`, ~167ms) and CSS hover/focus transitions (`150ms ease`) clear snappily.
4. **Zero Idle CPU Wakeups:** Every `add_tick_callback` converges to `glib::ControlFlow::Break` (`<= epsilon`) or snaps immediately when collapsed (`!is_expanded && !spring_active`).

Notch's shell morph uses a critically/slightly-underdamped spring (`SpringState`: `stiffness = 280.0`, `damping = 26.0`, ~340–380ms settle), paired with a shared `dt`-normalized exponential damper for `T1`–`T3`.

### Shared Frame-Rate-Independent Damper
All Rust-driven continuous transitions (`T1`–`T3`) should use a shared `dt`-normalized exponential damper inside on-demand `add_tick_callback` loops that automatically return `glib::ControlFlow::Break` once settled:

```rust
/// Frame-rate-independent exponential damping toward `target`.
/// `dt` is clamped to `0.001..=0.033` (matching `SpringState::step`).
/// Returns `(next_value, still_animating)`.
fn damp_toward(current: f64, target: f64, rate: f64, dt: f64, epsilon: f64) -> (f64, bool) {
    let alpha = 1.0 - (-rate * dt).exp();
    let next = current + (target - current) * alpha;
    if (target - next).abs() <= epsilon {
        (target, false)
    } else {
        (next, true)
    }
}
```

### CPU & Visibility Guardrails
1. **Zero idle wakeups:** Every tick callback (`add_tick_callback`) and timer (`timeout_add_local`) must terminate (`glib::ControlFlow::Break`) when its state converges or becomes inactive.
2. **Off-screen snap rule:** When `!is_expanded.get() && !spring_active.get()`, expanded-only display states (`T2` media card states, `T3` Pomodoro bar) must snap `display = target` directly in `sync_status_ui` without spawning a tick callback.
3. **Consistency note (`ensure_pill_anim`):** Converting `ensure_pill_anim` (`0.24` width / `0.26` HUD opacity / `0.30` HUD bar) to `damp_toward` (`rate = 16.0`, `18.0`, `20.0 s⁻¹`) keeps all pill animations uniform across 60Hz/120Hz/144Hz monitors.

### Motion Token Summary

| Token | Mechanism | Rate / Duration | Settle (~95% / Full) | Epsilon |
| :--- | :--- | :--- | :--- | :--- |
| **Shell Morph** (existing) | `SpringState` (`280.0 / 26.0`) | `add_tick_callback` | ~220ms / ~360ms | `0.002` |
| **T1 Equalizer Amp** (`eq_amp`) | `damp_toward` (`0.0 ↔ 1.0`) | `16.0 s⁻¹` | ~187ms / ~330ms | `0.005` |
| **T1 Equalizer Phase** (`eq_phase`) | `timeout_add_local` (playing only) | `85ms` (~12fps) | Continuous | — |
| **T2 Media Opacity** (`media_ui_opacity`, `media_art_opacity`) | `damp_toward` (`0.0 ↔ 1.0`) | `14.0 s⁻¹` | ~214ms / ~378ms | `0.005` |
| **T2 Scrubber Hover** (`scrubber_hover_t`) | `damp_toward` (`0.0 ↔ 1.0`) | `20.0 s⁻¹` | ~150ms / ~265ms | `0.005` |
| **T2 Scrubber Progress** (`media_display_progress`) | `damp_toward` (`0.0..=1.0`) | `16.0 s⁻¹` | ~187ms / ~430ms | `0.001` |
| **T3 Bar Progress** (`timer_display_progress`) | `damp_toward` (`0.0..=1.0`) | `14.0 s⁻¹` | ~214ms / ~540ms | `0.0005` |
| **T3 Bar Color** (`timer_display_color`) | `damp_toward` per RGB channel | `12.0 s⁻¹` | ~250ms / ~485ms | `0.003` |
| **T4 Interactive Controls** (`.notch-btn`, `.pin-btn`, `.clip-row`, `.clip-pin-btn`) | GTK4 CSS `transition` | `150ms ease` | `150ms` | — |
| **T4 Shell Hover / Pin Border** (`.notch-shell`, `.notch-shell-pinned`) | GTK4 CSS `transition` | `180ms ease` | `180ms` | — |
| **T4 Status Badges / Dots** (`.pill-dot`, `.pill-timer-badge`) | GTK4 CSS `transition` | `220ms ease` | `220ms` | — |
| **T4 Card & Session Accents** (`.media-card-shell`, `.session-dot`) | GTK4 CSS `transition` | `240ms ease` | `240ms` | — |

---

## 2. T1 — Unified Single-Object `Status Morph` (`Playing ↔ Converging ↔ Dot`)

### Implemented Behavior (`src/ui.rs` `status_morph_bars`, `build_status_morph_area`)
- **Single Unified `16×16` Cairo `DrawingArea`:** Both the collapsed pill (`pill_status_morph`) and expanded Media card (`media_status_morph`) render one persistent `16×16` object containing `3` morphing bars (`i in 0..3`)—never crossfading a separate equalizer widget and status dot.
- **Bar ↔ Circle Geometry (`morph_t: 0.0..=1.0`, damped at `16.0 s⁻¹`):**
  - At `morph_t = 1.0` (`Playing`): 3 rounded bars (`w = 3.0`, `r = 1.5`, `cx = [3.0, 8.0, 13.0]`) oscillate smoothly from `eq_phase` (`85ms` steady-state timer).
  - As `morph_t → 0.0` (`Converging → Dot`): All 3 bars pull inward to `cx = 8.0`, widen `3.0 → 7.0`, contract heights to `7.0`, and round corner radius `r = w.min(h)/2` into a single `7×7` circle (`r = 3.5`), while outer bars `0` & `2` fade cleanly (`outer_alpha = 0` for `t <= 0.08`, curve `powf(0.365)`).
  - RGB color continuously interpolates (`damp_rgb` `12.0 s⁻¹`) across semantic states: `#34D399` Playing → `#60A5FA` Paused → `#F59E0B` Focus → `#2DD4BF` Break → `#EF4444` Timer Done → `#64748B` Idle.
- **Zero Wakeups When Settled:** Steady-state `85ms` `eq_phase` timer stops automatically once `!eq_playing.get()` and `!is_expanded.get()`.

---

## 3. T2 — Media Active ↔ Empty & Concentric Scrubber Bloom

### Implemented & Slice 4 Behavior (`src/ui.rs`, `src/style.css`)
1. **Empty ↔ Active Cross-Morph (`196×176` `media_card`, `0px` Layout Shift):**
   - `header_row` (`MEDIA` + `Status Morph`) stays continuously anchored at `opacity = 1.0` (`Status Morph` transitions `Playing`/`DotPaused` ↔ `DotIdle` `#64748B` at `16.0 s⁻¹` / `12.0 s⁻¹` RGB).
   - Active layers (`media_art` via `media_art_opacity`, plus `media_scrim`, `media_player_btn`, `info_box`, `media_scrubber_box`, `media_controls` via `media_ui_opacity`) damp at `14.0 s⁻¹` (`epsilon = 0.005`, ~214ms 95% / ~378ms settle).
   - **Slice 4 `empty_overlay` (`.media-empty-overlay`, `padding: 28px 14px 12px 14px`, `can_target(false)`, `sensitive(false)`, `focusable(false)`):** Centered `44×44` Cairo geometric soundwave/disc emblem (outer/inner concentric rings + 3 quiet slate `#94A3B8` wave bars echoing `Status Morph`) + `'No active player'` (`12px` 600 `#e5e7eb`) + `'Waiting for player'` (`10px` 500 `#9ca3af`) cross-morphs inversely at `opacity = 1.0 - media_ui_opacity`. Interactive targets disable immediately when `!has_media`, and off-screen updates snap cleanly when collapsed (`!is_expanded && !spring_active`).
2. **Concentric Scrubber Bloom (`scrubber_geometry(hover_t)`):**
   - `hover_t` damps `0.0 ↔ 1.0` at `rate = 20.0 s⁻¹` on pointer enter/leave (blocked cleanly on unseekable livestreams when `!media_can_seek`, paired with `.media-scrubber-disabled` `opacity: 0.42`):
     - `track_h = 3.0 + 2.0 * hover_t` (`3.0px ↔ 5.0px`, `track_r = track_h / 2.0`)
     - `thumb_r = 1.5 + 3.5 * hover_t` (`1.5px ↔ 5.0px` concentric radial bloom at fill tip)
     - `thumb_alpha = hover_t` (`0.0 ↔ 1.0`)
     - `track_alpha = 0.16 + 0.08 * hover_t` (`0.16 ↔ 0.24`)
3. **Scrubber Progress Continuity (`media_display_progress`):**
   - `media_display_progress` damps toward `media_progress` at `16.0 s⁻¹`, snaps on `empty -> active` so bars don't sweep from `0.0` during fade-in, and updates optimistically on seek click without waiting for the next D-Bus poll.

---

## 3b. Transient System HUD Vector Icons (Slice 4 `Flow E`)

- **Unified `18×18` Cairo Vector `DrawingArea` Icons (`build_hud_strip` / `hud_rx`):**
  - Replaces legacy emoji glyphs (`🔊`/`🔉`/`🔈`/`🔇`/`☀`) with authored `18×18` Cairo vector geometry matching the `1.1–1.4px` stroke weight, rounded caps/joins, and semantic tokens of `draw_capslock_keycap` and `draw_mic_keycap`:
    - **Volume (`1–34%`, `35–69%`, `70–100%`):** Persistent speaker cone (`COLOR_STATUS_PLAYING` `#34D399`) + `1`, `2`, or `3` dynamic concentric acoustic wave arcs (`bar` progress `20.0 s⁻¹`, RGB `14.0 s⁻¹`).
    - **Volume Muted (`muted` / `0%`):** Persistent speaker cone + diagonal mute cross (`COLOR_HUD_MUTED` `#9CA3AF`), wave arcs hidden.
    - **Brightness (`0–100%`):** Centered sun disc + 8 radial rays (`COLOR_HUD_BRIGHT` `#FABF24`).
  - `hud_opacity` damps `0.0 ↔ 1.0` at `18.0 s⁻¹` (~167ms) with `1500ms` auto-dismiss returning to `ControlFlow::Break`.

---

## 4. T3 — Pomodoro Linear Bar & Color Continuous Interpolation (Concept B)

### Implemented Behavior (`src/ui.rs`, `src/timer.rs`)
- **Geometry & Slice 3 Timer Defaults:** `pomodoro_bar_geometry(w, p)` renders a `7px`-tall capsule progress track (`160px` inner width) with a glowing live tip dot (`radius = 4.6px` + `6.8px` halo) clamped smoothly inside `[4.6, w - 4.6]`. Clicking either the `29px` countdown readout or the linear bar toggles `Start / Pause`. Initial `Idle` Focus duration and `switch_mode` / `start_next_phase` defaults come from `PersistedState.focus_minutes` (`25` default, `1..=180`) and `break_minutes` (`5` default, `1..=180`) in `~/.config/notch/state.conf`; `timer_preset_label` formats `{N}m Focus` / `{N}m Break` from `(st.total_secs / 60).max(1)` while transient `-1m`/`+1m` clicks never mutate persisted defaults.
- **Target State:** `timer_progress: Rc<Cell<f64>>` and `timer_color: Rc<Cell<(f64, f64, f64)>>` feed `timer_display_progress` (`14.0 s⁻¹`, `epsilon = 0.0005`) and `timer_display_color` (`12.0 s⁻¹`, `epsilon = 0.003`) inside `ensure_timer_anim`, with CSS `.pomodoro-card` / `.pomodoro-card-break` / `.pomodoro-finished` radial corner glows.

2. **Target Color Tokens (unchanged semantic palette):**
   - **Focus (`#f59e0b`):** `(0.96, 0.62, 0.04)`
   - **Break (`#2dd4bf`):** `(0.18, 0.83, 0.75)`
   - **Finished (`#ef4444`):** `(0.94, 0.27, 0.27)`

3. **Damping & Convergence (`ensure_timer_anim` via `add_tick_callback`):**
   - `timer_display_progress`: `damp_toward(cur_p, target_p, 14.0, dt, 0.0005)`.
     - `0.0005` epsilon is `< 0.1px` on the `160px` linear bar (`<= 160px` inner width), so 1-second ticks settle in ~50–100ms (zero wasted frames for the other ~900ms of each second), while full jumps (`0 ↔ 1`) sweep smoothly over ~215ms (95%).
   - `timer_display_color`: per-channel `damp_toward` on `(r, g, b)` with `rate = 12.0 s⁻¹`, `epsilon = 0.003` (~250ms 95% settle, matching CSS badge/border transitions).
   - **Collapsed optimization:** If `!is_expanded.get() && !spring_active.get()`, snap `timer_display_progress = timer_progress` and `timer_display_color = timer_color` in `sync_status_ui` without starting a tick callback.

4. **Behavior Across All 5 Transitions:**
   - **`-1m` / `+1m` (`adjust_minutes`):** `progress` sweeps from current fraction (or `0.0` if `Finished`) to `1.0`, `timer_preset_label` updates to `{N}m Focus/Break` (persisted `state.conf` defaults untouched); if recovering from `Finished`, RGB cross-fades from red to Focus/Break.
   - **`Reset` (`reset`):** `progress` sweeps back to `1.0`; if recovering from `Finished`, RGB cross-fades from red to Focus/Break.
   - **`Focus ↔ Break` (`switch_mode`):** `total_secs` resets to configured `focus_minutes * 60` or `break_minutes * 60`, `progress` sweeps to `1.0` (if elapsed/finished), while RGB blends `(0.96, 0.62, 0.04) ↔ (0.18, 0.83, 0.75)`.
   - **`Finished` (`tick` at `1s -> 0s`, `!auto_transition`):** `progress` glides smoothly from `1/total_secs` to `0.0`, `next_phase_btn` shows `Start {break_minutes}m Break` / `Start {focus_minutes}m Focus` (protected by `.notch-btn-pill` `min-width: 0; padding: 1px 8px;` up to `180m`), while RGB shifts to `(0.94, 0.27, 0.27)` and `.pomodoro-finished` border fades in via CSS.
   - **`Auto`-transition (`tick` at `1s -> 0s`, `auto_transition` / `start_next_phase`):** `progress` sweeps smoothly from `~0.0 -> 1.0` (bar refill) using configured `focus_minutes` / `break_minutes` while RGB cross-fades Focus ↔ Break.

---

## 5. T4 — GTK4 CSS Color & Border Transitions (`src/style.css`)

### Compatibility Rules for GTK 4.12+
- Use explicit animatable properties (`background-color`, `border-color`, `color`, `opacity`) instead of `transition: all ...`:
  - **Critical for `.notch-shell`:** `all` can interfere with layout/sizing properties animated by `SpringState`; `transition: border-color 180ms ease;` isolates the CSS transition strictly to hover/pin border states.
  - **Accessibility:** Leave `outline` out of transitions so `:focus-visible` rings appear crisply on keyboard navigation.
- Standardize solid `background: ...;` declarations to `background-color: ...;` on `.notch-btn` (and variants), `.clip-row` (and variants), `.clip-key-hint`, and `.clip-pin-btn` (and variants) so GTK4 animates `background-color` reliably without `background` shorthand resetting `background-image`.

### Exact Rules to Add in `src/style.css`

```css
.notch-shell {
    /* existing margin-top, background-color, border, border-radius, color */
    transition: border-color 180ms ease;
}

.expanded-body {
    padding: 4px 10px 8px 10px;
}

.pin-btn {
    transition: background-color 150ms ease, border-color 150ms ease, color 150ms ease;
}

.pin-btn-active {
    background-color: rgba(245, 158, 11, 0.16);
    border-color: rgba(245, 158, 11, 0.45);
    color: #fcd34d;
}

.pill-dot {
    /* existing min-width, min-height, border-radius, background-color */
    transition: background-color 220ms ease;
}

.pill-timer-badge {
    /* existing background-color, border, border-radius, padding */
    transition: background-color 220ms ease, border-color 220ms ease;
}

.pill-timer-text {
    /* companion polish for Focus <-> Break badge text */
    transition: color 220ms ease;
}

.notch-btn {
    /* change `background:` -> `background-color:` on .notch-btn and variants */
    transition: background-color 150ms ease, border-color 150ms ease, color 150ms ease;
}

.notch-btn-pill {
    /* Slice 3: keep worst-case `Start 180m Break` + Reset <= 160px inner width */
    min-width: 0;
    padding: 1px 8px;
}

.pomodoro-sub {
    /* companion polish for FOCUS / BREAK / DONE! label */
    transition: color 220ms ease;
}

.session-dot {
    /* existing min-width, min-height, border-radius, background-color */
    transition: background-color 240ms ease;
}

.clip-row {
    /* change `background:` -> `background-color:` on .clip-row and variants */
    transition: background-color 150ms ease, border-color 150ms ease;
}

.clip-key-hint {
    /* companion polish for row hover keycap highlight */
    transition: background-color 150ms ease, border-color 150ms ease, color 150ms ease;
}

.clip-pin-btn {
    /* change `background:` -> `background-color:` on .clip-pin-btn and variants */
    transition: opacity 150ms ease, background-color 150ms ease, border-color 150ms ease, color 150ms ease;
}

.section-card {
    /* covers .pomodoro-finished border transition cleanly */
    transition: border-color 240ms ease;
}

.media-card-shell {
    padding: 0;
    transition: border-color 240ms ease;
}
```

---

## 6. FigCraft Interactive Storyboards (`04 · Motion & Transition Storyboards` · Flows H + A–J)

Every transition flow in Notch is prototyped end-to-end on Page 4 of [designs/notch.figcraft](file:///home/ghifari/notch-linux/designs/notch.figcraft) using Page 1 Foundation `COMPONENT` / `COMPONENT_SET` instances and playable `smartAnimate` interactions:

| Flow | Screen Sequence | Key Triggers | Curve / Damping / Duration | Codebase Status (`src/`) |
| :--- | :--- | :--- | :--- | :--- |
| **Flow H · Object Morph Continuity (6× Macro Hero)** | `1. Playing (3 Bars)` → `2. Converging (t=120ms)` → `3. Paused Dot (1 Circle)` → `4. Idle Dot (Slate)` → `5. Blooming Outward` | Click Status Card / `Space`, `mouseEnter` Scrubber, `afterDelay` `140ms` / `1000ms` | `status_morph_t` `16.0 s⁻¹` + `damp_rgb` `12.0 s⁻¹` (`16×16` unified 3-bar `Status Morph` ↔ `7×7` dot + `Scrubber` concentric bloom) | **Implemented** (`src/ui.rs` `status_morph_bars`, `build_status_morph_area`, `scrubber_geometry`) |
| **Flow A · Media States (Expanded)** | `1. Playing` ↔ `1b. Scrubber Bloom` → `2. Converging` → `3. Paused Dot` → `4. Empty Media Emblem` | `mouseEnter`/`mouseLeave` scrubber, click `⏸`/`▶`, click `Clear ×`, click card / `Space` | `scrubber_hover_t` `20.0 s⁻¹` (`150ms`), `Status Morph` `Playing→Converging→DotPaused→DotIdle` (`16.0 s⁻¹` + `12.0 s⁻¹` RGB), `media_ui/art_opacity` `14.0 s⁻¹` (`empty_overlay = 1 - media_ui_opacity`, `0px` shift) | **Implemented** (`src/ui.rs` `draw_media_empty_emblem` + `empty_overlay` + `src/style.css`) |
| **Flow B · Shell Expand, Pin & Collapse (v0.4.1)** | `1. Collapsed Idle (224×34 r=17)` → `2. Opening Cross-Morph (302×174 r=18)` → `3. Expanded Hover (408×382 r=20)` → `4. Pinned State` → `5. Collapsing Cross-Morph (292×154)` | `mouseEnter` (`220ms`), click Pill / Top Bar Pin / `Super+N`, `mouseLeave` (`420ms`) / `Escape` | `SpringState(280.0, 26.0)` (`~360ms`), `pill_bar` cross-morph `1.0→0.0` (`p: 0→0.35`), Top Bar (`y=5..37`) fades in on inverse curve, `.pin-btn-active` (`150ms ease`) + `.notch-shell-pinned` (`180ms ease`, no `16px` strip or whitespace click-to-pin) | **Updated** (`408×382` Single Bento HUD in `scripts/build_figcraft.py` + `src/ui.rs`) |
| **Flow C · Pomodoro Lifecycle & Auto-Transition** | `1. Idle (25:00)` → `2. Running Focus (14:32)` ↔ `3. Paused (14:32 ⏸)` → `4. Focus Ending (00:01)` → `5. Auto-Transition Morph (120ms)` → `6. Break Settled (05:00)` | Click `Start`/`Pause`/`Resume`, click hero/bar, `afterDelay` `900ms` / `120ms`, click `↺` / `Focus` | `timer_display_progress` `14.0 s⁻¹` (`pomodoro_bar_geometry`), `timer_display_color` `12.0 s⁻¹` (`#F59E0B` Focus → `#2DD4BF` Break), pill badge & `Status Morph` RGB `12.0 s⁻¹`, configurable `focus_minutes` / `break_minutes` (`1..=180`) from `state.conf` | **Implemented** (`src/state.rs`, `src/timer.rs`, `src/ui.rs` `T3` Concept B) |
| **Flow D · Collapsed Pill Width & Single-Object Morphs** | `1. Idle (224×34 DotIdle)` → `2. Media Playing (224×34 3 Bars)` → `3. Media + Timer (288×34)` → `4. Paused Dot + Timer (288×34)` → `5. Back to Idle (224×34)` | Click Pill (MPRIS active/pause, Pomodoro start/stop) | `anim_collapsed_width` `16.0 s⁻¹` (`224 ↔ 288`, `~187ms`), `Status Morph` reform + CSS badge `220ms ease` | **Implemented** (`src/ui.rs` `ensure_pill_anim` + `pill_status_morph` + `COLLAPSED_WIDTH=224` / `COLLAPSED_DUAL_WIDTH=288`) |
| **Flow E · Transient System HUD** | `1. Ambient Pill` → `2. Volume` → `3. Muted` → `4. Brightness` → `5. Caps ON` → `6. Caps OFF` → `7. Mic Muted` → `8. Mic Live` → `9. Auto-Dismiss` | `pactl`/`wpctl` Sink/Source events (`V`/`M`/`X`), `udevadm` backlight (`B`), XKB `StateNotify` `LOCK` (`C`), `1500ms` auto-dismiss timer | `hud_opacity` `18.0 s⁻¹` (`~167ms`), `hud_display_progress` `20.0 s⁻¹` (`~150ms`), `hud_display_color` `14.0 s⁻¹`, `18×18` Cairo vector speaker/waves/slash (`#34D399`/`#9CA3AF`) + sun/rays (`#FABF24`) + keycap/mic + toggle switch, ambient hidden (`get_visible`) | **Implemented** (`src/ui.rs` `draw_hud_bar_icon` + `draw_capslock_keycap` + `draw_mic_keycap` + `designs/notch.figcraft`) |
| **Flow F · Clipboard Continuity** | `1. Default List` → `2. Row B Glides to Slot 1 (Pin)` → `3. Quick Copy Flash (Copied!)` → `4. Clear Unpinned (Undo)` → `5. Undo Restored` | Click `📌` on `Clip Row · B`, click row / key `1`–`9`, click `Clear` / `Undo` | `gtk4::Fixed` identity row glide (`18.0 s⁻¹`) + opacity fade (`14.0 s⁻¹`), `.clip-row-copied` flash (`180ms` before `1`–`9` collapse / `280ms` click), CSS row/pin/btn `150ms ease`, `Copied!` `1200ms`, `Undo` `4000ms` | **Implemented** (`src/ui.rs` `ClipRowEntry` + `ensure_clip_anim` + `src/clipboard.rs` + `src/style.css`) |
| **Flow G · Fullscreen Auto-Hide & Re-Appear** | `1. Visible (y=6, op=1)` → `2. Sliding Out (y=-14, op=0.4)` → `3. Hidden (y=-40, op=0)` → `4. Gliding Back In (y=6, op=1)` | `FullscreenMonitor` `500ms` poll (`_NET_WM_STATE_FULLSCREEN`) | `damp_toward` `16.0 s⁻¹` top-edge slide (`margin_top: 6 ↔ -40`) + `opacity` (`1.0 ↔ 0.0`), input region cleared immediately on hide | **Implemented** (`src/ui.rs` `fullscreen_slide_geometry` + `ensure_fs_anim`) |
| **Flow I · System Mirror (Battery / Wi-Fi / Tray)** | `1. Clock→Cluster` → `2. Battery Charging` → `3. Battery Thresholds` → `4. Wi-Fi Strength` → `5. Wi-Fi States` → `6. Transient HUD` → `7. Tray Populate` → `8. Tray Overflow` → `9. Tray Activate` → `10. Popovers` → `11. Coupling` | Battery/Wi-Fi D-Bus `PropertiesChanged`; watcher `PropertiesChanged`; tray `Activate`; popover open/close; collapse/fullscreen/pin | Clock/cluster `opacity 180ms` (`18 s⁻¹` equivalent); battery fill/RGB `12 s⁻¹`, bolt `18 s⁻¹`; Wi-Fi arcs `18 s⁻¹`, RGB `12 s⁻¹`; Flow E HUD `18/20/14 s⁻¹` + `1500ms`; tray populate `180ms` + 20ms stagger, add/remove `150ms`, icon update `120ms`, hover/press `150/90ms`, Activate flash `120ms`; popovers open `180ms` / close `150ms`; 3s service grace; `popdown_all()` on collapse/fullscreen/pin | **Implemented** patches: clock/cluster handoff, battery fill/color/bolt, Wi-Fi arcs/hysteresis, Flow E transients, hover/active tray CSS, popover lifecycle, reduced-motion snap (`src/system.rs`, `src/trayhost.rs`, `src/ui.rs`). **Planned:** tray populate stagger, add/remove fades, `+N` scale, Activate flash, and popover open/close transitions (current UI is instant show/hide + CSS hover/active). Page 1/Page 4 Flow I storyboards remain the target. |
| **Flow J · v0.4.1 Single Bento HUD & Top Bar** | `1. Pill Abnormal` → `2. Pill→TopBar Morph` → `3. Bento HUD Hover` → `4. Pin Toggle Active` → `5. Bluetooth Popover` → `6. Collapse Reset` | Click Pill / `Super+N`; click Top Bar Pin (`28×28`); click Battery / Wi-Fi / Bluetooth / Tray `+N`; `Esc` (popover → collapse/unpin); `mouseLeave` / fullscreen hide | `SpringState(280, 26)` (`340–380ms`); `pill_bar` `1→0` (`p: 0→0.35`, ~110ms) & `Top Bar` `0→1` inverse; Pin button `150ms ease` + `.notch-shell-pinned` `180ms ease`; popover `180ms` open / `150ms` close; `popdown_all()` on collapse `0ms`; reduced-motion snap + zero idle CPU | **Updated** (Page 4 Flow J in `scripts/build_figcraft.py` + `designs/notch.figcraft`; Single Bento HUD, Top Bar Pin & Bluetooth popover) |

---

## 7. v0.4.1 Single Bento HUD, Top Bar Popovers & Quiet-Cluster Motion (Flow J)

### Motion Tokens & Curves

| Transition | Mechanism | Duration / Rate | Curve / Geometry | Reduced Motion (`!gtk-enable-animations`) |
| :--- | :--- | :--- | :--- | :--- |
| **Pill ↔ Top Bar Single-Object Morph** | `SpringState(280.0, 26.0)` (`p: 0.0 ↔ 1.0`) | `~110ms` (`p: 0.0 → 0.35`) | `pill_bar` `op = (1 - p/0.35).clamp(0,1)`; `Top Bar` `op = (p/0.35).clamp(0,1)` (inverse, zero duplicate header); abnormal Battery/Wi-Fi glyphs hand off cleanly to Top Bar right cluster | Snap `p` (`0.0` or `1.0`), `ControlFlow::Break` |
| **Top Bar Pin Button & Border** | GTK4 CSS `transition` (`.pin-btn`, `.notch-shell-pinned`) | `150ms ease` (button) / `180ms ease` (border) | Left `28×28` Pin button toggles `.pin-btn-active` + quiet `1px` `#F59E0B6B` shell border (`Super+N` or click; no `16px` PINNED strip or whitespace click-to-pin) | Instant class swap (`0ms`) |
| **Top-Bar Popovers (`Battery` / `Wi-Fi` / `Bluetooth` / `+N`)** | CSS / `damp_toward` opacity + `y` offset (`<= 220px` below Top Bar) | `180ms` open / `150ms` close | Faster exit (`150ms < 180ms`); single-level popover; `Esc` closes popover first; `popdown_all()` (`0ms`) on collapse, fullscreen hide, or opening another popover | Instant show/hide (`0ms`) |
| **Collapsed-Pill Quiet-Cluster Swap** | `damp_toward` (`18.0 s⁻¹`) inside fixed `34×16` right slot | `~180ms`, `0px` width change | Clock (`14:32`) ↔ abnormal Battery (`≤20%` discharging [clears `>25%`], or charging) / Wi-Fi (`off` / `limited` / `disconnected`); 1 icon centered; never Bluetooth | Instant swap (`0ms`) |

### Zero Idle CPU & Accessibility Rules
1. **Zero idle wakeups:** Shell spring and `damp_toward` callbacks terminate (`glib::ControlFlow::Break`) as soon as targets settle; no detail pages or hidden `page_viewport` exist (`Tab`/`Shift+Tab` traverse Top Bar + Media + Pomodoro + Clipboard directly).
2. **Keyboard order:** `Super+N` toggles expand/pin, `Tab`/`Shift+Tab` navigate Top Bar (`Pin`, `Battery`, `Wi-Fi`, `Bluetooth`, `Tray`) and Bento controls with `:focus-visible` rings, `Esc` unwinds strictly `Popover → Collapse/Unpin`.

