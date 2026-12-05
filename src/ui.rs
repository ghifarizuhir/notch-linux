use std::cell::{Cell, RefCell};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_channel::Receiver;
use chrono::Local;
use gdk4_x11::{X11Display, X11Surface};
use gtk4::cairo::{RectangleInt, Region};
use gtk4::gdk;
use gtk4::gio;
use gtk4::glib::{self, SourceId};
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, ContentFit, CssProvider,
    DragSource, DrawingArea, DropTarget, EventControllerKey, EventControllerMotion, Fixed,
    GestureClick, IconTheme, Image, Label, Orientation, Overflow, Overlay, Picture, PolicyType,
    Popover, PositionType, Scale, ScrolledWindow, Stack, StackTransitionType,
    STYLE_PROVIDER_PRIORITY_APPLICATION,
};

use crate::calendar::{
    imminent_pill_label, load_local_events, upcoming_events_at, CalendarEvent,
};
use crate::clipboard::{format_preview, ClipboardHistory};
use crate::hud::{
    current_brightness_percent, current_volume_and_mute, list_audio_sinks, set_brightness_percent,
    set_default_sink, set_volume_percent, spawn_hud_watchers, toggle_sink_mute, CaffeineInhibitor,
    HudEvent,
};
use crate::media::{
    format_duration_us, format_pill_track, spawn_media_worker, MediaCommand, MediaInfo,
    MediaRequest,
};
use crate::perf;
use crate::shelf::{format_file_size, parse_uri_list, ShelfStore};
use crate::system::{
    format_battery_time, next_signal_band, BatteryInfo, BatteryState, BluetoothInfo, SystemEvent,
    WifiInfo, WifiState,
};
use crate::timer::{format_mm_ss, TimerMode, TimerState, TimerStatus};
use crate::tray::TrayCommand;
use crate::trayhost::{
    argb_to_rgba, TrayCommand as TrayHostCommand, TrayEvent, TrayIcon, TrayItem,
};
use crate::x11::{self, MonitorRect};

const COLLAPSED_WIDTH: i32 = 224;
const COLLAPSED_DUAL_WIDTH: i32 = 288;
const COLLAPSED_HEIGHT: i32 = 34;
const EXPANDED_WIDTH: i32 = 408;
const EXPANDED_HEIGHT: i32 = 382;
const TOP_GAP: i32 = 6;
const FS_HIDDEN_MARGIN_TOP: f64 = -40.0;
const WINDOW_WIDTH: i32 = EXPANDED_WIDTH;
const WINDOW_HEIGHT: i32 = EXPANDED_HEIGHT + TOP_GAP + 8;

const PAGE_BODY_WIDTH: i32 = 386;
const PAGE_BODY_HEIGHT: i32 = 336;
const TOPBAR_HEIGHT: i32 = 32;

const EXPANDED_INNER_WIDTH: i32 = EXPANDED_WIDTH - 2; // inside 1px left/right .notch-shell border
const CLIP_ROW_WIDTH: i32 = 364; // 386px card - 20px padding - 2px border
const CLIP_ROW_HEIGHT: i32 = 26;
const CLIP_ROW_GAP: f64 = 4.0;
const CLIP_ROW_PITCH: f64 = CLIP_ROW_HEIGHT as f64 + CLIP_ROW_GAP;

const COLOR_STATUS_PLAYING: (f64, f64, f64) = (0.204, 0.827, 0.600); // #34D399
const COLOR_STATUS_PAUSED: (f64, f64, f64) = (0.376, 0.647, 0.980); // #60A5FA
const COLOR_STATUS_FOCUS: (f64, f64, f64) = (0.961, 0.620, 0.043); // #F59E0B
const COLOR_STATUS_BREAK: (f64, f64, f64) = (0.176, 0.831, 0.749); // #2DD4BF
const COLOR_STATUS_FINISHED: (f64, f64, f64) = (0.937, 0.267, 0.267); // #EF4444
const COLOR_STATUS_IDLE: (f64, f64, f64) = (0.392, 0.455, 0.545); // #64748B
const COLOR_HUD_MUTED: (f64, f64, f64) = (0.612, 0.639, 0.686); // #9CA3AF
const COLOR_HUD_BRIGHT: (f64, f64, f64) = (0.980, 0.749, 0.141); // #FABF24
const COLOR_SYSTEM_NEUTRAL: (f64, f64, f64) = (0.898, 0.906, 0.922); // #E5E7EB
const COLOR_CAPS_TEXT: (f64, f64, f64) = (0.576, 0.773, 0.992); // #93C5FD
const COLOR_MIC_MUTED_TEXT: (f64, f64, f64) = (0.988, 0.647, 0.647); // #FCA5A5
const COLOR_MIC_LIVE_TEXT: (f64, f64, f64) = (0.431, 0.906, 0.718); // #6EE7B7

#[derive(Clone, Copy, PartialEq, Eq)]
enum HudToggleKind {
    CapsLock,
    MicMute,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HudMode {
    Bar,
    Toggle(HudToggleKind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HudBarIcon {
    Volume { waves: u8, muted: bool },
    Brightness,
    Battery { percent: u8 },
    Wifi { state: WifiState },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BatteryHud {
    Plugged,
    Unplugged,
    Low(u8),
    Critical(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WifiHud {
    Off,
    Connecting,
    Limited,
    Connected,
}

/// Maps volume percentage & mute state to the unified `18×18` speaker vector icon state.
fn hud_volume_icon_state(percent: u8, muted: bool) -> HudBarIcon {
    if muted || percent == 0 {
        HudBarIcon::Volume {
            waves: 0,
            muted: true,
        }
    } else if percent < 35 {
        HudBarIcon::Volume {
            waves: 1,
            muted: false,
        }
    } else if percent < 70 {
        HudBarIcon::Volume {
            waves: 2,
            muted: false,
        }
    } else {
        HudBarIcon::Volume {
            waves: 3,
            muted: false,
        }
    }
}

/// Cross-morph opacity of `media_card`'s empty-state overlay opposite `media_ui_opacity`.
fn media_empty_overlay_opacity(media_ui_opacity: f64) -> f64 {
    (1.0 - media_ui_opacity).clamp(0.0, 1.0)
}

/// Formats the active MPRIS2 player badge so long player names truncate before `" ⇄"`.
fn format_player_badge(player_name: &str, multi_player: bool) -> String {
    let trimmed = player_name.trim();
    let max_chars = if multi_player { 11 } else { 14 };
    let base = if trimmed.chars().count() > max_chars {
        let mut truncated: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
        truncated.push('…');
        truncated
    } else {
        trimmed.to_string()
    };
    if multi_player {
        format!("{base} ⇄")
    } else {
        base
    }
}

#[derive(Clone, Copy)]
struct SpringState {
    value: f64,
    target: f64,
    velocity: f64,
}

impl SpringState {
    fn new() -> Self {
        Self {
            value: 0.0,
            target: 0.0,
            velocity: 0.0,
        }
    }

    /// Advances a critically/slightly-underdamped spring. Returns `true` while moving.
    fn step(&mut self, dt: f64) -> bool {
        let dt = dt.clamp(0.001, 0.033);
        let stiffness = 280.0;
        let damping = 26.0;
        let accel = stiffness * (self.target - self.value) - damping * self.velocity;
        self.velocity += accel * dt;
        self.value += self.velocity * dt;

        if (self.target - self.value).abs() < 0.002 && self.velocity.abs() < 0.01 {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EscAction {
    ClosePopover,
    CollapseOrUnpin,
}

fn handle_escape_action(popover_open: bool) -> EscAction {
    if popover_open {
        EscAction::ClosePopover
    } else {
        EscAction::CollapseOrUnpin
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct QuietClusterResult {
    show_battery: bool,
    show_wifi: bool,
    show_clock: bool,
    next_low_hysteresis: bool,
}

fn evaluate_quiet_cluster(
    battery: Option<BatteryInfo>,
    wifi: Option<WifiInfo>,
    prev_low_hysteresis: bool,
) -> QuietClusterResult {
    let (low_hysteresis, battery_abnormal) = match battery {
        Some(info) => {
            let low = if info.state == BatteryState::Discharging {
                info.percent <= 20 || (prev_low_hysteresis && info.percent <= 25)
            } else {
                false
            };
            let charging = info.state == BatteryState::Charging;
            (low, charging || low)
        }
        None => (false, false),
    };

    let wifi_abnormal = match wifi {
        Some(info) => matches!(
            info.state,
            WifiState::Off | WifiState::Limited | WifiState::NoInternet | WifiState::Disconnected
        ),
        None => false,
    };

    let show_clock = !battery_abnormal && !wifi_abnormal;
    QuietClusterResult {
        show_battery: battery_abnormal,
        show_wifi: wifi_abnormal,
        show_clock,
        next_low_hysteresis: low_hysteresis,
    }
}

#[cfg(test)]
fn battery_fill_fraction(percent: u8) -> f64 {
    percent.min(100) as f64 / 100.0
}

fn battery_tone(percent: u8, state: BatteryState) -> (f64, f64, f64) {
    if percent <= 10 {
        COLOR_STATUS_FINISHED
    } else if percent <= 20 {
        COLOR_STATUS_FOCUS
    } else if state == BatteryState::Charging {
        COLOR_STATUS_PAUSED
    } else {
        COLOR_SYSTEM_NEUTRAL
    }
}

fn wifi_tone(state: WifiState) -> (f64, f64, f64) {
    match state {
        WifiState::Connected => COLOR_SYSTEM_NEUTRAL,
        WifiState::Connecting => COLOR_STATUS_PAUSED,
        WifiState::Limited | WifiState::NoInternet => COLOR_STATUS_FOCUS,
        WifiState::Disconnected | WifiState::Off => COLOR_HUD_MUTED,
    }
}

fn resolve_tray_coords(
    button: &Button,
    monitor: Option<&x11::FullscreenMonitor>,
) -> (i32, i32) {
    let pointer = monitor.and_then(|mon| mon.pointer_root()).unwrap_or((0, 0));
    let rect = (|| {
        let root = button.root()?;
        let bounds = button.compute_bounds(&root)?;
        let native = button.native()?;
        let surface = native.surface()?;
        let surface = surface.downcast::<X11Surface>().ok()?;
        let (origin_x, origin_y) = monitor?.window_origin(surface.xid() as u32)?;
        Some((
            origin_x + bounds.x() as i32,
            origin_y + bounds.y() as i32,
            bounds.width() as i32,
            bounds.height() as i32,
        ))
    })()
    .unwrap_or((pointer.0, pointer.1, 1, 1));
    resolve_activate_coords(pointer, rect)
}

fn activate_tray_item(
    tx: &async_channel::Sender<TrayHostCommand>,
    key: &str,
    button: &Button,
    monitor: Option<&x11::FullscreenMonitor>,
) {
    let (x, y) = resolve_tray_coords(button, monitor);
    let _ = tx.send_blocking(TrayHostCommand::Activate {
        key: key.to_string(),
        x,
        y,
    });
}

fn context_menu_tray_item(
    tx: &async_channel::Sender<TrayHostCommand>,
    key: &str,
    button: &Button,
    monitor: Option<&x11::FullscreenMonitor>,
) {
    let (x, y) = resolve_tray_coords(button, monitor);
    let _ = tx.send_blocking(TrayHostCommand::ContextMenu {
        key: key.to_string(),
        x,
        y,
    });
}

fn popdown_all(popovers: &Rc<RefCell<Vec<Popover>>>, open: &Rc<Cell<bool>>) {
    let list = std::mem::take(&mut *popovers.borrow_mut());
    for popover in &list {
        popover.popdown();
    }
    open.set(false);
}

fn resolve_activate_coords(pointer: (i32, i32), button_rect: (i32, i32, i32, i32)) -> (i32, i32) {
    let (x, y, width, height) = button_rect;
    let inside = pointer.0 >= x
        && pointer.0 < x + width
        && pointer.1 >= y
        && pointer.1 < y + height;
    if inside {
        pointer
    } else {
        (x + width / 2, y + height / 2)
    }
}

fn pointer_inside_window(
    monitor: &x11::FullscreenMonitor,
    window: &ApplicationWindow,
) -> bool {
    let Some(pointer) = monitor.pointer_root() else {
        return false;
    };
    let Some(surface) = window.surface() else {
        return false;
    };
    let Ok(surface) = surface.downcast::<X11Surface>() else {
        return false;
    };
    let Some((origin_x, origin_y)) = monitor.window_origin(surface.xid() as u32) else {
        return false;
    };
    let (width, height) = (window.width(), window.height());
    pointer.0 >= origin_x
        && pointer.0 < origin_x + width
        && pointer.1 >= origin_y
        && pointer.1 < origin_y + height
}

fn tray_visible_policy(item_count: usize) -> (usize, usize) {
    if item_count <= 3 {
        (item_count, 0)
    } else {
        (2, item_count - 2)
    }
}

#[cfg(test)]
fn clipboard_header_budget() -> i32 {
    62 + 77 + 24 + 24 + 1 + 76 + 64 + 6 * 6
}

fn battery_hud_event(prev: Option<&BatteryInfo>, next: &BatteryInfo) -> Option<BatteryHud> {
    let prev = prev?;
    if !next.present {
        return None;
    }
    let previous_plugged = matches!(
        prev.state,
        BatteryState::Charging | BatteryState::Full
    );
    let next_plugged = matches!(next.state, BatteryState::Charging | BatteryState::Full);
    if !previous_plugged && next_plugged {
        return Some(BatteryHud::Plugged);
    }
    if previous_plugged && next.state == BatteryState::Discharging {
        return Some(BatteryHud::Unplugged);
    }
    if next.state == BatteryState::Discharging {
        if prev.percent > 10 && next.percent <= 10 {
            return Some(BatteryHud::Critical(next.percent));
        }
        if prev.percent > 20 && next.percent <= 20 {
            return Some(BatteryHud::Low(next.percent));
        }
    }
    None
}

fn wifi_hud_event(prev: Option<&WifiInfo>, next: &WifiInfo) -> Option<WifiHud> {
    let prev = prev?;
    if !next.present || prev.state == next.state {
        return None;
    }
    match next.state {
        WifiState::Off => Some(WifiHud::Off),
        WifiState::Connecting => Some(WifiHud::Connecting),
        WifiState::Limited | WifiState::NoInternet => Some(WifiHud::Limited),
        WifiState::Connected => Some(WifiHud::Connected),
        WifiState::Disconnected => None,
    }
}

fn damp_toward(current: f64, target: f64, rate: f64, dt: f64, epsilon: f64) -> (f64, bool) {
    let dt = dt.clamp(0.001, 0.033);
    let alpha = 1.0 - (-rate * dt).exp();
    let next = current + (target - current) * alpha;
    if (target - next).abs() <= epsilon {
        (target, false)
    } else {
        (next, true)
    }
}

/// Exponentially damps each RGB channel independently toward `target`.
fn damp_rgb(
    current: (f64, f64, f64),
    target: (f64, f64, f64),
    rate: f64,
    dt: f64,
    epsilon: f64,
) -> ((f64, f64, f64), bool) {
    let (r, r_anim) = damp_toward(current.0, target.0, rate, dt, epsilon);
    let (g, g_anim) = damp_toward(current.1, target.1, rate, dt, epsilon);
    let (b, b_anim) = damp_toward(current.2, target.2, rate, dt, epsilon);
    ((r, g, b), r_anim || g_anim || b_anim)
}

/// Computes elapsed frame delta in seconds from microsecond `FrameClock::frame_time()`.
fn frame_dt(last_frame_us: &Cell<i64>, now_us: i64) -> f64 {
    let prev = last_frame_us.replace(now_us);
    if prev == 0 {
        1.0 / 60.0
    } else {
        (now_us - prev).max(0) as f64 / 1_000_000.0
    }
}

/// Same as `frame_dt`, also logging dropped frames (`dt > 22ms`) when `NOTCH_PERF=1`.
fn frame_dt_perf(name: &str, last_frame_us: &Cell<i64>, now_us: i64) -> f64 {
    let prev = last_frame_us.replace(now_us);
    if prev == 0 {
        return 1.0 / 60.0;
    }
    let dt = (now_us - prev).max(0) as f64 / 1_000_000.0;
    if perf::enabled() {
        let dt_ms = dt * 1000.0;
        if dt_ms > 22.0 {
            let fps = if dt > 0.0 { 1.0 / dt } else { 0.0 };
            perf::log(&format!(
                "frame_drop ({name}): dt={dt_ms:.1}ms ({fps:.1} fps)"
            ));
        }
    }
    dt
}

/// Geometry of one bar in the unified `16×16` single-object Status Morph icon.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MorphBar {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
    alpha: f64,
}

/// Computes the 3 persistent pill-bar geometries for `Status Morph` inside a `16×16` box.
/// `morph_t = 0.0` forms a single centered `7×7` circle (`r = 3.5`);
/// `morph_t = 1.0` spreads into 3 dancing equalizer bars (`cx = 3, 8, 13`, `w = 3`, `r = 1.5`).
fn status_morph_bars(morph_t: f64, phase: f64) -> [MorphBar; 3] {
    let t = morph_t.clamp(0.0, 1.0);
    // At phase = 0.0, wave heights hit FigCraft Playing heights (8.0, 13.0, 6.0).
    let wave_h = [
        7.75 + 3.75 * (phase * 1.35 + 0.066_71).sin(),
        9.50 + 4.00 * (phase * 1.65 + 1.065_44).sin(),
        7.00 + 3.50 * (phase * 1.95 - 0.289_80).sin(),
    ];
    let target_cx = [3.0, 8.0, 13.0];

    let outer_alpha = if t <= 0.08 {
        0.0
    } else {
        ((t - 0.08) / 0.92).clamp(0.0, 1.0).powf(0.365)
    };

    let mut bars = [MorphBar {
        x: 4.5,
        y: 4.5,
        w: 7.0,
        h: 7.0,
        r: 3.5,
        alpha: 0.0,
    }; 3];

    for i in 0..3 {
        let cx = 8.0 + (target_cx[i] - 8.0) * t;
        let w = 7.0 + (3.0 - 7.0) * t;
        let h = 7.0 + (wave_h[i] - 7.0) * t;
        let r = (w.min(h) / 2.0).max(0.0);
        let alpha = if i == 1 { 1.0 } else { outer_alpha };
        bars[i] = MorphBar {
            x: cx - w / 2.0,
            y: 8.0 - h / 2.0,
            w,
            h,
            r,
            alpha,
        };
    }

    bars
}

/// Concentric scrubber geometry interpolated from `hover_t` (`0.0 = default`, `1.0 = hovered`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct ScrubberGeometry {
    track_h: f64,
    track_r: f64,
    track_alpha: f64,
    thumb_r: f64,
    thumb_alpha: f64,
}

fn scrubber_geometry(hover_t: f64) -> ScrubberGeometry {
    let t = hover_t.clamp(0.0, 1.0);
    let track_h = 3.0 + 2.0 * t;
    ScrubberGeometry {
        track_h,
        track_r: track_h / 2.0,
        track_alpha: 0.16 + 0.08 * t,
        thumb_r: 1.5 + 3.5 * t,
        thumb_alpha: t,
    }
}

/// Fullscreen auto-hide top-edge slide geometry (`t = 1.0` visible at y=6.0, `0.0` hidden at y=-40.0).
fn fullscreen_slide_geometry(t: f64) -> (f64, f64) {
    let t = t.clamp(0.0, 1.0);
    let y = FS_HIDDEN_MARGIN_TOP + (TOP_GAP as f64 - FS_HIDDEN_MARGIN_TOP) * t;
    (y, t)
}

/// Target collapsed pill width (`224` idle/single-activity, `288` dual media+timer, `>=264` HUD).
fn collapsed_pill_target_width(has_media: bool, timer_active: bool, hud_active: bool) -> i32 {
    if hud_active {
        264.max(if has_media && timer_active {
            COLLAPSED_DUAL_WIDTH
        } else {
            0
        })
    } else if has_media && timer_active {
        COLLAPSED_DUAL_WIDTH
    } else {
        COLLAPSED_WIDTH
    }
}

/// Option A cross-morph opacity of `pill_bar` across spring progress `p`:
/// fades `1.0 -> 0.0` over `p: 0.0 -> 0.35` so the expanded Bento HUD has zero duplicate header.
fn pill_cross_morph_opacity(p: f64) -> f64 {
    (1.0 - (p.clamp(0.0, 1.0) / 0.35)).clamp(0.0, 1.0)
}

fn format_next_phase_cta(next_mode: TimerMode, next_minutes: u64) -> String {
    let phase = match next_mode {
        TimerMode::Focus => "Focus",
        TimerMode::Break => "Break",
    };
    format!("Start {next_minutes}m {phase}")
}

fn sync_pin_cue(
    shell: &GtkBox,
    pin_btn: &Button,
    pin_icon: &DrawingArea,
    pin_icon_state: &Cell<bool>,
    expanded: bool,
    pinned: bool,
) {
    let show_pinned = expanded && pinned;
    set_css_class_if(shell, "notch-shell-pinned", show_pinned);
    set_css_class_if(pin_btn, "pin-btn-active", pinned);
    if pin_icon_state.get() != pinned {
        pin_icon_state.set(pinned);
        pin_icon.queue_draw();
    }
    set_tooltip_if_changed(
        pin_btn,
        Some(if pinned {
            "Unpin HUD (Super+N)"
        } else {
            "Pin HUD (Super+N)"
        }),
    );
    let label = if pinned { "Unpin HUD" } else { "Pin HUD" };
    pin_btn.update_property(&[gtk4::accessible::Property::Label(label)]);
}

/// Traces a rounded rectangle path in Cairo, degrading cleanly to a circle when `w == h == 2r`.
#[derive(Clone)]
struct SystemGlyphState {
    battery_present: Rc<Cell<bool>>,
    wifi_present: Rc<Cell<bool>>,
    battery_target_pct: Rc<Cell<f64>>,
    battery_display_pct: Rc<Cell<f64>>,
    battery_target_color: Rc<Cell<(f64, f64, f64)>>,
    battery_display_color: Rc<Cell<(f64, f64, f64)>>,
    battery_target_bolt: Rc<Cell<f64>>,
    battery_display_bolt: Rc<Cell<f64>>,
    wifi_target_band: Rc<Cell<u8>>,
    wifi_display_band: Rc<Cell<f64>>,
    wifi_target_color: Rc<Cell<(f64, f64, f64)>>,
    wifi_display_color: Rc<Cell<(f64, f64, f64)>>,
    wifi_target_alpha: Rc<Cell<f64>>,
    wifi_display_alpha: Rc<Cell<f64>>,
    wifi_target_slash: Rc<Cell<f64>>,
    wifi_display_slash: Rc<Cell<f64>>,
    wifi_target_dot: Rc<Cell<f64>>,
    wifi_display_dot: Rc<Cell<f64>>,
    anim_active: Rc<Cell<bool>>,
    last_frame_us: Rc<Cell<i64>>,
}

impl SystemGlyphState {
    fn new() -> Self {
        Self {
            battery_present: Rc::new(Cell::new(false)),
            wifi_present: Rc::new(Cell::new(false)),
            battery_target_pct: Rc::new(Cell::new(0.0)),
            battery_display_pct: Rc::new(Cell::new(0.0)),
            battery_target_color: Rc::new(Cell::new(COLOR_SYSTEM_NEUTRAL)),
            battery_display_color: Rc::new(Cell::new(COLOR_SYSTEM_NEUTRAL)),
            battery_target_bolt: Rc::new(Cell::new(0.0)),
            battery_display_bolt: Rc::new(Cell::new(0.0)),
            wifi_target_band: Rc::new(Cell::new(0)),
            wifi_display_band: Rc::new(Cell::new(0.0)),
            wifi_target_color: Rc::new(Cell::new(COLOR_HUD_MUTED)),
            wifi_display_color: Rc::new(Cell::new(COLOR_HUD_MUTED)),
            wifi_target_alpha: Rc::new(Cell::new(0.0)),
            wifi_display_alpha: Rc::new(Cell::new(0.0)),
            wifi_target_slash: Rc::new(Cell::new(0.0)),
            wifi_display_slash: Rc::new(Cell::new(0.0)),
            wifi_target_dot: Rc::new(Cell::new(0.0)),
            wifi_display_dot: Rc::new(Cell::new(0.0)),
            anim_active: Rc::new(Cell::new(false)),
            last_frame_us: Rc::new(Cell::new(0)),
        }
    }

    fn apply(
        &self,
        area: &DrawingArea,
        battery: Option<BatteryInfo>,
        wifi: Option<WifiInfo>,
    ) {
        self.battery_present.set(battery.is_some());
        self.wifi_present.set(wifi.is_some());

        if let Some(info) = battery {
            self.battery_target_pct.set(info.percent as f64);
            self.battery_target_color
                .set(battery_tone(info.percent, info.state));
            self.battery_target_bolt
                .set(if info.state == BatteryState::Charging { 1.0 } else { 0.0 });
        } else {
            self.battery_target_pct.set(0.0);
            self.battery_target_color.set(COLOR_SYSTEM_NEUTRAL);
            self.battery_target_bolt.set(0.0);
        }

        if let Some(info) = wifi {
            let strength = info.strength.unwrap_or(0);
            let band = match info.state {
                WifiState::Connected | WifiState::Limited | WifiState::NoInternet => {
                    next_signal_band(self.wifi_target_band.get(), strength)
                }
                WifiState::Connecting => 3,
                WifiState::Disconnected | WifiState::Off => 0,
            };
            self.wifi_target_band.set(band);
            self.wifi_target_color.set(wifi_tone(info.state));
            self.wifi_target_alpha.set(match info.state {
                WifiState::Connected | WifiState::Limited | WifiState::NoInternet => 1.0,
                WifiState::Connecting => 0.5,
                WifiState::Disconnected => 0.18,
                WifiState::Off => 0.35,
            });
            self.wifi_target_slash
                .set(if info.state == WifiState::Off { 1.0 } else { 0.0 });
            self.wifi_target_dot.set(if matches!(
                info.state,
                WifiState::Limited | WifiState::NoInternet
            ) {
                1.0
            } else {
                0.0
            });
        } else {
            self.wifi_target_band.set(0);
            self.wifi_target_color.set(COLOR_HUD_MUTED);
            self.wifi_target_alpha.set(0.0);
            self.wifi_target_slash.set(0.0);
            self.wifi_target_dot.set(0.0);
        }

        self.ensure_anim(area);
    }

    fn ensure_anim(&self, area: &DrawingArea) {
        if gtk4::Settings::default().is_some_and(|settings| !settings.is_gtk_enable_animations()) {
            self.battery_display_pct.set(self.battery_target_pct.get());
            self.battery_display_color.set(self.battery_target_color.get());
            self.battery_display_bolt.set(self.battery_target_bolt.get());
            self.wifi_display_band.set(self.wifi_target_band.get() as f64);
            self.wifi_display_color.set(self.wifi_target_color.get());
            self.wifi_display_alpha.set(self.wifi_target_alpha.get());
            self.wifi_display_slash.set(self.wifi_target_slash.get());
            self.wifi_display_dot.set(self.wifi_target_dot.get());
            area.queue_draw();
            return;
        }
        if self.anim_active.get() {
            return;
        }
        self.anim_active.set(true);
        self.last_frame_us.set(0);
        let state = self.clone();
        let area = area.clone();
        area.add_tick_callback(move |area, clock| {
            let dt = frame_dt(&state.last_frame_us, clock.frame_time());
            let (pct, pct_anim) = damp_toward(
                state.battery_display_pct.get(),
                state.battery_target_pct.get(),
                12.0,
                dt,
                0.01,
            );
            state.battery_display_pct.set(pct);
            let (color, color_anim) = damp_rgb(
                state.battery_display_color.get(),
                state.battery_target_color.get(),
                12.0,
                dt,
                0.003,
            );
            state.battery_display_color.set(color);
            let (bolt, bolt_anim) = damp_toward(
                state.battery_display_bolt.get(),
                state.battery_target_bolt.get(),
                18.0,
                dt,
                0.005,
            );
            state.battery_display_bolt.set(bolt);
            let (band, band_anim) = damp_toward(
                state.wifi_display_band.get(),
                state.wifi_target_band.get() as f64,
                18.0,
                dt,
                0.005,
            );
            state.wifi_display_band.set(band);
            let (wifi_color, wifi_color_anim) = damp_rgb(
                state.wifi_display_color.get(),
                state.wifi_target_color.get(),
                12.0,
                dt,
                0.003,
            );
            state.wifi_display_color.set(wifi_color);
            let (alpha, alpha_anim) = damp_toward(
                state.wifi_display_alpha.get(),
                state.wifi_target_alpha.get(),
                20.0,
                dt,
                0.005,
            );
            state.wifi_display_alpha.set(alpha);
            let (slash, slash_anim) = damp_toward(
                state.wifi_display_slash.get(),
                state.wifi_target_slash.get(),
                20.0,
                dt,
                0.005,
            );
            state.wifi_display_slash.set(slash);
            let (dot, dot_anim) = damp_toward(
                state.wifi_display_dot.get(),
                state.wifi_target_dot.get(),
                20.0,
                dt,
                0.005,
            );
            state.wifi_display_dot.set(dot);
            area.queue_draw();

            if !pct_anim
                && !color_anim
                && !bolt_anim
                && !band_anim
                && !wifi_color_anim
                && !alpha_anim
                && !slash_anim
                && !dot_anim
            {
                state.anim_active.set(false);
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    }

    fn draw(&self, cr: &gtk4::cairo::Context) {
        let bat = self.battery_present.get();
        let wifi = self.wifi_present.get();
        if bat {
            let _ = cr.save();
            if !wifi {
                cr.translate(8.0, 0.0);
            }
            let pct = (self.battery_display_pct.get() / 100.0).clamp(0.0, 1.0);
            let (r, g, b) = self.battery_display_color.get();
            cr.set_source_rgba(0.898, 0.906, 0.922, 0.55);
            cr.set_line_width(1.0);
            cairo_rounded_rect(cr, 0.5, 3.5, 15.0, 9.0, 2.0);
            let _ = cr.stroke();
            let fill_w = if pct <= 0.01 {
                2.0
            } else {
                (12.0 * pct).max(2.0)
            };
            cr.set_source_rgba(r, g, b, 1.0);
            cairo_rounded_rect(cr, 2.0, 5.0, fill_w, 6.0, 1.0);
            let _ = cr.fill();
            cr.set_source_rgba(0.898, 0.906, 0.922, 0.65);
            cairo_rounded_rect(cr, 16.0, 6.0, 2.0, 4.0, 1.0);
            let _ = cr.fill();
            let bolt = self.battery_display_bolt.get();
            if bolt > 0.01 {
                cr.set_source_rgba(0.988, 0.827, 0.302, bolt);
                cr.move_to(8.5, 3.5);
                cr.line_to(5.4, 8.4);
                cr.line_to(7.6, 8.4);
                cr.line_to(6.2, 12.5);
                cr.line_to(10.0, 7.2);
                cr.line_to(7.8, 7.2);
                cr.close_path();
                let _ = cr.fill();
            }
            let _ = cr.restore();
        }

        if wifi {
            let _ = cr.save();
            if !bat {
                cr.translate(-11.0, 0.0);
            }
            let band = self.wifi_display_band.get();
            let (r, g, b) = self.wifi_display_color.get();
            let alpha = self.wifi_display_alpha.get();
            cr.set_line_width(1.2);
            cr.set_line_cap(gtk4::cairo::LineCap::Round);
            for (index, radius) in [3.0_f64, 5.0, 6.8].into_iter().enumerate() {
                let arc_alpha = if band <= 0.01 {
                    alpha
                } else {
                    ((band - index as f64).clamp(0.0, 1.0)) * alpha
                };
                if arc_alpha <= 0.01 {
                    continue;
                }
                cr.set_source_rgba(r, g, b, arc_alpha);
                cr.arc(28.0, 13.0, radius, -2.45, -0.69);
                let _ = cr.stroke();
            }
            let dot = self.wifi_display_dot.get();
            if dot > 0.01 {
                cr.set_source_rgba(0.961, 0.620, 0.043, dot);
                cr.arc(28.0, 13.0, 1.0, 0.0, 2.0 * PI);
                let _ = cr.fill();
            }
            let slash = self.wifi_display_slash.get();
            if slash > 0.01 {
                cr.set_source_rgba(0.612, 0.639, 0.686, slash);
                cr.move_to(23.0, 4.0);
                cr.line_to(33.0, 14.0);
                let _ = cr.stroke();
            }
            let _ = cr.restore();
        }
    }
}

fn cairo_rounded_rect(cr: &gtk4::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let r = r.clamp(0.0, (w / 2.0).min(h / 2.0));
    if r <= 0.01 {
        cr.rectangle(x, y, w, h);
        return;
    }
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 3.0 * PI / 2.0);
    cr.close_path();
}

struct ClipRowEntry {
    text: String,
    row: GtkBox,
    copy_btn: Button,
    hint_label: Label,
    pin_btn: Button,
    pin_icon: DrawingArea,
    pin_icon_state: Rc<Cell<bool>>,
    anim_y: f64,
    target_y: f64,
    opacity: f64,
    target_opacity: f64,
    removing: bool,
    slot_idx: Option<usize>,
}

#[allow(clippy::too_many_arguments)]
pub fn build_ui(
    app: &Application,
    tray_rx: Receiver<TrayCommand>,
    hover_expand_flag: Arc<AtomicBool>,
    autostart_flag: Arc<AtomicBool>,
    hotkey_ok_flag: Arc<AtomicBool>,
    refresh_tray: Arc<dyn Fn() + Send + Sync>,
    system_rx: Receiver<SystemEvent>,
    tray_events_rx: Receiver<TrayEvent>,
    tray_cmd_tx: async_channel::Sender<TrayHostCommand>,
) {
    let _ = &tray_cmd_tx;
    load_css();
    let persisted = crate::state::PersistedState::load();
    hover_expand_flag.store(persisted.hover_expand, Ordering::Relaxed);
    let hover_expand = Rc::new(Cell::new(persisted.hover_expand));
    let monitor_pref: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(persisted.monitor.clone()));

    // Fixed X11 window size so Muffin never re-places or shifts it during animations.
    let window = ApplicationWindow::builder()
        .application(app)
        .title("Notch")
        .decorated(false)
        .resizable(false)
        .default_width(WINDOW_WIDTH)
        .default_height(WINDOW_HEIGHT)
        .build();
    window.set_size_request(WINDOW_WIDTH, WINDOW_HEIGHT);
    window.add_css_class("notch-window");

    let stage_fixed = Fixed::new();
    stage_fixed.set_size_request(WINDOW_WIDTH, WINDOW_HEIGHT);
    stage_fixed.set_overflow(Overflow::Hidden);

    let shell_slot = GtkBox::new(Orientation::Vertical, 0);
    shell_slot.set_size_request(WINDOW_WIDTH, -1);

    // Floating capsule shell
    let shell = GtkBox::new(Orientation::Vertical, 0);
    shell.add_css_class("notch-shell");
    shell.set_halign(Align::Center);
    shell.set_valign(Align::Start);
    shell.set_size_request(COLLAPSED_WIDTH, COLLAPSED_HEIGHT);
    shell.set_overflow(gtk4::Overflow::Hidden);

    // Collapsed pill bar (overlaid at y=0; cross-morphs 1.0 -> 0.0 over p: 0.0 -> 0.35 on expand)
    let pill_bar = GtkBox::new(Orientation::Horizontal, 8);
    pill_bar.add_css_class("pill-bar");
    pill_bar.set_size_request(COLLAPSED_WIDTH, COLLAPSED_HEIGHT);
    pill_bar.set_halign(Align::Center);
    pill_bar.set_valign(Align::Start);

    let eq_phase = Rc::new(Cell::new(0.0_f64));
    let eq_playing = Rc::new(Cell::new(false));
    let status_morph_t = Rc::new(Cell::new(0.0_f64));
    let pill_status_color = Rc::new(Cell::new(COLOR_STATUS_IDLE));
    let pill_status_display_color = Rc::new(Cell::new(COLOR_STATUS_IDLE));
    let media_status_color = Rc::new(Cell::new(COLOR_STATUS_IDLE));
    let media_status_display_color = Rc::new(Cell::new(COLOR_STATUS_IDLE));
    let pill_status_morph =
        build_status_morph_area(&status_morph_t, &eq_phase, &pill_status_display_color);

    let title = Label::new(Some("Notch"));
    title.add_css_class("pill-title");
    title.set_hexpand(true);
    title.set_halign(Align::Start);
    title.set_ellipsize(gtk4::pango::EllipsizeMode::End);

    let clock_label = Label::new(Some(&Local::now().format("%H:%M").to_string()));
    clock_label.add_css_class("pill-clock");
    clock_label.set_size_request(34, -1);
    clock_label.set_halign(Align::End);
    clock_label.set_xalign(1.0);
    clock_label.set_can_target(false);

    let system_state = SystemGlyphState::new();
    let system_cluster_area = DrawingArea::builder()
        .content_width(34)
        .content_height(16)
        .halign(Align::Center)
        .valign(Align::Center)
        .build();
    system_cluster_area.add_css_class("pill-system");
    system_cluster_area.add_css_class("pill-system-hidden");
    system_cluster_area.set_can_target(false);
    let draw_state = system_state.clone();
    system_cluster_area.set_draw_func(move |_, cr, _, _| draw_state.draw(cr));

    let system_host = Overlay::new();
    system_host.set_size_request(34, 16);
    system_host.set_valign(Align::Center);
    system_host.set_can_target(false);
    system_host.set_child(Some(&clock_label));
    system_host.add_overlay(&system_cluster_area);
    let system_visible = Rc::new(Cell::new(false));

    let pill_timer_badge = GtkBox::new(Orientation::Horizontal, 0);
    pill_timer_badge.add_css_class("pill-timer-badge");
    pill_timer_badge.set_hexpand(false);
    pill_timer_badge.set_valign(Align::Center);
    pill_timer_badge.set_opacity(0.0);
    pill_timer_badge.set_visible(false);
    let pill_timer_inner = GtkBox::new(Orientation::Horizontal, 3);
    pill_timer_inner.set_halign(Align::Center);
    pill_timer_inner.set_valign(Align::Center);
    pill_timer_inner.set_hexpand(true);
    let pill_timer_label = Label::new(Some("25:00"));
    pill_timer_label.add_css_class("pill-timer-text");
    let pill_timer_pause_icon = DrawingArea::builder()
        .content_width(7)
        .content_height(10)
        .valign(Align::Center)
        .build();
    pill_timer_pause_icon.set_visible(false);
    pill_timer_pause_icon.set_draw_func(|_, cr, _, _| {
        let (r, g, b) = COLOR_STATUS_PAUSED;
        cr.set_source_rgba(r, g, b, 1.0);
        cairo_rounded_rect(cr, 0.5, 1.0, 2.0, 8.0, 0.8);
        let _ = cr.fill();
        cairo_rounded_rect(cr, 4.5, 1.0, 2.0, 8.0, 0.8);
        let _ = cr.fill();
    });
    pill_timer_inner.append(&pill_timer_label);
    pill_timer_inner.append(&pill_timer_pause_icon);
    pill_timer_badge.append(&pill_timer_inner);

    pill_bar.append(&pill_status_morph);
    pill_bar.append(&title);
    pill_bar.append(&pill_timer_badge);
    pill_bar.append(&system_host);

    // Transient Volume / Brightness / Caps Lock HUD overlay inside pill_bar
    let hud_active = Rc::new(Cell::new(false));
    let hud_mode = Rc::new(Cell::new(HudMode::Bar));
    let hud_bar_icon = Rc::new(Cell::new(HudBarIcon::Volume {
        waves: 3,
        muted: false,
    }));
    let hud_progress = Rc::new(Cell::new(0.0_f64));
    let hud_display_progress = Rc::new(Cell::new(0.0_f64));
    let hud_opacity = Rc::new(Cell::new(0.0_f64));
    let hud_color = Rc::new(Cell::new(COLOR_STATUS_PLAYING));
    let hud_display_color = Rc::new(Cell::new(COLOR_STATUS_PLAYING));
    let (
        hud_box,
        hud_icon,
        hud_caps_area,
        hud_caps_title,
        hud_bar_area,
        hud_switch_area,
        hud_pct_label,
    ) = build_hud_strip(
        &hud_mode,
        &hud_bar_icon,
        &hud_display_progress,
        &hud_display_color,
    );
    pill_bar.append(&hud_box);

    // Expanded HUD body inside a zero-min-size clipping viewport so shell morphs
    // smoothly 224×34 -> 408×382 without layout snaps or first-expand visibility hitches.
    let expanded_body = GtkBox::new(Orientation::Vertical, 2);
    expanded_body.add_css_class("expanded-body");
    expanded_body.set_size_request(EXPANDED_INNER_WIDTH, -1);
    expanded_body.set_opacity(0.0);

    let expanded_clip = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::External)
        .vscrollbar_policy(PolicyType::External)
        .propagate_natural_width(false)
        .propagate_natural_height(false)
        .min_content_width(0)
        .min_content_height(0)
        .hexpand(true)
        .vexpand(true)
        .focusable(false)
        .child(&expanded_body)
        .build();
    expanded_clip.set_can_target(false);
    expanded_clip.set_sensitive(false);

    let TopBarWidgets {
        root: topbar_root,
        pin_btn,
        pin_icon,
        pin_icon_state,
        caffeine_btn,
        caffeine_icon,
        caffeine_icon_state,
        calendar_btn,
        calendar_icon,
        calendar_icon_soon,
        controls_btn,
        battery_btn,
        wifi_btn,
        bt_btn,
        battery_icon,
        wifi_icon,
        bt_icon,
        battery_icon_state,
        wifi_icon_state,
        bt_icon_state,
        tray_strip,
    } = build_topbar();
    topbar_root.set_opacity(0.0);

    let home_page = GtkBox::new(Orientation::Vertical, 8);
    home_page.set_size_request(PAGE_BODY_WIDTH, PAGE_BODY_HEIGHT);

    // Top Bento row: Media (left) + Timer (right)
    let bento_top = GtkBox::new(Orientation::Horizontal, 8);
    bento_top.set_homogeneous(false);

    let media_state: Rc<RefCell<Option<MediaInfo>>> = Rc::new(RefCell::new(None));
    let media_progress = Rc::new(Cell::new(0.0_f64));
    let media_display_progress = Rc::new(Cell::new(0.0_f64));
    let media_ui_opacity = Rc::new(Cell::new(0.0_f64));
    let media_art_opacity = Rc::new(Cell::new(0.0_f64));
    let media_has_media_target = Rc::new(Cell::new(false));
    let media_has_art_target = Rc::new(Cell::new(false));
    let prev_has_media = Rc::new(Cell::new(false));
    let scrubber_hovered = Rc::new(Cell::new(false));
    let scrubber_hover_t = Rc::new(Cell::new(0.0_f64));
    let MediaCardWidgets {
        card: media_card,
        scrim: media_scrim,
        empty_overlay: media_empty_overlay,
        info_box: media_info_box,
        title: media_title,
        artist: media_artist,
        art: media_art,
        player_btn: media_player_btn,
        player_label: media_player_label,
        status_morph: media_status_morph,
        scrubber_box: media_scrubber_box,
        scrubber_area: media_scrubber_area,
        pos_label: media_pos_label,
        len_label: media_len_label,
        controls: media_controls,
        prev_btn: media_prev,
        toggle_btn: media_toggle,
        next_btn: media_next,
    } = build_media_card(
        &status_morph_t,
        &eq_phase,
        &media_status_display_color,
        &media_display_progress,
        &scrubber_hover_t,
    );
    media_card.set_size_request(196, 176);
    media_card.set_hexpand(true);

    let timer_state = Rc::new(RefCell::new(TimerState::with_defaults(
        persisted.focus_minutes,
        persisted.break_minutes,
        persisted.auto_transition,
    )));
    let timer_progress = Rc::new(Cell::new(1.0_f64));
    let timer_display_progress = Rc::new(Cell::new(1.0_f64));
    let timer_color = Rc::new(Cell::new(COLOR_STATUS_FOCUS));
    let timer_display_color = Rc::new(Cell::new(COLOR_STATUS_FOCUS));
    let (
        timer_card,
        timer_readout,
        timer_sub,
        timer_preset_label,
        timer_hit_box,
        timer_bar_area,
        session_dots,
        minus_btn,
        plus_btn,
        focus_btn,
        break_btn,
        auto_btn,
        timer_toggle_btn,
        next_phase_btn,
        reset_btn,
    ) = build_pomodoro_card(&timer_display_progress, &timer_display_color);
    timer_card.set_size_request(182, 176);
    timer_card.set_hexpand(false);

    bento_top.append(&media_card);
    bento_top.append(&timer_card);

    // Bottom Bento row: Clipboard (full width)
    let clip_history = Rc::new(RefCell::new(ClipboardHistory::default()));
    clip_history.borrow_mut().seed_pinned(persisted.pinned_clips);
    let ClipboardCardWidgets {
        card: clip_card,
        stack: bottom_stack,
        tab_clip_btn,
        tab_shelf_btn,
        fixed: clip_fixed,
        empty_label: clip_empty_label,
        shelf_list,
        shelf_empty_box,
        status: clip_status,
        clear_btn: clip_clear_btn,
    } = build_clipboard_card();

    home_page.append(&bento_top);
    home_page.append(&clip_card);

    let save_app_state: Rc<dyn Fn()> = {
        let timer_state = timer_state.clone();
        let clip_history = clip_history.clone();
        let hover_expand = hover_expand.clone();
        let monitor_pref = monitor_pref.clone();
        let mirror_tray = persisted.mirror_tray;
        Rc::new(move || {
            let st_timer = timer_state.borrow();
            let st = crate::state::PersistedState {
                auto_transition: st_timer.auto_transition,
                focus_minutes: st_timer.focus_minutes,
                break_minutes: st_timer.break_minutes,
                hover_expand: hover_expand.get(),
                mirror_tray,
                monitor: monitor_pref.borrow().clone(),
                pinned_clips: clip_history.borrow().pinned_texts(),
            };
            st.save();
        })
    };

    expanded_body.append(&topbar_root);
    expanded_body.append(&home_page);

    let shell_overlay = Overlay::new();
    shell_overlay.set_hexpand(true);
    shell_overlay.set_vexpand(true);
    shell_overlay.set_child(Some(&expanded_clip));
    shell_overlay.add_overlay(&pill_bar);
    shell.append(&shell_overlay);
    shell_slot.append(&shell);
    stage_fixed.put(&shell_slot, 0.0, TOP_GAP as f64);
    window.set_child(Some(&stage_fixed));

    let collapsed_width = Rc::new(Cell::new(COLLAPSED_WIDTH));
    let anim_collapsed_width = Rc::new(Cell::new(COLLAPSED_WIDTH as f64));
    let last_pill_wi = Rc::new(Cell::new(COLLAPSED_WIDTH));
    let pill_badge_opacity = Rc::new(Cell::new(0.0_f64));
    let pill_badge_target = Rc::new(Cell::new(0.0_f64));
    let cached_art_source: Rc<RefCell<Option<Arc<Vec<u8>>>>> = Rc::new(RefCell::new(None));
    let cached_art_texture: Rc<RefCell<Option<gdk::Texture>>> = Rc::new(RefCell::new(None));
    let x11_mon = Rc::new(x11::FullscreenMonitor::connect());
    let popovers: Rc<RefCell<Vec<Popover>>> = Rc::new(RefCell::new(Vec::new()));
    let popover_open = Rc::new(Cell::new(false));
    let is_expanded = Rc::new(Cell::new(false));
    let spring_active = Rc::new(Cell::new(false));
    let fs_hidden = Rc::new(Cell::new(false));
    let fs_slide_t = Rc::new(Cell::new(1.0_f64));
    let fs_anim_active = Rc::new(Cell::new(false));
    let fs_last_frame_us = Rc::new(Cell::new(0_i64));
    let hud_timer: Rc<RefCell<Option<SourceId>>> = Rc::new(RefCell::new(None));
    let pill_anim_active = Rc::new(Cell::new(false));
    let pill_last_frame_us = Rc::new(Cell::new(0_i64));
    let status_anim_active = Rc::new(Cell::new(false));
    let status_last_frame_us = Rc::new(Cell::new(0_i64));
    let eq_phase_timer_active = Rc::new(Cell::new(false));
    let media_anim_active = Rc::new(Cell::new(false));
    let media_last_frame_us = Rc::new(Cell::new(0_i64));
    let timer_anim_active = Rc::new(Cell::new(false));
    let timer_last_frame_us = Rc::new(Cell::new(0_i64));

    let ensure_fs_anim = {
        let stage_fixed = stage_fixed.clone();
        let shell_slot = shell_slot.clone();
        let shell = shell.clone();
        let window = window.clone();
        let fs_hidden = fs_hidden.clone();
        let fs_slide_t = fs_slide_t.clone();
        let fs_anim_active = fs_anim_active.clone();
        let fs_last_frame_us = fs_last_frame_us.clone();
        Rc::new(move || {
            let target = if fs_hidden.get() { 0.0 } else { 1.0 };
            if fs_anim_active.get() || (fs_slide_t.get() - target).abs() <= f64::EPSILON {
                if fs_hidden.get() && fs_slide_t.get() <= 0.01 && window.is_visible() {
                    window.set_visible(false);
                }
                return;
            }
            fs_anim_active.set(true);
            fs_last_frame_us.set(0);

            let stage_fixed = stage_fixed.clone();
            let shell_slot = shell_slot.clone();
            let window = window.clone();
            let fs_hidden = fs_hidden.clone();
            let fs_slide_t = fs_slide_t.clone();
            let fs_anim_active = fs_anim_active.clone();
            let fs_last_frame_us = fs_last_frame_us.clone();

            shell.add_tick_callback(move |_, clock| {
                let dt = frame_dt(&fs_last_frame_us, clock.frame_time());
                let target = if fs_hidden.get() { 0.0 } else { 1.0 };
                let (next_t, still_anim) = damp_toward(fs_slide_t.get(), target, 16.0, dt, 0.01);
                fs_slide_t.set(next_t);
                let (y, opacity) = fullscreen_slide_geometry(next_t);
                stage_fixed.move_(&shell_slot, 0.0, y);
                shell_slot.set_opacity(opacity);

                if fs_hidden.get() && next_t <= 0.01 {
                    window.set_visible(false);
                    fs_anim_active.set(false);
                    return glib::ControlFlow::Break;
                }

                if still_anim {
                    glib::ControlFlow::Continue
                } else {
                    fs_anim_active.set(false);
                    glib::ControlFlow::Break
                }
            });
        })
    };

    let ensure_pill_anim = {
        let shell = shell.clone();
        let pill_bar = pill_bar.clone();
        let pill_status_morph = pill_status_morph.clone();
        let window = window.clone();
        let is_expanded = is_expanded.clone();
        let spring_active = spring_active.clone();
        let fs_hidden = fs_hidden.clone();
        let collapsed_width = collapsed_width.clone();
        let anim_collapsed_width = anim_collapsed_width.clone();
        let last_pill_wi = last_pill_wi.clone();
        let pill_badge_opacity = pill_badge_opacity.clone();
        let pill_badge_target = pill_badge_target.clone();
        let hud_active = hud_active.clone();
        let hud_mode = hud_mode.clone();
        let hud_box = hud_box.clone();
        let hud_progress = hud_progress.clone();
        let hud_display_progress = hud_display_progress.clone();
        let hud_color = hud_color.clone();
        let hud_display_color = hud_display_color.clone();
        let hud_opacity = hud_opacity.clone();
        let hud_icon = hud_icon.clone();
        let hud_bar_area = hud_bar_area.clone();
        let hud_caps_area = hud_caps_area.clone();
        let hud_switch_area = hud_switch_area.clone();
        let title = title.clone();
        let clock_label = clock_label.clone();
        let system_host = system_host.clone();
        let system_cluster_area = system_cluster_area.clone();
        let system_visible = system_visible.clone();
        let pill_status_morph = pill_status_morph.clone();
        let pill_timer_badge = pill_timer_badge.clone();
        let pill_anim_active = pill_anim_active.clone();
        let pill_last_frame_us = pill_last_frame_us.clone();
        Rc::new(move || {
            if pill_anim_active.get() {
                return;
            }
            pill_anim_active.set(true);
            pill_last_frame_us.set(0);

            let collapsed_width = collapsed_width.clone();
            let anim_collapsed_width = anim_collapsed_width.clone();
            let last_pill_wi = last_pill_wi.clone();
            let pill_badge_opacity = pill_badge_opacity.clone();
            let pill_badge_target = pill_badge_target.clone();
            let is_expanded = is_expanded.clone();
            let spring_active = spring_active.clone();
            let fs_hidden = fs_hidden.clone();
            let hud_active = hud_active.clone();
            let hud_mode = hud_mode.clone();
            let hud_box = hud_box.clone();
            let hud_progress = hud_progress.clone();
            let hud_display_progress = hud_display_progress.clone();
            let hud_color = hud_color.clone();
            let hud_display_color = hud_display_color.clone();
            let hud_opacity = hud_opacity.clone();
            let hud_icon = hud_icon.clone();
            let hud_bar_area = hud_bar_area.clone();
            let hud_caps_area = hud_caps_area.clone();
            let hud_switch_area = hud_switch_area.clone();
            let title = title.clone();
            let clock_label = clock_label.clone();
            let system_host = system_host.clone();
            let system_cluster_area = system_cluster_area.clone();
            let system_visible = system_visible.clone();
            let pill_status_morph = pill_status_morph.clone();
            let pill_timer_badge = pill_timer_badge.clone();
            let pill_bar = pill_bar.clone();
            let window = window.clone();
            let pill_anim_active = pill_anim_active.clone();
            let pill_last_frame_us = pill_last_frame_us.clone();

            shell.add_tick_callback(move |shell_widget, clock| {
                let dt = frame_dt_perf("pill", &pill_last_frame_us, clock.frame_time());

                let target_w = collapsed_width.get() as f64;
                let (final_w, w_anim) =
                    damp_toward(anim_collapsed_width.get(), target_w, 16.0, dt, 0.5);
                anim_collapsed_width.set(final_w);

                let target_op = if hud_active.get() && !is_expanded.get() {
                    1.0
                } else {
                    0.0
                };
                let (final_op, op_anim) =
                    damp_toward(hud_opacity.get(), target_op, 18.0, dt, 0.015);
                hud_opacity.set(final_op);

                let target_bar = hud_progress.get();
                let (final_bar, bar_anim) =
                    damp_toward(hud_display_progress.get(), target_bar, 20.0, dt, 0.005);
                hud_display_progress.set(final_bar);

                let (final_col, col_anim) =
                    damp_rgb(hud_display_color.get(), hud_color.get(), 14.0, dt, 0.004);
                hud_display_color.set(final_col);

                let badge_target = pill_badge_target.get();
                let badge_rate = if badge_target > pill_badge_opacity.get() {
                    16.0
                } else {
                    20.0
                };
                let (final_badge_op, badge_anim) = if final_op > 0.02 {
                    (0.0, false)
                } else {
                    damp_toward(pill_badge_opacity.get(), badge_target, badge_rate, dt, 0.015)
                };
                pill_badge_opacity.set(final_badge_op);

                if final_op > 0.02 {
                    set_visible_if_changed(&hud_box, true);
                    hud_box.set_opacity(final_op);
                    set_visible_if_changed(&title, false);
                    set_visible_if_changed(&clock_label, false);
                    set_visible_if_changed(&system_host, false);
                    set_visible_if_changed(&system_cluster_area, false);
                    set_visible_if_changed(&pill_status_morph, false);
                    pill_timer_badge.set_opacity(0.0);
                    set_visible_if_changed(&pill_timer_badge, false);
                    match hud_mode.get() {
                        HudMode::Bar => {
                            hud_icon.queue_draw();
                            hud_bar_area.queue_draw();
                        }
                        HudMode::Toggle(_) => {
                            hud_caps_area.queue_draw();
                            hud_switch_area.queue_draw();
                        }
                    }
                } else {
                    if hud_box.get_visible() {
                        hud_box.set_opacity(0.0);
                        hud_box.set_visible(false);
                        set_visible_if_changed(&pill_status_morph, true);
                        pill_status_morph.queue_draw();
                    }
                    set_visible_if_changed(&title, true);
                    set_visible_if_changed(&clock_label, true);
                    set_visible_if_changed(&system_host, true);
                    set_visible_if_changed(&system_cluster_area, true);
                    let show_system = system_visible.get();
                    set_css_class_if(&clock_label, "pill-clock-hidden", show_system);
                    set_css_class_if(&system_cluster_area, "pill-system-hidden", !show_system);
                    if final_badge_op > 0.015 {
                        set_visible_if_changed(&pill_timer_badge, true);
                        pill_timer_badge.set_opacity(final_badge_op);
                    } else {
                        pill_timer_badge.set_opacity(0.0);
                        set_visible_if_changed(&pill_timer_badge, false);
                    }
                }

                let wi = final_w.round() as i32;
                let width_changed = last_pill_wi.replace(wi) != wi;
                if width_changed {
                    pill_bar.set_size_request(wi, COLLAPSED_HEIGHT);
                    if !is_expanded.get() && !spring_active.get() {
                        shell_widget.set_size_request(wi, COLLAPSED_HEIGHT);
                        if !fs_hidden.get() {
                            update_input_region(&window, false, wi);
                        }
                    }
                }

                if !w_anim && !op_anim && !bar_anim && !col_anim && !badge_anim {
                    pill_anim_active.set(false);
                    glib::ControlFlow::Break
                } else {
                    glib::ControlFlow::Continue
                }
            });
        })
    };

    let ensure_eq_phase_running = {
        let window = window.clone();
        let pill_bar = pill_bar.clone();
        let eq_phase = eq_phase.clone();
        let eq_playing = eq_playing.clone();
        let eq_phase_timer_active = eq_phase_timer_active.clone();
        let pill_status_morph = pill_status_morph.clone();
        let media_status_morph = media_status_morph.clone();
        let is_expanded = is_expanded.clone();
        let spring_active = spring_active.clone();
        let hud_active = hud_active.clone();
        let hud_opacity = hud_opacity.clone();
        Rc::new(move || {
            if eq_phase_timer_active.get() || !eq_playing.get() || !window.is_visible() {
                return;
            }
            eq_phase_timer_active.set(true);

            let window = window.clone();
            let pill_bar = pill_bar.clone();
            let eq_phase = eq_phase.clone();
            let eq_playing = eq_playing.clone();
            let eq_phase_timer_active = eq_phase_timer_active.clone();
            let pill_status_morph = pill_status_morph.clone();
            let media_status_morph = media_status_morph.clone();
            let is_expanded = is_expanded.clone();
            let spring_active = spring_active.clone();
            let hud_active = hud_active.clone();
            let hud_opacity = hud_opacity.clone();

            glib::timeout_add_local(Duration::from_millis(85), move || {
                if !eq_playing.get() || !window.is_visible() {
                    eq_phase_timer_active.set(false);
                    return glib::ControlFlow::Break;
                }
                eq_phase.set(eq_phase.get() + 0.45);
                let hud_visible =
                    (hud_active.get() && !is_expanded.get()) || hud_opacity.get() > 0.02;
                if !hud_visible && pill_bar.opacity() > 0.01 {
                    pill_status_morph.queue_draw();
                }
                if is_expanded.get() || spring_active.get() {
                    media_status_morph.queue_draw();
                }
                glib::ControlFlow::Continue
            });
        })
    };

    let ensure_status_morph_anim = {
        let shell = shell.clone();
        let pill_bar = pill_bar.clone();
        let pill_status_morph = pill_status_morph.clone();
        let pill_status_morph = pill_status_morph.clone();
        let media_status_morph = media_status_morph.clone();
        let eq_phase = eq_phase.clone();
        let eq_playing = eq_playing.clone();
        let status_morph_t = status_morph_t.clone();
        let pill_status_color = pill_status_color.clone();
        let pill_status_display_color = pill_status_display_color.clone();
        let media_status_color = media_status_color.clone();
        let media_status_display_color = media_status_display_color.clone();
        let status_anim_active = status_anim_active.clone();
        let status_last_frame_us = status_last_frame_us.clone();
        let is_expanded = is_expanded.clone();
        let spring_active = spring_active.clone();
        let hud_active = hud_active.clone();
        let hud_opacity = hud_opacity.clone();
        Rc::new(move || {
            let target_t = if eq_playing.get() { 1.0 } else { 0.0 };
            let expanded_or_morphing = is_expanded.get() || spring_active.get();
            let pill_visible = pill_bar.opacity() > 0.01;
            let needs_anim = (status_morph_t.get() - target_t).abs() > f64::EPSILON
                || (pill_visible && pill_status_display_color.get() != pill_status_color.get())
                || (expanded_or_morphing
                    && media_status_display_color.get() != media_status_color.get());
            if status_anim_active.get() || !needs_anim {
                return;
            }
            status_anim_active.set(true);
            status_last_frame_us.set(0);

            let pill_bar = pill_bar.clone();
            let pill_status_morph = pill_status_morph.clone();
            let media_status_morph = media_status_morph.clone();
            let eq_phase = eq_phase.clone();
            let eq_playing = eq_playing.clone();
            let status_morph_t = status_morph_t.clone();
            let pill_status_color = pill_status_color.clone();
            let pill_status_display_color = pill_status_display_color.clone();
            let media_status_color = media_status_color.clone();
            let media_status_display_color = media_status_display_color.clone();
            let status_anim_active = status_anim_active.clone();
            let status_last_frame_us = status_last_frame_us.clone();
            let is_expanded = is_expanded.clone();
            let spring_active = spring_active.clone();
            let hud_active = hud_active.clone();
            let hud_opacity = hud_opacity.clone();

            shell.add_tick_callback(move |_, clock| {
                let dt = frame_dt_perf("status_morph", &status_last_frame_us, clock.frame_time());
                let playing_now = eq_playing.get();
                let target_t = if playing_now { 1.0 } else { 0.0 };
                let (next_t, morph_anim) =
                    damp_toward(status_morph_t.get(), target_t, 16.0, dt, 0.005);
                status_morph_t.set(next_t);

                if !playing_now && next_t > 0.005 {
                    let dt_clamped = dt.clamp(0.001, 0.033);
                    eq_phase.set(eq_phase.get() + 5.3 * dt_clamped * (0.25 + 0.75 * next_t));
                }

                let pill_visible = pill_bar.opacity() > 0.01;
                let pill_rgb_anim = if pill_visible {
                    let (next_pill_rgb, anim) = damp_rgb(
                        pill_status_display_color.get(),
                        pill_status_color.get(),
                        12.0,
                        dt,
                        0.003,
                    );
                    pill_status_display_color.set(next_pill_rgb);
                    anim
                } else {
                    pill_status_display_color.set(pill_status_color.get());
                    false
                };

                let expanded_or_morphing = is_expanded.get() || spring_active.get();
                let media_rgb_anim = if expanded_or_morphing {
                    let (next_media_rgb, anim) = damp_rgb(
                        media_status_display_color.get(),
                        media_status_color.get(),
                        12.0,
                        dt,
                        0.003,
                    );
                    media_status_display_color.set(next_media_rgb);
                    anim
                } else {
                    media_status_display_color.set(media_status_color.get());
                    false
                };

                let hud_visible =
                    (hud_active.get() && !is_expanded.get()) || hud_opacity.get() > 0.02;
                if !hud_visible && pill_visible {
                    pill_status_morph.queue_draw();
                }
                if expanded_or_morphing {
                    media_status_morph.queue_draw();
                }

                if morph_anim || pill_rgb_anim || media_rgb_anim {
                    glib::ControlFlow::Continue
                } else {
                    status_anim_active.set(false);
                    glib::ControlFlow::Break
                }
            });
        })
    };

    let snap_media_display: Rc<dyn Fn()> = {
        let media_has_media_target = media_has_media_target.clone();
        let media_has_art_target = media_has_art_target.clone();
        let media_ui_opacity = media_ui_opacity.clone();
        let media_art_opacity = media_art_opacity.clone();
        let scrubber_hovered = scrubber_hovered.clone();
        let scrubber_hover_t = scrubber_hover_t.clone();
        let media_progress = media_progress.clone();
        let media_display_progress = media_display_progress.clone();
        let media_art = media_art.clone();
        let media_scrim = media_scrim.clone();
        let media_empty_overlay = media_empty_overlay.clone();
        let media_info_box = media_info_box.clone();
        let media_player_btn = media_player_btn.clone();
        let media_scrubber_box = media_scrubber_box.clone();
        let media_scrubber_area = media_scrubber_area.clone();
        let media_pos_label = media_pos_label.clone();
        let media_len_label = media_len_label.clone();
        let media_controls = media_controls.clone();
        Rc::new(move || {
            let has_media = media_has_media_target.get();
            let has_art = media_has_art_target.get();
            let ui_op = if has_media { 1.0 } else { 0.0 };
            let art_op = if has_art { 1.0 } else { 0.0 };
            let hover_t = if scrubber_hovered.get() { 1.0 } else { 0.0 };
            media_ui_opacity.set(ui_op);
            media_scrim.set_opacity(ui_op);
            media_empty_overlay.set_opacity(media_empty_overlay_opacity(ui_op));
            media_player_btn.set_opacity(ui_op);
            media_info_box.set_opacity(ui_op);
            media_scrubber_box.set_opacity(ui_op);
            media_controls.set_opacity(ui_op);
            media_art_opacity.set(art_op);
            media_art.set_opacity(art_op);
            if !has_art {
                media_art.set_paintable(gdk::Paintable::NONE);
            }
            scrubber_hover_t.set(hover_t);
            media_display_progress.set(if has_media { media_progress.get() } else { 0.0 });
            if !has_media {
                media_pos_label.set_text("00:00");
                media_len_label.set_text("00:00");
            }
            media_scrubber_area.queue_draw();
        })
    };

    let ensure_media_anim = {
        let shell = shell.clone();
        let is_expanded = is_expanded.clone();
        let spring_active = spring_active.clone();
        let media_anim_active = media_anim_active.clone();
        let media_last_frame_us = media_last_frame_us.clone();
        let media_has_media_target = media_has_media_target.clone();
        let media_has_art_target = media_has_art_target.clone();
        let media_ui_opacity = media_ui_opacity.clone();
        let media_art_opacity = media_art_opacity.clone();
        let scrubber_hovered = scrubber_hovered.clone();
        let scrubber_hover_t = scrubber_hover_t.clone();
        let media_progress = media_progress.clone();
        let media_display_progress = media_display_progress.clone();
        let media_art = media_art.clone();
        let media_scrim = media_scrim.clone();
        let media_empty_overlay = media_empty_overlay.clone();
        let media_info_box = media_info_box.clone();
        let media_player_btn = media_player_btn.clone();
        let media_scrubber_box = media_scrubber_box.clone();
        let media_scrubber_area = media_scrubber_area.clone();
        let media_pos_label = media_pos_label.clone();
        let media_len_label = media_len_label.clone();
        let media_controls = media_controls.clone();
        let snap_media_display = snap_media_display.clone();
        Rc::new(move || {
            let has_media = media_has_media_target.get();
            let target_ui = if has_media { 1.0 } else { 0.0 };
            let target_art = if media_has_art_target.get() { 1.0 } else { 0.0 };
            let target_hover = if scrubber_hovered.get() { 1.0 } else { 0.0 };
            let target_prog = if has_media {
                media_progress.get()
            } else {
                media_display_progress.get()
            };
            let needs_anim = (media_ui_opacity.get() - target_ui).abs() > f64::EPSILON
                || (media_art_opacity.get() - target_art).abs() > f64::EPSILON
                || (scrubber_hover_t.get() - target_hover).abs() > f64::EPSILON
                || (media_display_progress.get() - target_prog).abs() > f64::EPSILON;
            if media_anim_active.get() || !needs_anim {
                return;
            }
            media_anim_active.set(true);
            media_last_frame_us.set(0);

            let is_expanded = is_expanded.clone();
            let spring_active = spring_active.clone();
            let media_anim_active = media_anim_active.clone();
            let media_last_frame_us = media_last_frame_us.clone();
            let media_has_media_target = media_has_media_target.clone();
            let media_has_art_target = media_has_art_target.clone();
            let media_ui_opacity = media_ui_opacity.clone();
            let media_art_opacity = media_art_opacity.clone();
            let scrubber_hovered = scrubber_hovered.clone();
            let scrubber_hover_t = scrubber_hover_t.clone();
            let media_progress = media_progress.clone();
            let media_display_progress = media_display_progress.clone();
            let media_art = media_art.clone();
            let media_scrim = media_scrim.clone();
            let media_empty_overlay = media_empty_overlay.clone();
            let media_info_box = media_info_box.clone();
            let media_player_btn = media_player_btn.clone();
            let media_scrubber_box = media_scrubber_box.clone();
            let media_scrubber_area = media_scrubber_area.clone();
            let media_pos_label = media_pos_label.clone();
            let media_len_label = media_len_label.clone();
            let media_controls = media_controls.clone();
            let snap_media_display = snap_media_display.clone();

            shell.add_tick_callback(move |_, clock| {
                if !is_expanded.get() && !spring_active.get() {
                    snap_media_display();
                    media_anim_active.set(false);
                    return glib::ControlFlow::Break;
                }

                let dt = frame_dt_perf("media", &media_last_frame_us, clock.frame_time());
                let has_media = media_has_media_target.get();
                let has_art = media_has_art_target.get();

                let (next_ui_op, ui_anim) = damp_toward(
                    media_ui_opacity.get(),
                    if has_media { 1.0 } else { 0.0 },
                    14.0,
                    dt,
                    0.005,
                );
                media_ui_opacity.set(next_ui_op);
                media_scrim.set_opacity(next_ui_op);
                media_empty_overlay.set_opacity(media_empty_overlay_opacity(next_ui_op));
                media_player_btn.set_opacity(next_ui_op);
                media_info_box.set_opacity(next_ui_op);
                media_scrubber_box.set_opacity(next_ui_op);
                media_controls.set_opacity(next_ui_op);

                let (next_art_op, art_anim) = damp_toward(
                    media_art_opacity.get(),
                    if has_art { 1.0 } else { 0.0 },
                    14.0,
                    dt,
                    0.005,
                );
                media_art_opacity.set(next_art_op);
                media_art.set_opacity(next_art_op);
                if !has_art && next_art_op <= 0.005 {
                    media_art.set_paintable(gdk::Paintable::NONE);
                }

                let prev_hover = scrubber_hover_t.get();
                let (next_hover, hover_anim) = damp_toward(
                    prev_hover,
                    if scrubber_hovered.get() { 1.0 } else { 0.0 },
                    20.0,
                    dt,
                    0.005,
                );
                scrubber_hover_t.set(next_hover);

                let prev_prog = media_display_progress.get();
                let prog_anim = if has_media {
                    let (next_prog, anim) =
                        damp_toward(prev_prog, media_progress.get(), 16.0, dt, 0.001);
                    media_display_progress.set(next_prog);
                    anim
                } else {
                    if next_ui_op <= 0.005 {
                        media_pos_label.set_text("00:00");
                        media_len_label.set_text("00:00");
                        media_display_progress.set(0.0);
                    }
                    false
                };

                if (next_hover - prev_hover).abs() > f64::EPSILON
                    || (media_display_progress.get() - prev_prog).abs() > f64::EPSILON
                {
                    media_scrubber_area.queue_draw();
                }

                if ui_anim || art_anim || hover_anim || prog_anim {
                    glib::ControlFlow::Continue
                } else {
                    media_anim_active.set(false);
                    glib::ControlFlow::Break
                }
            });
        })
    };

    let ensure_timer_anim = {
        let shell = shell.clone();
        let is_expanded = is_expanded.clone();
        let spring_active = spring_active.clone();
        let timer_anim_active = timer_anim_active.clone();
        let timer_last_frame_us = timer_last_frame_us.clone();
        let timer_progress = timer_progress.clone();
        let timer_display_progress = timer_display_progress.clone();
        let timer_color = timer_color.clone();
        let timer_display_color = timer_display_color.clone();
        let timer_bar_area = timer_bar_area.clone();
        Rc::new(move || {
            let needs_anim = (timer_display_progress.get() - timer_progress.get()).abs()
                > f64::EPSILON
                || timer_display_color.get() != timer_color.get();
            if timer_anim_active.get() || !needs_anim {
                return;
            }
            timer_anim_active.set(true);
            timer_last_frame_us.set(0);

            let is_expanded = is_expanded.clone();
            let spring_active = spring_active.clone();
            let timer_anim_active = timer_anim_active.clone();
            let timer_last_frame_us = timer_last_frame_us.clone();
            let timer_progress = timer_progress.clone();
            let timer_display_progress = timer_display_progress.clone();
            let timer_color = timer_color.clone();
            let timer_display_color = timer_display_color.clone();
            let timer_bar_area = timer_bar_area.clone();

            shell.add_tick_callback(move |_, clock| {
                if !is_expanded.get() && !spring_active.get() {
                    timer_display_progress.set(timer_progress.get());
                    timer_display_color.set(timer_color.get());
                    timer_bar_area.queue_draw();
                    timer_anim_active.set(false);
                    return glib::ControlFlow::Break;
                }

                let dt = frame_dt_perf("timer", &timer_last_frame_us, clock.frame_time());
                let (next_p, p_anim) = damp_toward(
                    timer_display_progress.get(),
                    timer_progress.get(),
                    14.0,
                    dt,
                    0.0005,
                );
                timer_display_progress.set(next_p);

                let (next_c, c_anim) = damp_rgb(
                    timer_display_color.get(),
                    timer_color.get(),
                    12.0,
                    dt,
                    0.003,
                );
                timer_display_color.set(next_c);

                timer_bar_area.queue_draw();

                if p_anim || c_anim {
                    glib::ControlFlow::Continue
                } else {
                    timer_anim_active.set(false);
                    glib::ControlFlow::Break
                }
            });
        })
    };

    let calendar_events: Rc<RefCell<Vec<CalendarEvent>>> =
        Rc::new(RefCell::new(load_local_events()));
    {
        let soon = imminent_pill_label(&calendar_events.borrow(), Local::now()).is_some();
        calendar_icon_soon.set(soon);
        calendar_icon.queue_draw();
    }

    // Sync collapsed pill + Bento cards
    let sync_status_ui: Rc<dyn Fn()> = {
        let timer_state = timer_state.clone();
        let media_state = media_state.clone();
        let timer_card = timer_card.clone();
        let timer_readout = timer_readout.clone();
        let timer_sub = timer_sub.clone();
        let timer_preset_label = timer_preset_label.clone();
        let timer_progress = timer_progress.clone();
        let timer_display_progress = timer_display_progress.clone();
        let timer_color = timer_color.clone();
        let timer_display_color = timer_display_color.clone();
        let timer_bar_area = timer_bar_area.clone();
        let session_dots = session_dots.clone();
        let focus_btn = focus_btn.clone();
        let break_btn = break_btn.clone();
        let auto_btn = auto_btn.clone();
        let timer_toggle_btn = timer_toggle_btn.clone();
        let next_phase_btn = next_phase_btn.clone();
        let media_card = media_card.clone();
        let media_title = media_title.clone();
        let media_artist = media_artist.clone();
        let media_art = media_art.clone();
        let media_player_btn = media_player_btn.clone();
        let media_player_label = media_player_label.clone();
        let media_status_morph = media_status_morph.clone();
        let media_scrubber_box = media_scrubber_box.clone();
        let media_scrubber_area = media_scrubber_area.clone();
        let media_pos_label = media_pos_label.clone();
        let media_len_label = media_len_label.clone();
        let media_progress = media_progress.clone();
        let media_display_progress = media_display_progress.clone();
        let media_has_media_target = media_has_media_target.clone();
        let media_has_art_target = media_has_art_target.clone();
        let cached_art_source = cached_art_source.clone();
        let cached_art_texture = cached_art_texture.clone();
        let prev_has_media = prev_has_media.clone();
        let scrubber_hovered = scrubber_hovered.clone();
        let media_controls = media_controls.clone();
        let media_toggle = media_toggle.clone();
        let media_prev = media_prev.clone();
        let media_next = media_next.clone();
        let eq_playing = eq_playing.clone();
        let pill_status_color = pill_status_color.clone();
        let media_status_color = media_status_color.clone();
        let media_status_display_color = media_status_display_color.clone();
        let pill_status_morph = pill_status_morph.clone();
        let title = title.clone();
        let pill_timer_badge = pill_timer_badge.clone();
        let pill_timer_label = pill_timer_label.clone();
        let pill_timer_pause_icon = pill_timer_pause_icon.clone();
        let pill_badge_opacity = pill_badge_opacity.clone();
        let pill_badge_target = pill_badge_target.clone();
        let hud_active = hud_active.clone();
        let hud_opacity = hud_opacity.clone();
        let collapsed_width = collapsed_width.clone();
        let ensure_pill_anim = ensure_pill_anim.clone();
        let ensure_eq_phase_running = ensure_eq_phase_running.clone();
        let ensure_status_morph_anim = ensure_status_morph_anim.clone();
        let snap_media_display = snap_media_display.clone();
        let calendar_events_for_sync = calendar_events.clone();
        let calendar_icon_for_sync = calendar_icon.clone();
        let calendar_icon_soon_for_sync = calendar_icon_soon.clone();
        let ensure_media_anim = ensure_media_anim.clone();
        let ensure_timer_anim = ensure_timer_anim.clone();
        let is_expanded = is_expanded.clone();
        let spring_active = spring_active.clone();
        Rc::new(move || {
            let sync_t0 = perf::now();
            let mut art_decode_ms = 0.0_f64;
            let mut art_len = 0_usize;
            let st = timer_state.borrow();
            let media = media_state.borrow();

            set_text_if_changed(&timer_readout, &format_mm_ss(st.remaining_secs));
            let frac = if st.total_secs > 0 {
                (st.remaining_secs as f64) / (st.total_secs as f64)
            } else {
                0.0
            };
            timer_progress.set(frac.clamp(0.0, 1.0));

            for (idx, s_dot) in session_dots.iter().enumerate() {
                set_css_class_if(s_dot, "session-dot-filled", (idx as u8) < st.completed_sessions);
            }

            let has_media = media.is_some();
            let playing_now = media.as_ref().is_some_and(|m| m.is_playing);
            let timer_active = st.status != TimerStatus::Idle;
            let was_empty = !prev_has_media.get();
            prev_has_media.set(has_media);

            eq_playing.set(playing_now);
            media_has_media_target.set(has_media);
            if playing_now {
                ensure_eq_phase_running();
            }

            set_css_class_if(&media_card, "media-card-playing", playing_now);

            let can_prev = media.as_ref().is_some_and(|m| m.can_go_previous);
            let can_next = media.as_ref().is_some_and(|m| m.can_go_next);
            let can_seek = media
                .as_ref()
                .is_some_and(|m| m.length_us.is_some_and(|l| l > 0));
            media_scrubber_box.set_can_target(has_media && can_seek);
            set_css_class_if(
                &media_scrubber_area,
                "media-scrubber-disabled",
                has_media && !can_seek,
            );
            if !can_seek {
                scrubber_hovered.set(false);
            }
            set_tooltip_if_changed(
                &media_scrubber_area,
                Some(if !has_media || can_seek {
                    "Click to seek"
                } else {
                    "Seek unavailable (livestream / unknown duration)"
                }),
            );
            media_controls.set_can_target(has_media);
            media_prev.set_can_target(has_media && can_prev);
            media_toggle.set_can_target(has_media);
            media_next.set_can_target(has_media && can_next);
            media_prev.set_sensitive(has_media && can_prev);
            media_toggle.set_sensitive(has_media);
            media_next.set_sensitive(has_media && can_next);
            set_tooltip_if_changed(
                &media_prev,
                Some(if !has_media || can_prev {
                    "Previous track"
                } else {
                    "Previous unavailable (open a playlist/queue in player)"
                }),
            );
            set_tooltip_if_changed(
                &media_next,
                Some(if !has_media || can_next {
                    "Next track"
                } else {
                    "Next unavailable (open a playlist/queue in player)"
                }),
            );

            if let Some(info) = media.as_ref() {
                set_text_if_changed(&media_title, &info.title);
                set_text_if_changed(
                    &media_artist,
                    if info.artist.is_empty() {
                        "Unknown artist"
                    } else {
                        &info.artist
                    },
                );
                let multi_player = info.player_count > 1;
                let badge_label = format_player_badge(&info.player_name, multi_player);
                set_text_if_changed(&media_player_label, &badge_label);
                set_css_class_if(&media_player_btn, "media-player-pill-multi", multi_player);
                media_player_btn.set_can_target(multi_player);
                media_player_btn.set_sensitive(multi_player);
                set_tooltip_if_changed(
                    &media_player_btn,
                    Some(&if multi_player {
                        format!(
                            "Switch active media player ({} active)",
                            info.player_count
                        )
                    } else {
                        format!("Playing from {}", info.player_name)
                    }),
                );
                let mut art_decoded = false;
                if let Some(bytes) = info.art_bytes.as_ref() {
                    art_len = bytes.len();
                    let same_art = cached_art_source
                        .borrow()
                        .as_ref()
                        .is_some_and(|prev| Arc::ptr_eq(prev, bytes));
                    if same_art {
                        if cached_art_texture.borrow().is_some() {
                            art_decoded = true;
                        }
                    } else {
                        let art_t0 = perf::now();
                        match gdk::Texture::from_bytes(&glib::Bytes::from(bytes.as_slice())) {
                            Ok(tex) => {
                                media_art.set_paintable(Some(&tex));
                                *cached_art_source.borrow_mut() = Some(Arc::clone(bytes));
                                *cached_art_texture.borrow_mut() = Some(tex);
                                art_decoded = true;
                            }
                            Err(_) => {
                                *cached_art_source.borrow_mut() = Some(Arc::clone(bytes));
                                *cached_art_texture.borrow_mut() = None;
                            }
                        }
                        if let Some(t0) = art_t0 {
                            art_decode_ms = perf::ms(t0.elapsed());
                        }
                    }
                } else {
                    *cached_art_source.borrow_mut() = None;
                    *cached_art_texture.borrow_mut() = None;
                }
                media_has_art_target.set(art_decoded);
                set_label_if_changed(&media_toggle, if info.is_playing { "⏸" } else { "▶" });

                match (info.position_us, info.length_us) {
                    (Some(pos), Some(len)) if len > 0 => {
                        media_progress.set((pos as f64 / len as f64).clamp(0.0, 1.0));
                        set_text_if_changed(&media_pos_label, &format_duration_us(pos));
                        set_text_if_changed(&media_len_label, &format_duration_us(len));
                    }
                    _ => {
                        media_progress.set(0.0);
                        set_text_if_changed(&media_pos_label, "00:00");
                        set_text_if_changed(&media_len_label, "00:00");
                    }
                }
                if was_empty {
                    media_display_progress.set(media_progress.get());
                    media_scrubber_area.queue_draw();
                }
            } else {
                media_player_btn.set_can_target(false);
                media_player_btn.set_sensitive(false);
                set_css_class_if(&media_player_btn, "media-player-pill-multi", false);
                media_has_art_target.set(false);
                *cached_art_source.borrow_mut() = None;
                *cached_art_texture.borrow_mut() = None;
                set_label_if_changed(&media_toggle, "▶");
                media_progress.set(0.0);
                scrubber_hovered.set(false);
            }

            set_css_class_if(&auto_btn, "notch-btn-auto-active", st.auto_transition);
            set_css_class_if(&auto_btn, "notch-btn-auto", !st.auto_transition);
            set_tooltip_if_changed(
                &auto_btn,
                Some(if st.auto_transition {
                    "Auto-transition Focus → Break (on)"
                } else {
                    "Auto-transition Focus → Break (off)"
                }),
            );

            let is_break = st.mode == TimerMode::Break;
            set_css_class_if(&break_btn, "notch-btn-break", is_break);
            set_css_class_if(&focus_btn, "notch-btn-primary", !is_break);
            set_css_class_if(&timer_toggle_btn, "notch-btn-break", is_break);
            set_css_class_if(&timer_toggle_btn, "notch-btn-primary", !is_break);
            set_css_class_if(&timer_sub, "pomodoro-sub-break", is_break);
            timer_color.set(if is_break {
                COLOR_STATUS_BREAK
            } else {
                COLOR_STATUS_FOCUS
            });

            let is_running = st.status == TimerStatus::Running;
            let is_paused = st.status == TimerStatus::Paused;
            let is_finished = st.status == TimerStatus::Finished;

            set_text_if_changed(
                &timer_preset_label,
                &format!(
                    "{}m {}",
                    (st.total_secs / 60).max(1),
                    if is_break { "Break" } else { "Focus" }
                ),
            );

            // Preserve active/paused/finished styling while the badge fades out on Reset -> Idle
            if timer_active {
                set_css_class_if(&pill_timer_badge, "pill-timer-badge-paused", is_paused);
                set_css_class_if(&pill_timer_badge, "pill-timer-badge-break", is_running && is_break);
                set_css_class_if(&pill_timer_badge, "pill-timer-badge-finished", is_finished);
                set_css_class_if(&pill_timer_label, "pill-timer-text-paused", is_paused);
                set_css_class_if(&pill_timer_label, "pill-timer-text-break", is_running && is_break);
                set_css_class_if(&pill_timer_label, "pill-timer-text-finished", is_finished);
                set_visible_if_changed(&pill_timer_pause_icon, is_paused);
            }
            set_css_class_if(&timer_card, "pomodoro-card-break", is_break && !is_finished);
            set_css_class_if(&timer_card, "pomodoro-finished", is_finished);
            set_css_class_if(&timer_sub, "pomodoro-sub-finished", is_finished);

            match st.status {
                TimerStatus::Running => {
                    set_visible_if_changed(&timer_toggle_btn, true);
                    set_label_if_changed(&timer_toggle_btn, "Pause");
                    set_visible_if_changed(&next_phase_btn, false);
                    set_text_if_changed(&timer_sub, st.mode.label());
                    set_text_if_changed(&pill_timer_label, &format_mm_ss(st.remaining_secs));
                }
                TimerStatus::Paused => {
                    set_visible_if_changed(&timer_toggle_btn, true);
                    set_label_if_changed(&timer_toggle_btn, "Resume");
                    set_visible_if_changed(&next_phase_btn, false);
                    set_text_if_changed(&timer_sub, "PAUSED");
                    set_text_if_changed(&pill_timer_label, &format_mm_ss(st.remaining_secs));
                }
                TimerStatus::Finished => {
                    set_visible_if_changed(&timer_toggle_btn, false);
                    set_visible_if_changed(&next_phase_btn, true);
                    let next_label =
                        format_next_phase_cta(st.next_mode(), st.next_phase_minutes());
                    set_label_if_changed(&next_phase_btn, &next_label);
                    set_text_if_changed(&timer_sub, "DONE!");
                    timer_color.set(COLOR_STATUS_FINISHED);
                    set_text_if_changed(&pill_timer_label, "Done!");
                }
                TimerStatus::Idle => {
                    set_visible_if_changed(&timer_toggle_btn, true);
                    set_label_if_changed(&timer_toggle_btn, "Start");
                    set_visible_if_changed(&next_phase_btn, false);
                    set_text_if_changed(&timer_sub, st.mode.label());
                }
            }

            let imminent_label = if !has_media && !timer_active {
                imminent_pill_label(&calendar_events_for_sync.borrow(), Local::now())
            } else {
                None
            };
            let soon_now =
                imminent_pill_label(&calendar_events_for_sync.borrow(), Local::now()).is_some();
            if calendar_icon_soon_for_sync.get() != soon_now {
                calendar_icon_soon_for_sync.set(soon_now);
                calendar_icon_for_sync.queue_draw();
            }

            if let Some(info) = media.as_ref() {
                set_text_if_changed(&title, &format_pill_track(info));
            } else if timer_active {
                set_text_if_changed(&title, if is_break { "Break" } else { "Pomodoro" });
            } else if let Some(ev_label) = &imminent_label {
                set_text_if_changed(&title, ev_label);
            } else {
                set_text_if_changed(&title, "Notch");
            }

            // Independent RGB targets for unified Pill Status Morph vs Media Status Morph
            let next_pill_rgb = if playing_now {
                COLOR_STATUS_PLAYING
            } else {
                match st.status {
                    TimerStatus::Running => {
                        if is_break {
                            COLOR_STATUS_BREAK
                        } else {
                            COLOR_STATUS_FOCUS
                        }
                    }
                    TimerStatus::Paused => COLOR_STATUS_PAUSED,
                    TimerStatus::Finished => COLOR_STATUS_FINISHED,
                    TimerStatus::Idle => {
                        if has_media || imminent_label.is_some() {
                            COLOR_STATUS_PAUSED
                        } else {
                            COLOR_STATUS_IDLE
                        }
                    }
                }
            };
            let next_media_rgb = if playing_now {
                COLOR_STATUS_PLAYING
            } else if has_media {
                COLOR_STATUS_PAUSED
            } else {
                COLOR_STATUS_IDLE
            };
            pill_status_color.set(next_pill_rgb);
            media_status_color.set(next_media_rgb);

            let target_collapsed_w =
                collapsed_pill_target_width(has_media, timer_active, hud_active.get());

            let showing_hud = hud_active.get() && !is_expanded.get();
            let hud_visible = showing_hud || hud_opacity.get() > 0.02;
            set_visible_if_changed(&pill_status_morph, !hud_visible);
            if hud_visible {
                set_visible_if_changed(&pill_timer_badge, false);
            }

            let badge_target = if timer_active && !showing_hud {
                1.0
            } else {
                0.0
            };
            let badge_needs_anim = (pill_badge_opacity.get() - badge_target).abs() > 0.015;
            pill_badge_target.set(badge_target);

            if collapsed_width.get() != target_collapsed_w || hud_visible || badge_needs_anim {
                collapsed_width.set(target_collapsed_w);
                ensure_pill_anim();
            }

            let expanded_or_morphing = is_expanded.get() || spring_active.get();
            if expanded_or_morphing {
                ensure_media_anim();
                ensure_timer_anim();
            } else {
                // Off-screen snap rule: settle expanded display states without spawning tick callbacks
                snap_media_display();
                media_status_display_color.set(media_status_color.get());
                media_status_morph.queue_draw();

                timer_display_progress.set(timer_progress.get());
                timer_display_color.set(timer_color.get());
                timer_bar_area.queue_draw();
            }

            ensure_status_morph_anim();
            if !hud_visible {
                pill_status_morph.queue_draw();
            }
            if expanded_or_morphing {
                media_status_morph.queue_draw();
            }
            if let Some(t0) = sync_t0 {
                let total_ms = perf::ms(t0.elapsed());
                if total_ms >= 2.0 || art_decode_ms >= 0.5 {
                    perf::log(&format!(
                        "sync_status_ui: total={total_ms:.2}ms (art_decode={art_decode_ms:.2}ms, art_bytes={art_len}, expanded={expanded_or_morphing})"
                    ));
                }
            }
        })
    };
    sync_status_ui();

    #[allow(clippy::type_complexity)]
    let show_system_hud: Rc<dyn Fn(HudBarIcon, String, f64, (f64, f64, f64))> = {
        let hud_active = hud_active.clone();
        let hud_mode = hud_mode.clone();
        let hud_bar_icon = hud_bar_icon.clone();
        let hud_progress = hud_progress.clone();
        let hud_display_progress = hud_display_progress.clone();
        let hud_color = hud_color.clone();
        let hud_display_color = hud_display_color.clone();
        let hud_icon = hud_icon.clone();
        let hud_caps_area = hud_caps_area.clone();
        let hud_caps_title = hud_caps_title.clone();
        let hud_bar_area = hud_bar_area.clone();
        let hud_switch_area = hud_switch_area.clone();
        let hud_pct_label = hud_pct_label.clone();
        let hud_timer = hud_timer.clone();
        let is_expanded = is_expanded.clone();
        let fs_hidden = fs_hidden.clone();
        let sync_status_ui = sync_status_ui.clone();
        let ensure_pill_anim = ensure_pill_anim.clone();
        Rc::new(move |icon, label, progress, color| {
            if is_expanded.get() || fs_hidden.get() {
                return;
            }
            hud_mode.set(HudMode::Bar);
            hud_bar_icon.set(icon);
            hud_progress.set(progress);
            hud_color.set(color);
            hud_display_progress.set(progress);
            hud_display_color.set(color);
            set_visible_if_changed(&hud_icon, true);
            set_visible_if_changed(&hud_bar_area, true);
            set_visible_if_changed(&hud_caps_area, false);
            set_visible_if_changed(&hud_caps_title, false);
            set_visible_if_changed(&hud_switch_area, false);
            clear_hud_badge_classes(&hud_pct_label);
            set_text_if_changed(&hud_pct_label, &label);
            hud_icon.queue_draw();
            hud_bar_area.queue_draw();

            hud_active.set(true);
            sync_status_ui();
            ensure_pill_anim();

            cancel_timer(&hud_timer);
            let hud_active_ref = hud_active.clone();
            let hud_timer_ref = hud_timer.clone();
            let sync_ref = sync_status_ui.clone();
            let anim_ref = ensure_pill_anim.clone();
            let id = glib::timeout_add_local_once(Duration::from_millis(1500), move || {
                hud_timer_ref.borrow_mut().take();
                hud_active_ref.set(false);
                sync_ref();
                anim_ref();
            });
            *hud_timer.borrow_mut() = Some(id);
        })
    };

    let latest_battery: Rc<RefCell<Option<BatteryInfo>>> = Rc::new(RefCell::new(None));
    let latest_wifi: Rc<RefCell<Option<WifiInfo>>> = Rc::new(RefCell::new(None));
    let latest_bluetooth: Rc<RefCell<Option<BluetoothInfo>>> = Rc::new(RefCell::new(None));
    let latest_tray_items: Rc<RefCell<Vec<TrayItem>>> = Rc::new(RefCell::new(Vec::new()));
    let last_wifi_hud: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
    let pill_low_hysteresis: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let apply_system_ui: Rc<dyn Fn()> = {
        let latest_battery = latest_battery.clone();
        let latest_wifi = latest_wifi.clone();
        let latest_bluetooth = latest_bluetooth.clone();
        let latest_tray_items = latest_tray_items.clone();
        let tray_strip = tray_strip.clone();
        let system_state = system_state.clone();
        let system_cluster_area = system_cluster_area.clone();
        let clock_label = clock_label.clone();
        let system_visible = system_visible.clone();
        let pill_low_hysteresis = pill_low_hysteresis.clone();
        let battery_btn = battery_btn.clone();
        let wifi_btn = wifi_btn.clone();
        let bt_btn = bt_btn.clone();
        let battery_icon = battery_icon.clone();
        let wifi_icon = wifi_icon.clone();
        let bt_icon = bt_icon.clone();
        let battery_icon_state = battery_icon_state.clone();
        let wifi_icon_state = wifi_icon_state.clone();
        let bt_icon_state = bt_icon_state.clone();
        Rc::new(move || {
            let battery = latest_battery.borrow().clone();
            let wifi = latest_wifi.borrow().clone();
            let bluetooth = latest_bluetooth.borrow().clone();
            let quiet = evaluate_quiet_cluster(
                battery.clone(),
                wifi.clone(),
                pill_low_hysteresis.get(),
            );
            pill_low_hysteresis.set(quiet.next_low_hysteresis);
            let visible = !quiet.show_clock;
            system_visible.set(visible);
            set_css_class_if(&clock_label, "pill-clock-hidden", !quiet.show_clock);
            set_css_class_if(&system_cluster_area, "pill-system-hidden", !visible);

            set_visible_if_changed(&battery_btn, battery.is_some());
            if let Some(info) = &battery {
                battery_icon_state.set((info.percent, info.state));
                battery_icon.queue_draw();
                let state = match info.state {
                    BatteryState::Charging => "charging",
                    BatteryState::Discharging => "on battery",
                    BatteryState::Full => "full",
                    BatteryState::Unknown => "unknown",
                };
                let time = if info.state == BatteryState::Charging {
                    format_battery_time(info.time_to_full_secs)
                } else {
                    format_battery_time(info.time_to_empty_secs)
                };
                let tip = match time {
                    Some(time) => format!("Battery {}% · {} · {}", info.percent, state, time),
                    None => format!("Battery {}% · {}", info.percent, state),
                };
                set_tooltip_if_changed(&battery_btn, Some(&tip));
            } else {
                set_tooltip_if_changed(&battery_btn, Some("Battery unavailable"));
            }

            set_visible_if_changed(&wifi_btn, wifi.is_some());
            if let Some(info) = &wifi {
                wifi_icon_state.set(info.state);
                wifi_icon.queue_draw();
                let state = match info.state {
                    WifiState::Connected => "connected",
                    WifiState::Connecting => "connecting",
                    WifiState::Disconnected => "not connected",
                    WifiState::Limited => "sign-in required",
                    WifiState::NoInternet => "no internet",
                    WifiState::Off => "off",
                };
                let tip = match (&info.ssid, info.strength) {
                    (Some(ssid), Some(strength)) => {
                        format!("Wi-Fi · {ssid} · {strength}% · {state}")
                    }
                    (Some(ssid), None) => format!("Wi-Fi · {ssid} · {state}"),
                    _ => format!("Wi-Fi · {state}"),
                };
                set_tooltip_if_changed(&wifi_btn, Some(&tip));
            } else {
                set_tooltip_if_changed(&wifi_btn, Some("Wi-Fi unavailable"));
            }

            let bt_visible = bluetooth.is_some();
            set_visible_if_changed(&bt_btn, bt_visible);
            if tray_strip.hide_bluetooth.replace(bt_visible) != bt_visible {
                let snapshot = latest_tray_items.borrow().clone();
                sync_tray_strip(&tray_strip, &snapshot);
            }
            if let Some(info) = &bluetooth {
                let next_state = (info.powered, !info.connected_devices.is_empty());
                if bt_icon_state.get() != next_state {
                    bt_icon_state.set(next_state);
                    bt_icon.queue_draw();
                }
                let tip = if !info.powered {
                    "Bluetooth · Off".to_string()
                } else if info.connected_devices.is_empty() {
                    if info.discovering {
                        "Bluetooth · Discovering".to_string()
                    } else {
                        "Bluetooth · On (no devices)".to_string()
                    }
                } else if info.connected_devices.len() == 1 {
                    format!("Bluetooth · {}", info.connected_devices[0])
                } else {
                    format!(
                        "Bluetooth · {} connected: {}",
                        info.connected_devices.len(),
                        info.connected_devices.join(", ")
                    )
                };
                set_tooltip_if_changed(&bt_btn, Some(&tip));
            } else {
                set_tooltip_if_changed(&bt_btn, Some("Bluetooth unavailable"));
            }

            system_state.apply(
                &system_cluster_area,
                if quiet.show_battery { battery } else { None },
                if quiet.show_wifi { wifi } else { None },
            );
        })
    };
    apply_system_ui();
    {
        let latest_battery = latest_battery.clone();
        let latest_wifi = latest_wifi.clone();
        let latest_bluetooth = latest_bluetooth.clone();
        let apply_system_ui = apply_system_ui.clone();
        let show_system_hud = show_system_hud.clone();
        let last_wifi_hud = last_wifi_hud.clone();
        glib::spawn_future_local(async move {
            while let Ok(event) = system_rx.recv().await {
                match event {
                    SystemEvent::Battery(info) => {
                        let previous = latest_battery.borrow().clone();
                        if let Some(next) = info.as_ref() {
                            if let Some(hud) = battery_hud_event(previous.as_ref(), next) {
                                let icon = HudBarIcon::Battery {
                                    percent: next.percent,
                                };
                                let progress = next.percent as f64 / 100.0;
                                let (label, color) = match hud {
                                    BatteryHud::Plugged => ("CHARGING".to_string(), COLOR_STATUS_PAUSED),
                                    BatteryHud::Unplugged => {
                                        ("ON BATTERY".to_string(), COLOR_SYSTEM_NEUTRAL)
                                    }
                                    BatteryHud::Low(percent) => {
                                        (format!("{percent}%"), COLOR_STATUS_FOCUS)
                                    }
                                    BatteryHud::Critical(percent) => {
                                        (format!("{percent}%"), COLOR_STATUS_FINISHED)
                                    }
                                };
                                show_system_hud(icon, label, progress, color);
                            }
                        }
                        *latest_battery.borrow_mut() = info;
                    }
                    SystemEvent::Wifi(info) => {
                        let previous = latest_wifi.borrow().clone();
                        if let Some(next) = info.as_ref() {
                            if let Some(hud) = wifi_hud_event(previous.as_ref(), next) {
                                let should_show = last_wifi_hud
                                    .get()
                                    .map(|last| last.elapsed() >= Duration::from_secs(60))
                                    .unwrap_or(true);
                                if should_show {
                                    let (icon, label, progress, color) = match hud {
                                        WifiHud::Off => (
                                            HudBarIcon::Wifi { state: WifiState::Off },
                                            "OFF",
                                            0.0,
                                            COLOR_HUD_MUTED,
                                        ),
                                        WifiHud::Connecting => (
                                            HudBarIcon::Wifi {
                                                state: WifiState::Connecting,
                                            },
                                            "CONNECTING",
                                            0.0,
                                            COLOR_STATUS_PAUSED,
                                        ),
                                        WifiHud::Limited => (
                                            HudBarIcon::Wifi {
                                                state: WifiState::NoInternet,
                                            },
                                            "NO INTERNET",
                                            0.0,
                                            COLOR_STATUS_FOCUS,
                                        ),
                                        WifiHud::Connected => (
                                            HudBarIcon::Wifi {
                                                state: WifiState::Connected,
                                            },
                                            "CONNECTED",
                                            next.strength.unwrap_or(100) as f64 / 100.0,
                                            COLOR_SYSTEM_NEUTRAL,
                                        ),
                                    };
                                    show_system_hud(icon, label.to_string(), progress, color);
                                    last_wifi_hud.set(Some(Instant::now()));
                                }
                            }
                        }
                        *latest_wifi.borrow_mut() = info;
                    }
                    SystemEvent::Bluetooth(info) => {
                        *latest_bluetooth.borrow_mut() = info;
                    }
                }
                apply_system_ui();
            }
        });
    }

    {
        let tray_strip = tray_strip.clone();
        let latest_tray_items = latest_tray_items.clone();
        glib::spawn_future_local(async move {
            while let Ok(event) = tray_events_rx.recv().await {
                match event {
                    TrayEvent::Snapshot(items) => {
                        *latest_tray_items.borrow_mut() = items.clone();
                        sync_tray_strip(&tray_strip, &items);
                    }
                    TrayEvent::ContextMenuUnsupported { key } => {
                        tray_strip
                            .unsupported_context_menu
                            .borrow_mut()
                            .insert(key);
                        let items = latest_tray_items.borrow().clone();
                        sync_tray_strip(&tray_strip, &items);
                    }
                }
            }
        });
    }

    // Wire Pomodoro hero/bar click + buttons
    {
        let timer_state = timer_state.clone();
        let sync_status_ui = sync_status_ui.clone();
        let hero_click = GestureClick::new();
        hero_click.connect_released(move |gesture, _, _, _| {
            gesture.set_state(gtk4::EventSequenceState::Claimed);
            timer_state.borrow_mut().toggle_start_pause();
            sync_status_ui();
        });
        timer_hit_box.add_controller(hero_click);
    }
    wire_pomodoro_buttons(
        &minus_btn,
        &plus_btn,
        &focus_btn,
        &break_btn,
        &auto_btn,
        &timer_toggle_btn,
        &next_phase_btn,
        &reset_btn,
        &timer_state,
        &sync_status_ui,
        &save_app_state,
    );
    let (media_cmd_tx, media_state_rx) = spawn_media_worker();
    {
        let media_state = media_state.clone();
        let sync_status_ui = sync_status_ui.clone();
        glib::spawn_future_local(async move {
            while let Ok(next_info) = media_state_rx.recv().await {
                *media_state.borrow_mut() = next_info;
                sync_status_ui();
            }
        });
    }
    wire_media_button(&media_prev, &media_state, &media_cmd_tx, MediaCommand::Previous);
    wire_media_button(&media_toggle, &media_state, &media_cmd_tx, MediaCommand::PlayPause);
    wire_media_button(&media_next, &media_state, &media_cmd_tx, MediaCommand::Next);
    {
        let media_cmd_tx = media_cmd_tx.clone();
        media_player_btn.connect_clicked(move |_| {
            let _ = media_cmd_tx.send(MediaRequest::new(MediaCommand::CyclePlayer));
        });
    }

    // Hover & click scrubber to seek
    {
        let scrubber_hovered_enter = scrubber_hovered.clone();
        let ensure_enter = ensure_media_anim.clone();
        let scrubber_hovered_leave = scrubber_hovered.clone();
        let ensure_leave = ensure_media_anim.clone();
        let motion = EventControllerMotion::new();
        motion.connect_enter(move |_, _, _| {
            scrubber_hovered_enter.set(true);
            ensure_enter();
        });
        motion.connect_leave(move |_| {
            scrubber_hovered_leave.set(false);
            ensure_leave();
        });
        media_scrubber_area.add_controller(motion);
    }
    {
        let media_state = media_state.clone();
        let media_cmd_tx = media_cmd_tx.clone();
        let media_scrubber_area_ref = media_scrubber_area.clone();
        let media_progress = media_progress.clone();
        let ensure_media_anim = ensure_media_anim.clone();
        let seek_click = GestureClick::new();
        seek_click.connect_released(move |gesture, _, x, _| {
            gesture.set_state(gtk4::EventSequenceState::Claimed);
            let width = media_scrubber_area_ref.width() as f64;
            if width <= 0.0 {
                return;
            }
            let frac = (x / width).clamp(0.0, 1.0);
            if let Some(info) = media_state.borrow().as_ref() {
                if let Some(len) = info.length_us.filter(|&l| l > 0) {
                    let target_us = (len as f64 * frac).round() as i64;
                    let _ = media_cmd_tx.send(MediaRequest::new(MediaCommand::SeekTo {
                        bus_name: info.bus_name.clone(),
                        track_id: info.track_id.clone(),
                        target_us,
                        current_us: info.position_us,
                    }));
                    media_progress.set(frac);
                    ensure_media_anim();
                }
            }
        });
        media_scrubber_area.add_controller(seek_click);
    }

    // Wire Volume & Brightness transient HUD watchers
    let hud_rx = spawn_hud_watchers();
    {
        let hud_active = hud_active.clone();
        let hud_mode = hud_mode.clone();
        let hud_bar_icon = hud_bar_icon.clone();
        let hud_progress = hud_progress.clone();
        let hud_display_progress = hud_display_progress.clone();
        let hud_color = hud_color.clone();
        let hud_display_color = hud_display_color.clone();
        let hud_icon = hud_icon.clone();
        let hud_caps_area = hud_caps_area.clone();
        let hud_caps_title = hud_caps_title.clone();
        let hud_bar_area = hud_bar_area.clone();
        let hud_switch_area = hud_switch_area.clone();
        let hud_pct_label = hud_pct_label.clone();
        let hud_timer = hud_timer.clone();
        let is_expanded = is_expanded.clone();
        let sync_status_ui = sync_status_ui.clone();
        let ensure_pill_anim = ensure_pill_anim.clone();
        glib::spawn_future_local(async move {
            while let Ok(ev) = hud_rx.recv().await {
                if is_expanded.get() {
                    continue;
                }
                let was_active = hud_active.get();
                let prev_mode = hud_mode.get();

                let configure_bar =
                    |icon_state: HudBarIcon, badge: &str, target_prog: f64, target_col| {
                        hud_mode.set(HudMode::Bar);
                        hud_bar_icon.set(icon_state);
                        set_visible_if_changed(&hud_icon, true);
                        set_visible_if_changed(&hud_bar_area, true);
                        set_visible_if_changed(&hud_caps_area, false);
                        set_visible_if_changed(&hud_caps_title, false);
                        set_visible_if_changed(&hud_switch_area, false);
                        clear_hud_badge_classes(&hud_pct_label);

                        set_text_if_changed(&hud_pct_label, badge);
                        hud_progress.set(target_prog);
                        hud_color.set(target_col);
                        if !was_active || prev_mode != HudMode::Bar {
                            hud_display_progress.set(target_prog);
                            hud_display_color.set(target_col);
                        }
                        hud_icon.queue_draw();
                        hud_bar_area.queue_draw();
                    };

                let configure_toggle = |kind: HudToggleKind,
                                        active: bool,
                                        title: &str,
                                        badge: &str,
                                        active_class: &str,
                                        inactive_class: &str,
                                        off_col: (f64, f64, f64),
                                        on_col: (f64, f64, f64)| {
                    let next_mode = HudMode::Toggle(kind);
                    hud_mode.set(next_mode);
                    set_visible_if_changed(&hud_icon, false);
                    set_visible_if_changed(&hud_bar_area, false);
                    set_visible_if_changed(&hud_caps_area, true);
                    set_visible_if_changed(&hud_caps_title, true);
                    set_visible_if_changed(&hud_switch_area, true);
                    clear_hud_badge_classes(&hud_pct_label);
                    set_css_class_if(&hud_pct_label, active_class, active);
                    set_css_class_if(&hud_pct_label, inactive_class, !active);

                    set_text_if_changed(&hud_caps_title, title);
                    set_text_if_changed(&hud_pct_label, badge);
                    let target_col = if active { on_col } else { off_col };
                    if !was_active || prev_mode != next_mode {
                        hud_display_progress.set(if active { 0.0 } else { 1.0 });
                        hud_display_color.set(if active { off_col } else { on_col });
                    }
                    hud_progress.set(if active { 1.0 } else { 0.0 });
                    hud_color.set(target_col);
                    hud_caps_area.queue_draw();
                    hud_switch_area.queue_draw();
                };

                match ev {
                    HudEvent::Volume { percent, muted } => {
                        let icon_state = hud_volume_icon_state(percent, muted);
                        let badge = if muted {
                            "Muted".to_string()
                        } else {
                            format!("{percent}%")
                        };
                        let target_prog = if muted {
                            0.0
                        } else {
                            (percent as f64 / 100.0).clamp(0.0, 1.0)
                        };
                        let target_col = if muted || percent == 0 {
                            COLOR_HUD_MUTED
                        } else {
                            COLOR_STATUS_PLAYING
                        };
                        configure_bar(icon_state, &badge, target_prog, target_col);
                    }
                    HudEvent::Brightness { percent } => {
                        let badge = format!("{percent}%");
                        let target_prog = (percent as f64 / 100.0).clamp(0.0, 1.0);
                        configure_bar(HudBarIcon::Brightness, &badge, target_prog, COLOR_HUD_BRIGHT);
                    }
                    HudEvent::CapsLock { active } => {
                        configure_toggle(
                            HudToggleKind::CapsLock,
                            active,
                            "Caps Lock",
                            if active { "ON" } else { "OFF" },
                            "hud-percent-caps-on",
                            "hud-percent-caps-off",
                            COLOR_HUD_MUTED,
                            COLOR_STATUS_PAUSED,
                        );
                    }
                    HudEvent::MicMute { muted } => {
                        configure_toggle(
                            HudToggleKind::MicMute,
                            !muted,
                            "Mic",
                            if muted { "MUTED" } else { "LIVE" },
                            "hud-percent-mic-live",
                            "hud-percent-mic-muted",
                            COLOR_STATUS_FINISHED,
                            COLOR_STATUS_PLAYING,
                        );
                    }
                }
                hud_active.set(true);
                sync_status_ui();
                ensure_pill_anim();

                cancel_timer(&hud_timer);
                let hud_active_ref = hud_active.clone();
                let hud_timer_ref = hud_timer.clone();
                let sync_ref = sync_status_ui.clone();
                let anim_ref = ensure_pill_anim.clone();
                let id = glib::timeout_add_local_once(Duration::from_millis(1500), move || {
                    hud_timer_ref.borrow_mut().take();
                    hud_active_ref.set(false);
                    sync_ref();
                    anim_ref();
                });
                *hud_timer.borrow_mut() = Some(id);
            }
        });
    }

    // Wire clipboard watcher & identity-based continuous list (Flow F)
    let clipboard = WidgetExt::display(&window).clipboard();
    let clip_status_timer: Rc<RefCell<Option<SourceId>>> = Rc::new(RefCell::new(None));
    let clip_row_flash_timer: Rc<RefCell<Option<SourceId>>> = Rc::new(RefCell::new(None));
    let clip_collapse_timer: Rc<RefCell<Option<SourceId>>> = Rc::new(RefCell::new(None));
    let clip_rows: Rc<RefCell<Vec<ClipRowEntry>>> = Rc::new(RefCell::new(Vec::new()));
    let clip_empty_opacity = Rc::new(Cell::new(1.0_f64));
    let clip_empty_target_opacity = Rc::new(Cell::new(1.0_f64));
    let clip_display_height = Rc::new(Cell::new(24.0_f64));
    let clip_target_height = Rc::new(Cell::new(24.0_f64));
    let clip_anim_active = Rc::new(Cell::new(false));
    let clip_last_frame_us = Rc::new(Cell::new(0_i64));

    let ensure_clip_anim = {
        let shell = shell.clone();
        let is_expanded = is_expanded.clone();
        let spring_active = spring_active.clone();
        let clip_fixed = clip_fixed.clone();
        let clip_empty_label = clip_empty_label.clone();
        let clip_rows = clip_rows.clone();
        let clip_empty_opacity = clip_empty_opacity.clone();
        let clip_empty_target_opacity = clip_empty_target_opacity.clone();
        let clip_display_height = clip_display_height.clone();
        let clip_target_height = clip_target_height.clone();
        let clip_anim_active = clip_anim_active.clone();
        let clip_last_frame_us = clip_last_frame_us.clone();
        Rc::new(move || {
            if clip_anim_active.get() {
                return;
            }
            clip_anim_active.set(true);
            clip_last_frame_us.set(0);

            let is_expanded = is_expanded.clone();
            let spring_active = spring_active.clone();
            let clip_fixed = clip_fixed.clone();
            let clip_empty_label = clip_empty_label.clone();
            let clip_rows = clip_rows.clone();
            let clip_empty_opacity = clip_empty_opacity.clone();
            let clip_empty_target_opacity = clip_empty_target_opacity.clone();
            let clip_display_height = clip_display_height.clone();
            let clip_target_height = clip_target_height.clone();
            let clip_anim_active = clip_anim_active.clone();
            let clip_last_frame_us = clip_last_frame_us.clone();

            shell.add_tick_callback(move |_, clock| {
                if !is_expanded.get() && !spring_active.get() {
                    let mut rows = clip_rows.borrow_mut();
                    for entry in rows.iter_mut() {
                        if entry.removing {
                            clip_fixed.remove(&entry.row);
                        } else {
                            entry.anim_y = entry.target_y;
                            entry.opacity = entry.target_opacity;
                            clip_fixed.move_(&entry.row, 0.0, entry.anim_y);
                            entry.row.set_opacity(entry.opacity);
                        }
                    }
                    rows.retain(|entry| !entry.removing);
                    let empty_op = clip_empty_target_opacity.get();
                    clip_empty_opacity.set(empty_op);
                    clip_empty_label.set_opacity(empty_op);
                    let target_h = clip_target_height.get();
                    clip_display_height.set(target_h);
                    clip_fixed.set_size_request(CLIP_ROW_WIDTH, target_h.round() as i32);
                    clip_anim_active.set(false);
                    return glib::ControlFlow::Break;
                }

                let dt = frame_dt_perf("clip", &clip_last_frame_us, clock.frame_time());
                let mut any_anim = false;

                {
                    let mut rows = clip_rows.borrow_mut();
                    for entry in rows.iter_mut() {
                        let (next_y, y_anim) =
                            damp_toward(entry.anim_y, entry.target_y, 18.0, dt, 0.25);
                        let (next_op, op_anim) =
                            damp_toward(entry.opacity, entry.target_opacity, 14.0, dt, 0.005);
                        entry.anim_y = next_y;
                        entry.opacity = next_op;
                        clip_fixed.move_(&entry.row, 0.0, next_y);
                        entry.row.set_opacity(next_op);
                        if y_anim || op_anim {
                            any_anim = true;
                        }
                    }
                    rows.retain(|entry| {
                        if entry.removing && entry.opacity <= 0.005 {
                            clip_fixed.remove(&entry.row);
                            false
                        } else {
                            true
                        }
                    });
                }

                let (next_empty, empty_anim) = damp_toward(
                    clip_empty_opacity.get(),
                    clip_empty_target_opacity.get(),
                    14.0,
                    dt,
                    0.005,
                );
                clip_empty_opacity.set(next_empty);
                clip_empty_label.set_opacity(next_empty);

                let (next_h, h_anim) = damp_toward(
                    clip_display_height.get(),
                    clip_target_height.get(),
                    18.0,
                    dt,
                    0.5,
                );
                clip_display_height.set(next_h);
                clip_fixed.set_size_request(CLIP_ROW_WIDTH, next_h.round() as i32);

                if any_anim || empty_anim || h_anim {
                    glib::ControlFlow::Continue
                } else {
                    clip_anim_active.set(false);
                    glib::ControlFlow::Break
                }
            });
        })
    };

    let last_cleared: Rc<RefCell<Option<Vec<String>>>> = Rc::new(RefCell::new(None));
    let undo_timer: Rc<RefCell<Option<SourceId>>> = Rc::new(RefCell::new(None));
    #[allow(clippy::type_complexity)]
    let shelf_active = Rc::new(Cell::new(false));
    let sync_clipboard_ui_slot: Rc<RefCell<Option<std::rc::Weak<dyn Fn()>>>> =
        Rc::new(RefCell::new(None));
    let sync_clipboard_ui: Rc<dyn Fn()> = {
        let clip_history = clip_history.clone();
        let clip_fixed = clip_fixed.clone();
        let clip_empty_label = clip_empty_label.clone();
        let clip_rows = clip_rows.clone();
        let clip_empty_opacity = clip_empty_opacity.clone();
        let clip_empty_target_opacity = clip_empty_target_opacity.clone();
        let clip_display_height = clip_display_height.clone();
        let clip_target_height = clip_target_height.clone();
        let clipboard = clipboard.clone();
        let clip_status = clip_status.clone();
        let clip_clear_btn = clip_clear_btn.clone();
        let shelf_active_for_sync = shelf_active.clone();
        let last_cleared = last_cleared.clone();
        let clip_status_timer = clip_status_timer.clone();
        let clip_row_flash_timer = clip_row_flash_timer.clone();
        let clip_collapse_timer = clip_collapse_timer.clone();
        let sync_clipboard_ui_slot = sync_clipboard_ui_slot.clone();
        let save_app_state = save_app_state.clone();
        let is_expanded = is_expanded.clone();
        let spring_active = spring_active.clone();
        let ensure_clip_anim = ensure_clip_anim.clone();
        Rc::new(move || {
            let history = clip_history.borrow();
            let items = history.items();
            let has_undo = last_cleared.borrow().is_some();
            let has_unpinned = items.iter().any(|item| !item.pinned);
            if !shelf_active_for_sync.get() {
                clip_clear_btn.set_sensitive(has_undo || has_unpinned);
                set_tooltip_if_changed(
                    &clip_clear_btn,
                    Some(if has_undo {
                        "Restore cleared items"
                    } else if has_unpinned {
                        "Clear unpinned items"
                    } else {
                        "No unpinned items to clear"
                    }),
                );
            }

            {
                let mut rows = clip_rows.borrow_mut();
                for entry in rows.iter_mut() {
                    entry.slot_idx = None;
                }

                for (idx, item) in items.iter().enumerate() {
                    let target_y = (idx as f64) * CLIP_ROW_PITCH;
                    if let Some(entry) = rows
                        .iter_mut()
                        .find(|e| e.slot_idx.is_none() && e.text == item.text)
                    {
                        entry.removing = false;
                        entry.target_y = target_y;
                        entry.target_opacity = 1.0;
                        entry.slot_idx = Some(idx);
                        entry.row.set_can_target(true);
                        entry.copy_btn.set_sensitive(true);
                        entry.pin_btn.set_sensitive(true);
                        update_clip_row_state(
                            &entry.row,
                            &entry.hint_label,
                            &entry.pin_btn,
                            &entry.pin_icon,
                            &entry.pin_icon_state,
                            idx,
                            item.pinned,
                        );
                    } else {
                        let full_text = item.text.clone();
                        let pin_text = item.text.clone();
                        let row = GtkBox::new(Orientation::Horizontal, 4);
                        row.set_size_request(CLIP_ROW_WIDTH, CLIP_ROW_HEIGHT);
                        row.add_css_class("clip-row");
                        row.set_opacity(0.0);

                        let copy_btn = Button::new();
                        copy_btn.add_css_class("clip-copy-btn");
                        copy_btn.set_hexpand(true);
                        let tooltip: String = full_text.trim().chars().take(300).collect();
                        if !tooltip.is_empty() {
                            copy_btn.set_tooltip_text(Some(&tooltip));
                        }
                        let row_box = GtkBox::new(Orientation::Horizontal, 6);
                        let hint_label = Label::new(None);
                        hint_label.add_css_class("clip-key-hint");
                        hint_label.set_halign(Align::Center);
                        hint_label.set_valign(Align::Center);
                        row_box.append(&hint_label);

                        let lbl = Label::new(Some(&format_preview(&full_text)));
                        lbl.set_hexpand(true);
                        lbl.set_halign(Align::Start);
                        lbl.set_valign(Align::Center);
                        lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                        row_box.append(&lbl);
                        copy_btn.set_child(Some(&row_box));

                        let clipboard = clipboard.clone();
                        let clip_status = clip_status.clone();
                        let clip_status_timer = clip_status_timer.clone();
                        let clip_row_flash_timer = clip_row_flash_timer.clone();
                        let clip_collapse_timer_copy = clip_collapse_timer.clone();
                        let clip_rows_click = clip_rows.clone();
                        let row_click = row.clone();
                        copy_btn.connect_clicked(move |_| {
                            cancel_timer(&clip_collapse_timer_copy);
                            clipboard.set_text(&full_text);
                            flash_copied(&clip_status, &clip_status_timer);
                            flash_clip_row(&row_click, &clip_rows_click, &clip_row_flash_timer);
                        });
                        row.append(&copy_btn);

                        let pin_icon_state = Rc::new(Cell::new(item.pinned));
                        let pin_icon = DrawingArea::builder()
                            .content_width(12)
                            .content_height(12)
                            .halign(Align::Center)
                            .valign(Align::Center)
                            .build();
                        let pin_state_for_draw = pin_icon_state.clone();
                        pin_icon.set_draw_func(move |_, cr, w, h| {
                            draw_pin_icon(cr, w.min(h).max(12) as f64, pin_state_for_draw.get());
                        });
                        let pin_btn = Button::new();
                        pin_btn.add_css_class("clip-pin-btn");
                        pin_btn.set_valign(Align::Center);
                        pin_btn.set_child(Some(&pin_icon));
                        let clip_history_pin = clip_history.clone();
                        let sync_slot = sync_clipboard_ui_slot.clone();
                        let clip_collapse_timer_pin = clip_collapse_timer.clone();
                        let save_state_pin = save_app_state.clone();
                        pin_btn.connect_clicked(move |_| {
                            cancel_timer(&clip_collapse_timer_pin);
                            if clip_history_pin.borrow_mut().toggle_pin(&pin_text) {
                                save_state_pin();
                                if let Some(sync) =
                                    sync_slot.borrow().as_ref().and_then(|w| w.upgrade())
                                {
                                    sync();
                                }
                            }
                        });
                        row.append(&pin_btn);

                        update_clip_row_state(
                            &row,
                            &hint_label,
                            &pin_btn,
                            &pin_icon,
                            &pin_icon_state,
                            idx,
                            item.pinned,
                        );
                        clip_fixed.put(&row, 0.0, target_y);

                        rows.push(ClipRowEntry {
                            text: item.text.clone(),
                            row,
                            copy_btn,
                            hint_label,
                            pin_btn,
                            pin_icon,
                            pin_icon_state,
                            anim_y: target_y,
                            target_y,
                            opacity: 0.0,
                            target_opacity: 1.0,
                            removing: false,
                            slot_idx: Some(idx),
                        });
                    }
                }

                for entry in rows.iter_mut() {
                    if entry.slot_idx.is_none() {
                        entry.removing = true;
                        entry.target_opacity = 0.0;
                        entry.row.set_can_target(false);
                        entry.copy_btn.set_sensitive(false);
                        entry.pin_btn.set_sensitive(false);
                    }
                }

                // Keep widget sibling order aligned with visual slot order for Tab focus navigation.
                rows.sort_by_key(|e| e.slot_idx.unwrap_or(usize::MAX));
                let mut prev_row: Option<GtkBox> = None;
                for entry in rows.iter().filter(|e| !e.removing) {
                    entry
                        .row
                        .insert_after(&clip_fixed, prev_row.as_ref());
                    prev_row = Some(entry.row.clone());
                }
            }

            let empty_op = if items.is_empty() { 1.0 } else { 0.0 };
            let target_h = if items.is_empty() {
                24.0
            } else {
                (items.len() as f64) * CLIP_ROW_PITCH - CLIP_ROW_GAP
            };
            clip_empty_target_opacity.set(empty_op);
            clip_target_height.set(target_h);

            if is_expanded.get() || spring_active.get() {
                ensure_clip_anim();
            } else {
                let mut rows = clip_rows.borrow_mut();
                for entry in rows.iter_mut() {
                    if entry.removing {
                        clip_fixed.remove(&entry.row);
                    } else {
                        entry.anim_y = entry.target_y;
                        entry.opacity = entry.target_opacity;
                        clip_fixed.move_(&entry.row, 0.0, entry.anim_y);
                        entry.row.set_opacity(entry.opacity);
                    }
                }
                rows.retain(|entry| !entry.removing);
                clip_empty_opacity.set(empty_op);
                clip_empty_label.set_opacity(empty_op);
                clip_display_height.set(target_h);
                clip_fixed.set_size_request(CLIP_ROW_WIDTH, target_h.round() as i32);
            }
        })
    };
    *sync_clipboard_ui_slot.borrow_mut() = Some(Rc::downgrade(&sync_clipboard_ui));
    sync_clipboard_ui();

    let shelf_store = Rc::new(RefCell::new(ShelfStore::default()));
    type UiCallbackSlot = Rc<RefCell<Option<std::rc::Weak<dyn Fn()>>>>;
    let sync_shelf_ui_slot: UiCallbackSlot = Rc::new(RefCell::new(None));
    let sync_shelf_ui: Rc<dyn Fn()> = {
        let shelf_store = shelf_store.clone();
        let shelf_list = shelf_list.clone();
        let shelf_empty_box = shelf_empty_box.clone();
        let tab_shelf_btn = tab_shelf_btn.clone();
        let clip_clear_btn = clip_clear_btn.clone();
        let shelf_active = shelf_active.clone();
        let clipboard = clipboard.clone();
        let clip_status = clip_status.clone();
        let clip_status_timer = clip_status_timer.clone();
        let sync_shelf_ui_slot = sync_shelf_ui_slot.clone();
        Rc::new(move || {
            let store = shelf_store.borrow();
            let items = store.items();
            let count = items.len();
            let tab_label = if count == 0 {
                "Shelf".to_string()
            } else {
                format!("Shelf · {count}")
            };
            set_label_if_changed(&tab_shelf_btn, &tab_label);

            if shelf_active.get() {
                clip_clear_btn.set_label("Clear");
                clip_clear_btn.remove_css_class("notch-btn-undo");
                clip_clear_btn.set_sensitive(count > 0);
                set_tooltip_if_changed(
                    &clip_clear_btn,
                    Some(if count > 0 {
                        "Clear shelf items"
                    } else {
                        "Shelf is empty"
                    }),
                );
            }

            while let Some(child) = shelf_list.first_child() {
                shelf_list.remove(&child);
            }
            set_visible_if_changed(&shelf_empty_box, count == 0);
            set_visible_if_changed(&shelf_list, count > 0);

            for (idx, item) in items.iter().enumerate() {
                let row = GtkBox::new(Orientation::Horizontal, 6);
                row.add_css_class("shelf-row");
                row.set_size_request(CLIP_ROW_WIDTH, 30);

                let info_box = GtkBox::new(Orientation::Horizontal, 6);
                info_box.set_hexpand(true);
                info_box.set_valign(Align::Center);

                let badge = Label::new(Some(&item.ext_badge));
                badge.add_css_class("shelf-ext-badge");
                badge.set_halign(Align::Center);
                badge.set_valign(Align::Center);

                let name_lbl = Label::new(Some(&item.name));
                name_lbl.add_css_class("shelf-name");
                name_lbl.set_hexpand(true);
                name_lbl.set_halign(Align::Start);
                name_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
                name_lbl.set_max_width_chars(24);

                let size_lbl = Label::new(Some(&format_file_size(item.size_bytes, item.is_dir)));
                size_lbl.add_css_class("shelf-size");
                size_lbl.set_halign(Align::End);

                info_box.append(&badge);
                info_box.append(&name_lbl);
                info_box.append(&size_lbl);
                info_box.set_tooltip_text(Some(&format!(
                    "{}\nDrag out to another app",
                    item.path.display()
                )));

                let drag_source = DragSource::new();
                drag_source.set_actions(gdk::DragAction::COPY);
                let drag_path = item.path.clone();
                drag_source.connect_prepare(move |_, _, _| {
                    let file = gio::File::for_path(&drag_path);
                    let list = gdk::FileList::from_array(&[file]);
                    Some(gdk::ContentProvider::for_value(&list.to_value()))
                });
                info_box.add_controller(drag_source);

                let copy_btn = Button::with_label("Cp");
                copy_btn.add_css_class("shelf-row-btn");
                copy_btn.set_valign(Align::Center);
                copy_btn.set_tooltip_text(Some("Copy file path"));
                let copy_path = item.path.to_string_lossy().into_owned();
                let clipboard = clipboard.clone();
                let clip_status = clip_status.clone();
                let clip_status_timer = clip_status_timer.clone();
                copy_btn.connect_clicked(move |_| {
                    clipboard.set_text(&copy_path);
                    flash_copied(&clip_status, &clip_status_timer);
                });

                let remove_btn = Button::with_label("×");
                remove_btn.add_css_class("shelf-row-btn");
                remove_btn.set_valign(Align::Center);
                remove_btn.set_tooltip_text(Some("Remove from shelf"));
                let shelf_store_rm = shelf_store.clone();
                let sync_slot = sync_shelf_ui_slot.clone();
                remove_btn.connect_clicked(move |_| {
                    if shelf_store_rm.borrow_mut().remove_at(idx).is_some() {
                        if let Some(sync) = sync_slot.borrow().as_ref().and_then(|w| w.upgrade()) {
                            sync();
                        }
                    }
                });

                row.append(&info_box);
                row.append(&copy_btn);
                row.append(&remove_btn);
                shelf_list.append(&row);
            }
        })
    };
    *sync_shelf_ui_slot.borrow_mut() = Some(Rc::downgrade(&sync_shelf_ui));
    sync_shelf_ui();

    let set_bottom_tab: Rc<dyn Fn(bool)> = {
        let shelf_active = shelf_active.clone();
        let bottom_stack = bottom_stack.clone();
        let tab_clip_btn = tab_clip_btn.clone();
        let tab_shelf_btn = tab_shelf_btn.clone();
        let sync_clipboard_ui = sync_clipboard_ui.clone();
        let sync_shelf_ui = sync_shelf_ui.clone();
        Rc::new(move |to_shelf| {
            shelf_active.set(to_shelf);
            set_css_class_if(&tab_clip_btn, "notch-btn-segment-active", !to_shelf);
            set_css_class_if(&tab_shelf_btn, "shelf-tab-active", to_shelf);
            bottom_stack.set_visible_child_name(if to_shelf { "shelf" } else { "clipboard" });
            if to_shelf {
                sync_shelf_ui();
            } else {
                sync_clipboard_ui();
            }
        })
    };
    {
        let set_bottom_tab = set_bottom_tab.clone();
        tab_clip_btn.connect_clicked(move |_| set_bottom_tab(false));
    }
    {
        let set_bottom_tab = set_bottom_tab.clone();
        tab_shelf_btn.connect_clicked(move |_| set_bottom_tab(true));
    }

    {
        let clip_history = clip_history.clone();
        let sync_clipboard_ui = sync_clipboard_ui.clone();
        let shelf_store = shelf_store.clone();
        let sync_shelf_ui = sync_shelf_ui.clone();
        let shelf_active = shelf_active.clone();
        let last_cleared = last_cleared.clone();
        let undo_timer = undo_timer.clone();
        let clip_collapse_timer = clip_collapse_timer.clone();
        let clip_clear_btn_ref = clip_clear_btn.clone();
        clip_clear_btn.connect_clicked(move |_| {
            cancel_timer(&clip_collapse_timer);
            if shelf_active.get() {
                if shelf_store.borrow_mut().clear() {
                    sync_shelf_ui();
                }
                return;
            }
            if let Some(saved) = take_clipboard_undo(&last_cleared, &undo_timer, &clip_clear_btn_ref) {
                clip_history.borrow_mut().restore_unpinned(saved);
                sync_clipboard_ui();
                return;
            }

            let snapshot = clip_history.borrow_mut().clear_unpinned();
            if snapshot.is_empty() {
                return;
            }

            *last_cleared.borrow_mut() = Some(snapshot);
            clip_clear_btn_ref.set_label("Undo");
            clip_clear_btn_ref.add_css_class("notch-btn-undo");
            sync_clipboard_ui();

            cancel_timer(&undo_timer);
            let last_cleared = last_cleared.clone();
            let undo_timer_ref = undo_timer.clone();
            let btn_ref = clip_clear_btn_ref.clone();
            let sync_ref = sync_clipboard_ui.clone();
            let id = glib::timeout_add_local_once(Duration::from_secs(4), move || {
                undo_timer_ref.borrow_mut().take();
                *last_cleared.borrow_mut() = None;
                btn_ref.set_label("Clear");
                btn_ref.remove_css_class("notch-btn-undo");
                sync_ref();
            });
            *undo_timer.borrow_mut() = Some(id);
        });
    }
    {
        let clip_history = clip_history.clone();
        let sync_clipboard_ui = sync_clipboard_ui.clone();
        let last_cleared = last_cleared.clone();
        let undo_timer = undo_timer.clone();
        let clip_clear_btn = clip_clear_btn.clone();
        clipboard.connect_changed(move |cb| {
            let cb = cb.clone();
            let clip_history = clip_history.clone();
            let sync_clipboard_ui = sync_clipboard_ui.clone();
            let last_cleared = last_cleared.clone();
            let undo_timer = undo_timer.clone();
            let clip_clear_btn = clip_clear_btn.clone();
            glib::spawn_future_local(async move {
                if let Ok(Some(text)) = cb.read_text_future().await {
                    if clip_history.borrow_mut().push(&text) {
                        let _ = take_clipboard_undo(&last_cleared, &undo_timer, &clip_clear_btn);
                        sync_clipboard_ui();
                    }
                }
            });
        });
    }

    // Spring animation state for liquid pill -> Bento HUD morph
    let spring = Rc::new(RefCell::new(SpringState::new()));
    let last_frame_us = Rc::new(Cell::new(0_i64));
    let manually_hidden = Rc::new(Cell::new(false));
    let is_pinned = Rc::new(Cell::new(false));
    let xid_cell: Rc<Cell<Option<u32>>> = Rc::new(Cell::new(None));
    let prev_focus_xid: Rc<Cell<Option<u32>>> = Rc::new(Cell::new(None));
    let took_focus = Rc::new(Cell::new(false));
    let pending_focus = Rc::new(Cell::new(false));
    let hover_timer: Rc<RefCell<Option<SourceId>>> = Rc::new(RefCell::new(None));

    let focus_notch = {
        let xid_cell = xid_cell.clone();
        let prev_focus_xid = prev_focus_xid.clone();
        let took_focus = took_focus.clone();
        let x11_mon = x11_mon.clone();
        Rc::new(move || {
            let t0 = perf::now();
            let active = if let Some(ref mon) = *x11_mon {
                mon.active_window()
            } else {
                x11::active_window()
            };
            if let Some(active) = active.filter(|&w| Some(w) != xid_cell.get()) {
                prev_focus_xid.set(Some(active));
            }
            if let Some(xid) = xid_cell.get() {
                if let Some(ref mon) = *x11_mon {
                    mon.focus_window(xid);
                } else {
                    x11::focus_notch_window(xid);
                }
                took_focus.set(true);
            }
            if let Some(t0) = t0 {
                perf::log(&format!(
                    "x11 focus_notch: {:.2}ms",
                    perf::ms(t0.elapsed())
                ));
            }
        })
    };

    let ensure_spring_running = {
        let shell = shell.clone();
        let pill_bar = pill_bar.clone();
        let pill_status_morph = pill_status_morph.clone();
        let expanded_clip = expanded_clip.clone();
        let expanded_body = expanded_body.clone();
        let topbar_root = topbar_root.clone();
        let media_card = media_card.clone();
        let timer_card = timer_card.clone();
        let clip_card = clip_card.clone();
        let spring = spring.clone();
        let spring_active = spring_active.clone();
        let last_frame_us = last_frame_us.clone();
        let collapsed_width = collapsed_width.clone();
        let is_expanded = is_expanded.clone();
        let pending_focus = pending_focus.clone();
        let timer_toggle_btn = timer_toggle_btn.clone();
        let next_phase_btn = next_phase_btn.clone();
        let media_toggle = media_toggle.clone();
        Rc::new(move || {
            if spring_active.get() {
                return;
            }
            spring_active.set(true);
            last_frame_us.set(0);

            let spring = spring.clone();
            let spring_active = spring_active.clone();
            let last_frame_us = last_frame_us.clone();
            let pill_bar = pill_bar.clone();
            let pill_status_morph = pill_status_morph.clone();
            let expanded_clip = expanded_clip.clone();
            let expanded_body = expanded_body.clone();
            let topbar_root = topbar_root.clone();
            let media_card = media_card.clone();
            let timer_card = timer_card.clone();
            let clip_card = clip_card.clone();
            let collapsed_width = collapsed_width.clone();
            let is_expanded = is_expanded.clone();
            let pending_focus = pending_focus.clone();
            let timer_toggle_btn = timer_toggle_btn.clone();
            let next_phase_btn = next_phase_btn.clone();
            let media_toggle = media_toggle.clone();

            let spring_t0 = perf::now();
            let spring_frames = Cell::new(0_u32);
            let spring_max_dt_ms = Cell::new(0.0_f64);

            shell.add_tick_callback(move |shell_widget, clock| {
                let dt = frame_dt_perf("spring", &last_frame_us, clock.frame_time());
                if spring_t0.is_some() {
                    let f = spring_frames.get() + 1;
                    spring_frames.set(f);
                    if f > 1 {
                        spring_max_dt_ms.set(spring_max_dt_ms.get().max(dt * 1000.0));
                    }
                }

                let mut sp = spring.borrow_mut();
                let moving = sp.step(dt);
                let p = sp.value.clamp(0.0, 1.04);

                let base_w = collapsed_width.get();
                let w = (base_w as f64 + (EXPANDED_WIDTH - base_w) as f64 * p).round() as i32;
                let h = (COLLAPSED_HEIGHT as f64
                    + (EXPANDED_HEIGHT - COLLAPSED_HEIGHT) as f64 * p)
                    .round() as i32;
                let clamped_w = w.max(base_w);
                shell_widget.set_size_request(clamped_w, h.max(COLLAPSED_HEIGHT));

                // Keep Bento content centered inside the smoothly expanding clip viewport
                let inner_w = (clamped_w - 2).max(0);
                let center_offset = ((EXPANDED_INNER_WIDTH - inner_w) as f64 / 2.0).max(0.0);
                expanded_clip.hadjustment().set_value(center_offset);

                // Option A cross-morph: compact pill fades out early (p: 0.0 -> 0.35),
                // Top Bar fades in on the inverse curve
                let pill_alpha = pill_cross_morph_opacity(p);
                pill_bar.set_opacity(pill_alpha);
                topbar_root.set_opacity(1.0 - pill_alpha);
                if pill_alpha <= 0.01 {
                    if pill_bar.can_target() {
                        pill_bar.set_can_target(false);
                        pill_bar.set_sensitive(false);
                    }
                } else if !is_expanded.get() && !pill_bar.can_target() {
                    pill_bar.set_can_target(true);
                    pill_bar.set_sensitive(true);
                    pill_status_morph.queue_draw();
                }

                // Staggered Bento cascade: Media -> Timer -> Clipboard
                let body_alpha = ((p - 0.18) / 0.82).clamp(0.0, 1.0);
                if body_alpha > 0.01 {
                    expanded_body.set_opacity(1.0);
                    media_card.set_opacity(((p - 0.18) / 0.55).clamp(0.0, 1.0));
                    timer_card.set_opacity(((p - 0.28) / 0.55).clamp(0.0, 1.0));
                    clip_card.set_opacity(((p - 0.38) / 0.55).clamp(0.0, 1.0));
                    if pending_focus.get() && is_expanded.get() {
                        pending_focus.set(false);
                        let m_toggle = media_toggle.clone();
                        let toggle_btn = timer_toggle_btn.clone();
                        let next_btn = next_phase_btn.clone();
                        glib::idle_add_local_once(move || {
                            if m_toggle.is_sensitive() && m_toggle.get_visible() {
                                m_toggle.grab_focus();
                            } else if toggle_btn.get_visible() {
                                toggle_btn.grab_focus();
                            } else if next_btn.get_visible() {
                                next_btn.grab_focus();
                            }
                        });
                    }
                } else {
                    expanded_body.set_opacity(0.0);
                    if !is_expanded.get() && expanded_clip.is_sensitive() {
                        expanded_clip.set_sensitive(false);
                    }
                }

                if !moving {
                    if !is_expanded.get() {
                        pill_bar.set_opacity(1.0);
                        pill_bar.set_can_target(true);
                        pill_bar.set_sensitive(true);
                    } else {
                        pill_bar.set_opacity(0.0);
                        pill_bar.set_can_target(false);
                        pill_bar.set_sensitive(false);
                    }
                    if let Some(t0) = spring_t0 {
                        let dir = if is_expanded.get() { "expand" } else { "collapse" };
                        perf::log(&format!(
                            "spring_morph ({dir}): frames={}, total={:.1}ms, max_dt={:.1}ms",
                            spring_frames.get(),
                            perf::ms(t0.elapsed()),
                            spring_max_dt_ms.get()
                        ));
                    }
                    spring_active.set(false);
                    glib::ControlFlow::Break
                } else {
                    glib::ControlFlow::Continue
                }
            });
        })
    };

    let set_expanded = {
        let window = window.clone();
        let shell = shell.clone();
        let pill_bar = pill_bar.clone();
        let pin_btn = pin_btn.clone();
        let pin_icon = pin_icon.clone();
        let pin_icon_state = pin_icon_state.clone();
        let expanded_clip = expanded_clip.clone();
        let is_expanded = is_expanded.clone();
        let is_pinned = is_pinned.clone();
        let fs_hidden = fs_hidden.clone();
        let spring = spring.clone();
        let ensure_spring_running = ensure_spring_running.clone();
        let collapsed_width = collapsed_width.clone();
        let hud_active = hud_active.clone();
        let hud_timer = hud_timer.clone();
        let clip_collapse_timer = clip_collapse_timer.clone();
        let clip_row_flash_timer = clip_row_flash_timer.clone();
        let clip_rows = clip_rows.clone();
        let sync_status_ui = sync_status_ui.clone();
        let xid_cell = xid_cell.clone();
        let prev_focus_xid = prev_focus_xid.clone();
        let took_focus = took_focus.clone();
        let x11_mon = x11_mon.clone();
        let pending_focus = pending_focus.clone();
        let popovers = popovers.clone();
        let popover_open = popover_open.clone();
        Rc::new(move |expand: bool| {
            if !expand {
                popdown_all(&popovers, &popover_open);
                is_pinned.set(false);
                pending_focus.set(false);
                sync_pin_cue(&shell, &pin_btn, &pin_icon, &pin_icon_state, false, false);
                cancel_timer(&clip_collapse_timer);
                cancel_timer(&clip_row_flash_timer);
                for entry in clip_rows.borrow().iter() {
                    entry.row.remove_css_class("clip-row-copied");
                }
            }
            if is_expanded.get() == expand {
                return;
            }
            is_expanded.set(expand);
            if expand {
                sync_pin_cue(
                    &shell,
                    &pin_btn,
                    &pin_icon,
                    &pin_icon_state,
                    true,
                    is_pinned.get(),
                );
            }
            expanded_clip.set_can_target(expand);
            if expand {
                expanded_clip.set_sensitive(true);
                pill_bar.set_can_target(false);
                pill_bar.set_sensitive(false);
            }
            if expand && hud_active.get() {
                cancel_timer(&hud_timer);
                hud_active.set(false);
            }
            if !expand && took_focus.replace(false) {
                let t0 = perf::now();
                let prev = prev_focus_xid.take();
                let had_focus = xid_cell.get().is_some_and(|xid| {
                    if let Some(ref mon) = *x11_mon {
                        mon.has_input_focus(xid)
                    } else {
                        x11::has_input_focus(xid)
                    }
                });
                if had_focus {
                    if let Some(ref mon) = *x11_mon {
                        mon.restore_input_focus(prev);
                    } else {
                        x11::restore_input_focus(prev);
                    }
                }
                if let Some(t0) = t0 {
                    perf::log(&format!(
                        "x11 collapse_focus_check (had_focus={had_focus}): {:.2}ms",
                        perf::ms(t0.elapsed())
                    ));
                }
            } else if !expand {
                prev_focus_xid.set(None);
            }
            sync_status_ui();
            spring.borrow_mut().target = if expand { 1.0 } else { 0.0 };
            if !fs_hidden.get() {
                update_input_region(&window, expand, collapsed_width.get());
            }
            ensure_spring_running();
        })
    };

    // System / tray popovers and Activate
    {
        #[allow(clippy::type_complexity)]
        let show_popover: Rc<dyn Fn(&Button, GtkBox)> = {
            let popovers = popovers.clone();
            let popover_open = popover_open.clone();
            let window = window.clone();
            let x11_mon = x11_mon.clone();
            let set_expanded = set_expanded.clone();
            let is_pinned = is_pinned.clone();
            let hover_timer = hover_timer.clone();
            Rc::new(move |trigger, content| {
                cancel_timer(&hover_timer);
                popdown_all(&popovers, &popover_open);
                let popover = Popover::new();
                popover.set_parent(trigger);
                popover.set_position(PositionType::Bottom);
                popover.set_autohide(true);
                popover.set_has_arrow(false);
                popover.set_size_request(236, -1);
                popover.add_css_class("system-popover");
                popover.set_child(Some(&content));

                let popover_for_close = popover.downgrade();
                let trigger_for_close = trigger.clone();
                let popovers_for_close = popovers.clone();
                let open_for_close = popover_open.clone();
                let set_for_close = set_expanded.clone();
                let pinned_for_close = is_pinned.clone();
                let timer_for_close = hover_timer.clone();
                let window_for_close = window.clone();
                let mon_for_close = x11_mon.clone();
                popover.connect_closed(move |_| {
                    let Some(popover) = popover_for_close.upgrade() else {
                        return;
                    };
                    popovers_for_close
                        .borrow_mut()
                        .retain(|open| open != &popover);
                    let still_open = !popovers_for_close.borrow().is_empty();
                    open_for_close.set(still_open);
                    popover.unparent();
                    if still_open {
                        return;
                    }
                    trigger_for_close.grab_focus();
                    let pointer_outside = mon_for_close
                        .as_ref()
                        .as_ref()
                        .map(|mon| !pointer_inside_window(mon, &window_for_close))
                        .unwrap_or(true);
                    if pinned_for_close.get() || !pointer_outside {
                        return;
                    }
                    cancel_timer(&timer_for_close);
                    let set_for_timer = set_for_close.clone();
                    let pinned_for_timer = pinned_for_close.clone();
                    let open_for_timer = open_for_close.clone();
                    let timer_ref = timer_for_close.clone();
                    let id = glib::timeout_add_local_once(Duration::from_millis(420), move || {
                        timer_ref.borrow_mut().take();
                        if !pinned_for_timer.get() && !open_for_timer.get() {
                            set_for_timer(false);
                        }
                    });
                    *timer_for_close.borrow_mut() = Some(id);
                });

                popovers.borrow_mut().push(popover.clone());
                popover_open.set(true);
                popover.popup();
            })
        };

        let caffeine = Rc::new(RefCell::new(CaffeineInhibitor::default()));
        {
            let caffeine = caffeine.clone();
            let caffeine_icon = caffeine_icon.clone();
            let caffeine_icon_state = caffeine_icon_state.clone();
            caffeine_btn.connect_clicked(move |btn| {
                let active = caffeine.borrow_mut().toggle();
                caffeine_icon_state.set(active);
                caffeine_icon.queue_draw();
                set_css_class_if(btn, "caffeine-btn-active", active);
                btn.set_tooltip_text(Some(if active {
                    "Keep-Awake: On (click to allow sleep)"
                } else {
                    "Keep-Awake: Off (click to stay awake)"
                }));
            });
        }

        let calendar_btn_click = calendar_btn.clone();
        let show_calendar = show_popover.clone();
        let calendar_events_pop = calendar_events.clone();
        let calendar_icon_pop = calendar_icon.clone();
        let calendar_icon_soon_pop = calendar_icon_soon.clone();
        calendar_btn_click.connect_clicked(move |button| {
            let fresh = load_local_events();
            *calendar_events_pop.borrow_mut() = fresh;
            let now = Local::now();
            let events = upcoming_events_at(&calendar_events_pop.borrow(), now, 4);
            let soon_diff = events.first().map(|ev| (ev.start - now).num_minutes());
            let is_soon = soon_diff.is_some_and(|m| m <= 15);
            if calendar_icon_soon_pop.get() != is_soon {
                calendar_icon_soon_pop.set(is_soon);
                calendar_icon_pop.queue_draw();
            }

            let content = GtkBox::new(Orientation::Vertical, 10);
            content.add_css_class("system-popover-content");
            content.set_size_request(248, -1);

            let (pill_text, pill_class) = match soon_diff {
                Some(m) if m <= 0 => ("Now".to_string(), Some("system-popover-pill-blue")),
                Some(m) if m <= 15 => (format!("In {m}m"), Some("system-popover-pill-blue")),
                Some(_) => (format!("{} today", events.len()), None),
                None => ("Clear".to_string(), None),
            };
            content.append(&build_popover_header("UPCOMING", &pill_text, pill_class));

            if events.is_empty() {
                let empty = Label::new(Some(
                    "No upcoming events in the next 24h\nReads ~/.config/notch/calendar.ics & local .ics",
                ));
                empty.add_css_class("system-popover-muted");
                empty.set_halign(Align::Start);
                content.append(&empty);
            } else {
                let list = GtkBox::new(Orientation::Vertical, 4);
                for (idx, ev) in events.iter().enumerate() {
                    let soon = idx == 0 && (ev.start - now).num_minutes() <= 15;
                    let row = GtkBox::new(Orientation::Horizontal, 8);
                    row.add_css_class("system-popover-row");
                    if soon {
                        row.add_css_class("system-popover-row-blue");
                    }
                    let time_lbl = Label::new(Some(&ev.start.format("%H:%M").to_string()));
                    time_lbl.add_css_class("system-popover-time");
                    if soon {
                        time_lbl.add_css_class("system-popover-time-soon");
                    }
                    let sum_lbl = Label::new(Some(&ev.summary));
                    sum_lbl.add_css_class("system-popover-row-text");
                    sum_lbl.set_halign(Align::Start);
                    sum_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                    sum_lbl.set_max_width_chars(22);
                    row.append(&time_lbl);
                    row.append(&sum_lbl);
                    list.append(&row);
                }
                content.append(&list);
            }

            show_calendar(button, content);
        });

        let controls_btn_click = controls_btn.clone();
        let show_controls = show_popover.clone();
        let caffeine_for_controls = caffeine.clone();
        controls_btn_click.connect_clicked(move |button| {
            let content = GtkBox::new(Orientation::Vertical, 10);
            content.add_css_class("system-popover-content");
            content.set_size_request(248, -1);

            let awake = caffeine_for_controls.borrow().is_active();
            let (pill_text, pill_class) = if awake {
                ("Awake", Some("system-popover-pill-amber"))
            } else {
                ("Quick", None)
            };
            content.append(&build_popover_header("CONTROLS", pill_text, pill_class));

            // Volume row
            let (vol_pct, muted) = current_volume_and_mute().unwrap_or((50, false));
            let vol_row = GtkBox::new(Orientation::Horizontal, 8);
            let mute_btn = Button::new();
            mute_btn.add_css_class("system-btn");
            mute_btn.set_size_request(24, 24);
            let mute_state = Rc::new(Cell::new((vol_pct, muted)));
            let mute_icon = DrawingArea::builder()
                .content_width(16)
                .content_height(16)
                .halign(Align::Center)
                .valign(Align::Center)
                .build();
            let mute_state_draw = mute_state.clone();
            mute_icon.set_draw_func(move |_, cr, _, _| {
                let (v, m) = mute_state_draw.get();
                let waves = if v >= 66 { 3 } else if v >= 33 { 2 } else if v > 0 { 1 } else { 0 };
                let _ = cr.save();
                cr.scale(16.0 / 18.0, 16.0 / 18.0);
                draw_hud_bar_icon(
                    cr,
                    HudBarIcon::Volume { waves, muted: m },
                    if m { COLOR_HUD_MUTED } else { COLOR_STATUS_PLAYING },
                );
                let _ = cr.restore();
            });
            mute_btn.set_child(Some(&mute_icon));
            mute_btn.set_tooltip_text(Some("Toggle mute"));

            let vol_scale = Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 2.0);
            vol_scale.add_css_class("notch-scale");
            vol_scale.set_draw_value(false);
            vol_scale.set_hexpand(true);
            vol_scale.set_value(vol_pct as f64);

            let vol_label = Label::new(Some(&if muted {
                "Muted".to_string()
            } else {
                format!("{vol_pct}%")
            }));
            vol_label.add_css_class("system-popover-muted");
            vol_label.set_size_request(36, -1);
            vol_label.set_halign(Align::End);

            {
                let vol_label = vol_label.clone();
                let mute_state = mute_state.clone();
                let mute_icon = mute_icon.clone();
                vol_scale.connect_value_changed(move |s| {
                    let pct = s.value().round().clamp(0.0, 100.0) as u8;
                    set_volume_percent(pct);
                    mute_state.set((pct, false));
                    mute_icon.queue_draw();
                    set_text_if_changed(&vol_label, &format!("{pct}%"));
                });
            }
            {
                let vol_label = vol_label.clone();
                let mute_state = mute_state.clone();
                let mute_icon = mute_icon.clone();
                mute_btn.connect_clicked(move |_| {
                    toggle_sink_mute();
                    let (v, m) = mute_state.get();
                    let next_muted = !m;
                    mute_state.set((v, next_muted));
                    mute_icon.queue_draw();
                    set_text_if_changed(
                        &vol_label,
                        &if next_muted {
                            "Muted".to_string()
                        } else {
                            format!("{v}%")
                        },
                    );
                });
            }
            vol_row.append(&mute_btn);
            vol_row.append(&vol_scale);
            vol_row.append(&vol_label);
            content.append(&vol_row);

            // Brightness row (only when backlight exists)
            if let Some(bri_pct) = current_brightness_percent() {
                let bri_row = GtkBox::new(Orientation::Horizontal, 8);
                let bri_icon = DrawingArea::builder()
                    .content_width(16)
                    .content_height(16)
                    .halign(Align::Center)
                    .valign(Align::Center)
                    .build();
                bri_icon.set_draw_func(|_, cr, _, _| {
                    let _ = cr.save();
                    cr.scale(16.0 / 18.0, 16.0 / 18.0);
                    draw_hud_bar_icon(cr, HudBarIcon::Brightness, COLOR_STATUS_FOCUS);
                    let _ = cr.restore();
                });
                let bri_wrap = GtkBox::new(Orientation::Horizontal, 0);
                bri_wrap.set_size_request(24, 24);
                bri_wrap.set_halign(Align::Center);
                bri_wrap.set_valign(Align::Center);
                bri_wrap.append(&bri_icon);

                let bri_scale = Scale::with_range(Orientation::Horizontal, 5.0, 100.0, 2.0);
                bri_scale.add_css_class("notch-scale");
                bri_scale.add_css_class("notch-scale-amber");
                bri_scale.set_draw_value(false);
                bri_scale.set_hexpand(true);
                bri_scale.set_value(bri_pct.max(5) as f64);

                let bri_label = Label::new(Some(&format!("{bri_pct}%")));
                bri_label.add_css_class("system-popover-muted");
                bri_label.set_size_request(36, -1);
                bri_label.set_halign(Align::End);

                let bri_label_ref = bri_label.clone();
                bri_scale.connect_value_changed(move |s| {
                    let pct = s.value().round().clamp(5.0, 100.0) as u8;
                    set_brightness_percent(pct);
                    set_text_if_changed(&bri_label_ref, &format!("{pct}%"));
                });

                bri_row.append(&bri_wrap);
                bri_row.append(&bri_scale);
                bri_row.append(&bri_label);
                content.append(&bri_row);
            }

            // Audio output switcher
            let sinks = list_audio_sinks();
            if !sinks.is_empty() {
                let out_lbl = Label::new(Some("OUTPUT"));
                out_lbl.add_css_class("system-popover-title");
                out_lbl.set_halign(Align::Start);
                content.append(&out_lbl);

                let sink_list = GtkBox::new(Orientation::Vertical, 4);
                let sink_buttons: Rc<RefCell<Vec<(Button, GtkBox, String)>>> =
                    Rc::new(RefCell::new(Vec::new()));
                for sink in sinks.into_iter().take(4) {
                    let row_btn = Button::new();
                    row_btn.add_css_class("system-popover-row");
                    if sink.is_default {
                        row_btn.add_css_class("system-popover-row-active");
                    }
                    let inner = GtkBox::new(Orientation::Horizontal, 8);
                    let dot = GtkBox::new(Orientation::Horizontal, 0);
                    dot.add_css_class("system-popover-dot");
                    dot.add_css_class("system-popover-dot-mint");
                    dot.set_valign(Align::Center);
                    dot.set_visible(sink.is_default);
                    let lbl = Label::new(Some(&sink.description));
                    lbl.add_css_class("system-popover-row-text");
                    lbl.set_halign(Align::Start);
                    lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                    lbl.set_max_width_chars(24);
                    inner.append(&dot);
                    inner.append(&lbl);
                    row_btn.set_child(Some(&inner));

                    let sink_name = sink.name.clone();
                    let sink_buttons_ref = sink_buttons.clone();
                    row_btn.connect_clicked(move |_| {
                        set_default_sink(&sink_name);
                        for (b, d, n) in sink_buttons_ref.borrow().iter() {
                            let active = n == &sink_name;
                            set_css_class_if(b, "system-popover-row-active", active);
                            set_visible_if_changed(d, active);
                        }
                    });
                    sink_buttons
                        .borrow_mut()
                        .push((row_btn.clone(), dot, sink.name));
                    sink_list.append(&row_btn);
                }
                content.append(&sink_list);
            }

            show_controls(button, content);
        });

        let battery_btn_click = battery_btn.clone();
        let latest_battery_for_popover = latest_battery.clone();
        let show_battery = show_popover.clone();
        battery_btn_click.connect_clicked(move |button| {
            let info = latest_battery_for_popover.borrow().clone();
            let content = GtkBox::new(Orientation::Vertical, 10);
            content.add_css_class("system-popover-content");
            content.set_size_request(236, -1);
            match info {
                Some(info) => {
                    let (pill_text, pill_class) = match info.state {
                        BatteryState::Charging => ("Charging", Some("system-popover-pill-blue")),
                        BatteryState::Full => ("Full", Some("system-popover-pill-mint")),
                        BatteryState::Discharging if info.percent <= 10 => {
                            ("Critical", Some("system-popover-pill-red"))
                        }
                        BatteryState::Discharging if info.percent <= 20 => {
                            ("Low", Some("system-popover-pill-amber"))
                        }
                        BatteryState::Discharging => ("On battery", None),
                        BatteryState::Unknown => ("Unknown", None),
                    };
                    content.append(&build_popover_header("BATTERY", pill_text, pill_class));

                    let metric_row = GtkBox::new(Orientation::Horizontal, 8);
                    let pct_label = Label::new(Some(&format!("{}%", info.percent)));
                    pct_label.add_css_class("system-popover-hero");
                    pct_label.set_halign(Align::Start);
                    metric_row.append(&pct_label);

                    let time = if info.state == BatteryState::Charging {
                        format_battery_time(info.time_to_full_secs).map(|t| format!("{t} to full"))
                    } else {
                        format_battery_time(info.time_to_empty_secs).map(|t| format!("{t} left"))
                    };
                    if let Some(time) = time {
                        let time_label = Label::new(Some(&time));
                        time_label.add_css_class("system-popover-muted");
                        time_label.set_hexpand(true);
                        time_label.set_halign(Align::End);
                        time_label.set_valign(Align::Center);
                        metric_row.append(&time_label);
                    }
                    content.append(&metric_row);

                    let frac = (info.percent.min(100) as f64) / 100.0;
                    content.append(&build_popover_meter(
                        frac,
                        battery_tone(info.percent, info.state),
                    ));

                    if info.health_percent.is_some() || info.cycles.is_some() {
                        let health = info
                            .health_percent
                            .map(|health| format!("Health {health}%"))
                            .unwrap_or_default();
                        let cycles = info
                            .cycles
                            .map(|cycles| format!("{cycles} cycles"))
                            .unwrap_or_default();
                        let label = Label::new(Some(
                            &[health, cycles]
                                .into_iter()
                                .filter(|part| !part.is_empty())
                                .collect::<Vec<_>>()
                                .join(" · "),
                        ));
                        label.add_css_class("system-popover-muted");
                        label.set_halign(Align::Start);
                        content.append(&label);
                    }
                }
                None => {
                    content.append(&build_popover_header("BATTERY", "Unavailable", None));
                    let label = Label::new(Some("No battery telemetry detected"));
                    label.add_css_class("system-popover-muted");
                    label.set_halign(Align::Start);
                    content.append(&label);
                }
            }
            show_battery(button, content);
        });

        let wifi_btn_click = wifi_btn.clone();
        let latest_wifi_for_popover = latest_wifi.clone();
        let show_wifi = show_popover.clone();
        wifi_btn_click.connect_clicked(move |button| {
            let info = latest_wifi_for_popover.borrow().clone();
            let content = GtkBox::new(Orientation::Vertical, 10);
            content.add_css_class("system-popover-content");
            content.set_size_request(236, -1);
            let (pill_text, pill_class, primary, strength, tone) = match info {
                Some(info) => {
                    let (state_text, pill_class) = match info.state {
                        WifiState::Connected => ("Connected", Some("system-popover-pill-mint")),
                        WifiState::Connecting => ("Connecting", Some("system-popover-pill-blue")),
                        WifiState::Disconnected => ("Offline", None),
                        WifiState::Limited => ("Limited", Some("system-popover-pill-amber")),
                        WifiState::NoInternet => {
                            ("No internet", Some("system-popover-pill-amber"))
                        }
                        WifiState::Off => ("Off", None),
                    };
                    let primary = info
                        .ssid
                        .clone()
                        .unwrap_or_else(|| "Wi-Fi".to_string());
                    let tone = match info.state {
                        WifiState::Connected => COLOR_STATUS_PLAYING,
                        _ => wifi_tone(info.state),
                    };
                    (state_text, pill_class, primary, info.strength, tone)
                }
                None => (
                    "Unavailable",
                    None,
                    "Wi-Fi unavailable".to_string(),
                    None,
                    COLOR_HUD_MUTED,
                ),
            };
            content.append(&build_popover_header("WI-FI", pill_text, pill_class));

            let net_row = GtkBox::new(Orientation::Horizontal, 8);
            let primary_label = Label::new(Some(&primary));
            primary_label.add_css_class("system-popover-line");
            primary_label.set_halign(Align::Start);
            primary_label.set_hexpand(true);
            primary_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            primary_label.set_max_width_chars(20);
            net_row.append(&primary_label);
            if let Some(pct) = strength {
                let sig_label = Label::new(Some(&format!("{pct}%")));
                sig_label.add_css_class("system-popover-muted");
                sig_label.set_halign(Align::End);
                net_row.append(&sig_label);
            }
            content.append(&net_row);

            if let Some(pct) = strength {
                content.append(&build_popover_meter((pct.min(100) as f64) / 100.0, tone));
            }

            let settings = Button::with_label("Open Network Settings");
            settings.add_css_class("notch-btn");
            settings.add_css_class("system-popover-action");
            settings.connect_clicked(|_| {
                let _ = std::process::Command::new("nm-connection-editor").spawn().or_else(|_| {
                    std::process::Command::new("cinnamon-settings")
                        .arg("network")
                        .spawn()
                });
            });
            content.append(&settings);
            show_wifi(button, content);
        });

        let bt_btn_click = bt_btn.clone();
        let latest_bt_for_popover = latest_bluetooth.clone();
        let show_bt = show_popover.clone();
        bt_btn_click.connect_clicked(move |button| {
            let info = latest_bt_for_popover.borrow().clone();
            let content = GtkBox::new(Orientation::Vertical, 10);
            content.add_css_class("system-popover-content");
            content.set_size_request(236, -1);
            match info {
                Some(info) => {
                    let count = info.connected_devices.len();
                    let pill_text = if !info.powered {
                        "Off".to_string()
                    } else if info.discovering {
                        "Discovering".to_string()
                    } else if count == 0 {
                        "On".to_string()
                    } else {
                        format!("{count} connected")
                    };
                    let pill_class = if info.powered && count > 0 {
                        Some("system-popover-pill-blue")
                    } else {
                        None
                    };
                    content.append(&build_popover_header("BLUETOOTH", &pill_text, pill_class));

                    if !info.powered {
                        let off_label = Label::new(Some("Bluetooth adapter is powered off"));
                        off_label.add_css_class("system-popover-muted");
                        off_label.set_halign(Align::Start);
                        content.append(&off_label);
                    } else if info.connected_devices.is_empty() {
                        let empty = Label::new(Some("No connected devices"));
                        empty.add_css_class("system-popover-muted");
                        empty.set_halign(Align::Start);
                        content.append(&empty);
                    } else {
                        let list = GtkBox::new(Orientation::Vertical, 6);
                        for dev in &info.connected_devices {
                            let row = GtkBox::new(Orientation::Horizontal, 8);
                            row.add_css_class("system-popover-row");
                            let dot = GtkBox::new(Orientation::Horizontal, 0);
                            dot.add_css_class("system-popover-dot");
                            dot.set_valign(Align::Center);
                            let dev_label = Label::new(Some(dev));
                            dev_label.add_css_class("system-popover-row-text");
                            dev_label.set_halign(Align::Start);
                            dev_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                            dev_label.set_max_width_chars(24);
                            row.append(&dot);
                            row.append(&dev_label);
                            list.append(&row);
                        }
                        content.append(&list);
                    }
                }
                None => {
                    content.append(&build_popover_header("BLUETOOTH", "Unavailable", None));
                    let label = Label::new(Some("Bluetooth unavailable"));
                    label.add_css_class("system-popover-muted");
                    label.set_halign(Align::Start);
                    content.append(&label);
                }
            }
            let bt_settings = Button::with_label("Open Bluetooth Settings");
            bt_settings.add_css_class("notch-btn");
            bt_settings.add_css_class("system-popover-action");
            bt_settings.connect_clicked(|_| {
                let _ = std::process::Command::new("cinnamon-settings")
                    .arg("bluetooth")
                    .spawn()
                    .or_else(|_| std::process::Command::new("blueman-manager").spawn());
            });
            content.append(&bt_settings);
            show_bt(button, content);
        });

        let x11_mon_for_tray = x11_mon.clone();
        for (index, button) in tray_strip.buttons.iter().enumerate() {
            let items = latest_tray_items.clone();
            let tx = tray_cmd_tx.clone();
            let x11_mon = x11_mon_for_tray.clone();
            let tray_strip_for_click = tray_strip.clone();
            button.connect_clicked(move |button| {
                let hide_bt = tray_strip_for_click.hide_bluetooth.get();
                let item = items
                    .borrow()
                    .iter()
                    .filter(|item| tray_item_visible(item, hide_bt))
                    .nth(index)
                    .cloned();
                if let Some(item) = item {
                    activate_tray_item(&tx, &item.key, button, x11_mon.as_ref().as_ref());
                }
            });

            let items_rc = latest_tray_items.clone();
            let tx_rc = tray_cmd_tx.clone();
            let x11_mon_rc = x11_mon_for_tray.clone();
            let btn_rc = button.clone();
            let tray_strip_for_rc = tray_strip.clone();
            let right_click = GestureClick::builder().button(3).build();
            right_click.connect_released(move |gesture, _, _, _| {
                gesture.set_state(gtk4::EventSequenceState::Claimed);
                let hide_bt = tray_strip_for_rc.hide_bluetooth.get();
                let item = items_rc
                    .borrow()
                    .iter()
                    .filter(|item| tray_item_visible(item, hide_bt))
                    .nth(index)
                    .cloned();
                if let Some(item) = item {
                    context_menu_tray_item(&tx_rc, &item.key, &btn_rc, x11_mon_rc.as_ref().as_ref());
                }
            });
            button.add_controller(right_click);
        }

        let overflow_click = tray_strip.overflow.clone();
        let items = latest_tray_items.clone();
        let tray_strip_for_popover = tray_strip.clone();
        let tx = tray_cmd_tx.clone();
        let x11_mon_for_overflow = x11_mon.clone();
        let show_overflow = show_popover.clone();
        let popovers_for_overflow = popovers.clone();
        let open_for_overflow = popover_open.clone();
        overflow_click.connect_clicked(move |button| {
            let content = GtkBox::new(Orientation::Vertical, 6);
            content.add_css_class("system-popover-content");
            let title = Label::new(Some("TRAY"));
            title.add_css_class("system-popover-title");
            content.append(&title);
            let snapshot = items.borrow().clone();
            let hide_bt = tray_strip_for_popover.hide_bluetooth.get();
            for item in snapshot.iter().filter(|item| tray_item_visible(item, hide_bt)) {
                let row = Button::new();
                row.add_css_class("tray-overflow-row");
                let row_box = GtkBox::new(Orientation::Horizontal, 8);
                row_box.append(&tray_icon_widget(item, &tray_strip_for_popover));
                let label = Label::new(Some(&item.title));
                label.set_halign(Align::Start);
                label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                label.set_max_width_chars(22);
                row_box.append(&label);
                row.set_child(Some(&row_box));
                let key = item.key.clone();
                let tx = tx.clone();
                let mon = x11_mon_for_overflow.clone();
                let popovers = popovers_for_overflow.clone();
                let open = open_for_overflow.clone();
                row.connect_clicked(move |row| {
                    activate_tray_item(&tx, &key, row, mon.as_ref().as_ref());
                    popdown_all(&popovers, &open);
                });
                content.append(&row);
            }
            show_overflow(button, content);
        });
    }

    // Hover anticipation + expand/collapse (respects click-to-pin)
    let motion = EventControllerMotion::new();
    {
        let shell = shell.clone();
        let hover_timer = hover_timer.clone();
        let hover_expand = hover_expand.clone();
        let set_expanded = set_expanded.clone();
        motion.connect_enter(move |_, _, _| {
            let enter_t0 = perf::now();
            perf::log("hover_enter");
            shell.add_css_class("notch-shell-hover");
            cancel_timer(&hover_timer);
            if !hover_expand.get() {
                return;
            }
            let set_expanded = set_expanded.clone();
            let timer_ref = hover_timer.clone();
            let id = glib::timeout_add_local_once(Duration::from_millis(220), move || {
                timer_ref.borrow_mut().take();
                if let Some(t0) = enter_t0 {
                    perf::log(&format!(
                        "hover_expand_trigger: {:.1}ms after hover_enter",
                        perf::ms(t0.elapsed())
                    ));
                }
                set_expanded(true);
            });
            *hover_timer.borrow_mut() = Some(id);
        });
    }
    {
        let shell = shell.clone();
        let hover_timer = hover_timer.clone();
        let is_pinned = is_pinned.clone();
        let set_expanded = set_expanded.clone();
        let popover_open = popover_open.clone();
        motion.connect_leave(move |_| {
            shell.remove_css_class("notch-shell-hover");
            cancel_timer(&hover_timer);
            if is_pinned.get() || popover_open.get() {
                return;
            }
            let set_expanded = set_expanded.clone();
            let is_pinned = is_pinned.clone();
            let popover_open = popover_open.clone();
            let timer_ref = hover_timer.clone();
            let id = glib::timeout_add_local_once(Duration::from_millis(420), move || {
                timer_ref.borrow_mut().take();
                if !is_pinned.get() && !popover_open.get() {
                    set_expanded(false);
                }
            });
            *hover_timer.borrow_mut() = Some(id);
        });
    }
    shell.add_controller(motion);

    // Dropzone: drag files onto the pill or HUD to hold on the Shelf
    let drop_target = DropTarget::builder()
        .actions(gdk::DragAction::COPY)
        .build();
    drop_target.set_types(&[
        gdk::FileList::static_type(),
        gio::File::static_type(),
        glib::Type::STRING,
    ]);
    {
        let shell_enter = shell.clone();
        let hover_timer = hover_timer.clone();
        let set_expanded = set_expanded.clone();
        let set_bottom_tab = set_bottom_tab.clone();
        drop_target.connect_enter(move |_, _, _| {
            set_css_class_if(&shell_enter, "notch-shell-drop", true);
            cancel_timer(&hover_timer);
            set_expanded(true);
            set_bottom_tab(true);
            gdk::DragAction::COPY
        });
    }
    {
        let shell_leave = shell.clone();
        drop_target.connect_leave(move |_| {
            set_css_class_if(&shell_leave, "notch-shell-drop", false);
        });
    }
    {
        let shell_drop = shell.clone();
        let shelf_store = shelf_store.clone();
        let sync_shelf_ui = sync_shelf_ui.clone();
        let set_bottom_tab = set_bottom_tab.clone();
        let clip_status = clip_status.clone();
        let clip_status_timer = clip_status_timer.clone();
        drop_target.connect_drop(move |_, value, _, _| {
            set_css_class_if(&shell_drop, "notch-shell-drop", false);
            let mut paths = Vec::new();
            if let Ok(file_list) = value.get::<gdk::FileList>() {
                paths.extend(file_list.files().into_iter().filter_map(|f| f.path()));
            } else if let Ok(file) = value.get::<gio::File>() {
                if let Some(path) = file.path() {
                    paths.push(path);
                }
            } else if let Ok(raw) = value.get::<String>() {
                paths.extend(parse_uri_list(&raw));
            }
            if paths.is_empty() {
                return false;
            }
            let added = shelf_store.borrow_mut().add_paths(paths);
            if added == 0 {
                return false;
            }
            set_bottom_tab(true);
            sync_shelf_ui();
            set_text_if_changed(&clip_status, "Held!");
            cancel_timer(&clip_status_timer);
            let status_ref = clip_status.clone();
            let timer_ref = clip_status_timer.clone();
            let id = glib::timeout_add_local_once(Duration::from_millis(1200), move || {
                timer_ref.borrow_mut().take();
                status_ref.set_text("");
            });
            *clip_status_timer.borrow_mut() = Some(id);
            true
        });
    }
    shell.add_controller(drop_target);

    // Click on collapsed pill expands & pins; expanded whitespace does nothing
    let click = GestureClick::new();
    {
        let hover_timer = hover_timer.clone();
        let clip_collapse_timer = clip_collapse_timer.clone();
        let is_expanded = is_expanded.clone();
        let is_pinned = is_pinned.clone();
        let set_expanded = set_expanded.clone();
        let focus_notch = focus_notch.clone();
        let popovers = popovers.clone();
        let popover_open = popover_open.clone();
        click.connect_released(move |_, _, _, _| {
            if popover_open.get() {
                popdown_all(&popovers, &popover_open);
                return;
            }
            if is_expanded.get() {
                return;
            }
            let t0 = perf::now();
            cancel_timer(&hover_timer);
            cancel_timer(&clip_collapse_timer);
            is_pinned.set(true);
            set_expanded(true);
            focus_notch();
            if let Some(t0) = t0 {
                perf::log(&format!(
                    "pill_click (expand+pin): handler={:.2}ms",
                    perf::ms(t0.elapsed())
                ));
            }
        });
    }
    shell.add_controller(click);

    // Top Bar Pin button toggles pinned state
    {
        let shell = shell.clone();
        let pin_btn_click = pin_btn.clone();
        let pin_icon = pin_icon.clone();
        let pin_icon_state = pin_icon_state.clone();
        let is_expanded = is_expanded.clone();
        let is_pinned = is_pinned.clone();
        let hover_timer = hover_timer.clone();
        let focus_notch = focus_notch.clone();
        pin_btn.connect_clicked(move |_| {
            cancel_timer(&hover_timer);
            let next_pinned = !is_pinned.get();
            is_pinned.set(next_pinned);
            sync_pin_cue(
                &shell,
                &pin_btn_click,
                &pin_icon,
                &pin_icon_state,
                is_expanded.get(),
                next_pinned,
            );
            if next_pinned {
                focus_notch();
            }
        });
    }

    // Keyboard-first HUD shortcuts when expanded
    let key = EventControllerKey::new();
    key.set_propagation_phase(gtk4::PropagationPhase::Capture);
    {
        let window_ref = window.clone();
        let is_expanded = is_expanded.clone();
        let hover_timer = hover_timer.clone();
        let set_expanded = set_expanded.clone();
        let clip_history = clip_history.clone();
        let clip_rows = clip_rows.clone();
        let clipboard = clipboard.clone();
        let clip_status = clip_status.clone();
        let clip_status_timer = clip_status_timer.clone();
        let clip_row_flash_timer = clip_row_flash_timer.clone();
        let clip_collapse_timer = clip_collapse_timer.clone();
        let media_state = media_state.clone();
        let media_cmd_tx = media_cmd_tx.clone();
        let timer_state = timer_state.clone();
        let sync_status_ui = sync_status_ui.clone();
        let popovers = popovers.clone();
        let popover_open = popover_open.clone();
        key.connect_key_pressed(move |_, keyval, _, state| {
            if !is_expanded.get() {
                return glib::Propagation::Proceed;
            }
            if keyval == gdk::Key::Escape {
                match handle_escape_action(popover_open.get()) {
                    EscAction::ClosePopover => popdown_all(&popovers, &popover_open),
                    EscAction::CollapseOrUnpin => {
                        cancel_timer(&hover_timer);
                        cancel_timer(&clip_collapse_timer);
                        set_expanded(false);
                    }
                }
                return glib::Propagation::Stop;
            }
            let has_nav_mod = state.intersects(
                gdk::ModifierType::CONTROL_MASK
                    | gdk::ModifierType::ALT_MASK
                    | gdk::ModifierType::SUPER_MASK,
            );
            if !has_nav_mod {
                if let Some(idx) = key_to_clipboard_index(keyval) {
                    let item = clip_history.borrow().items().get(idx).cloned();
                    if let Some(item) = item {
                        clipboard.set_text(&item.text);
                        flash_copied(&clip_status, &clip_status_timer);
                        let matched_row = clip_rows
                            .borrow()
                            .iter()
                            .find(|e| !e.removing && e.text == item.text)
                            .map(|e| e.row.clone());
                        if let Some(row) = matched_row {
                            flash_clip_row(&row, &clip_rows, &clip_row_flash_timer);
                        }
                        cancel_timer(&hover_timer);
                        cancel_timer(&clip_collapse_timer);
                        let set_expanded = set_expanded.clone();
                        let collapse_timer_ref = clip_collapse_timer.clone();
                        let id = glib::timeout_add_local_once(
                            Duration::from_millis(180),
                            move || {
                                collapse_timer_ref.borrow_mut().take();
                                set_expanded(false);
                            },
                        );
                        *clip_collapse_timer.borrow_mut() = Some(id);
                        return glib::Propagation::Stop;
                    }
                }
                if keyval == gdk::Key::space && !state.contains(gdk::ModifierType::SHIFT_MASK) {
                    if gtk4::prelude::GtkWindowExt::focus(&window_ref)
                        .is_some_and(|w| w.is::<Button>())
                    {
                        return glib::Propagation::Proceed;
                    }
                    let bus_name = media_state
                        .borrow()
                        .as_ref()
                        .map(|info| info.bus_name.clone());
                    if let Some(bus_name) = bus_name {
                        let _ = media_cmd_tx
                            .send(MediaRequest::new(MediaCommand::PlayPause(bus_name)));
                    } else {
                        timer_state.borrow_mut().toggle_start_pause();
                        sync_status_ui();
                    }
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        });
    }
    window.add_controller(key);

    // Set _NET_WM_WINDOW_TYPE_DOCK before mapping so Muffin never smart-places or lowers it
    {
        let xid_cell = xid_cell.clone();
        let monitor_pref = monitor_pref.clone();
        window.connect_realize(move |win| {
            if let Some(surface) = win.surface() {
                if let Ok(x11_surface) = surface.downcast::<X11Surface>() {
                    let xid = x11_surface.xid() as u32;
                    xid_cell.set(Some(xid));
                    let mon = resolve_monitor_rect(win, monitor_pref.borrow().as_deref());
                    x11::prepare_dock_window(xid, WINDOW_WIDTH, mon);
                }
            }
        });
    }

    // Configure X11 hints & top-center positioning once mapped
    {
        let xid_cell = xid_cell.clone();
        let collapsed_width = collapsed_width.clone();
        let is_expanded = is_expanded.clone();
        let monitor_pref = monitor_pref.clone();
        window.connect_map(move |win| {
            update_input_region(win, is_expanded.get(), collapsed_width.get());
            if let Some(surface) = win.surface() {
                if let Ok(x11_surface) = surface.downcast::<X11Surface>() {
                    let xid = x11_surface.xid() as u32;
                    xid_cell.set(Some(xid));
                    let mon = resolve_monitor_rect(win, monitor_pref.borrow().as_deref());
                    x11::configure_notch_window(xid, WINDOW_WIDTH, WINDOW_HEIGHT, mon);

                    for delay_ms in [80_u64, 250] {
                        let win_weak = win.downgrade();
                        let collapsed_width = collapsed_width.clone();
                        let is_expanded = is_expanded.clone();
                        let monitor_pref = monitor_pref.clone();
                        glib::timeout_add_local_once(Duration::from_millis(delay_ms), move || {
                            if let Some(win) = win_weak.upgrade() {
                                let mon = resolve_monitor_rect(&win, monitor_pref.borrow().as_deref());
                                x11::configure_notch_window(xid, WINDOW_WIDTH, WINDOW_HEIGHT, mon);
                                update_input_region(&win, is_expanded.get(), collapsed_width.get());
                            }
                        });
                    }
                }
            }
        });
    }

    // 1-second tick: updates clock only on minute change, and timer only when running
    {
        let app = app.clone();
        let clock_label = clock_label.clone();
        let timer_state = timer_state.clone();
        let sync_status_ui = sync_status_ui.clone();
        let last_clock = RefCell::new(Local::now().format("%H:%M").to_string());
        glib::timeout_add_local(Duration::from_secs(1), move || {
            let now_str = Local::now().format("%H:%M").to_string();
            if *last_clock.borrow() != now_str {
                *last_clock.borrow_mut() = now_str.clone();
                clock_label.set_text(&now_str);
            }
            let (was_running, finished_mode, auto_started, next_minutes) = {
                let st = timer_state.borrow();
                (
                    st.status == TimerStatus::Running,
                    st.mode,
                    st.auto_transition,
                    st.next_phase_minutes(),
                )
            };
            if was_running {
                let finished_now = timer_state.borrow_mut().tick();
                sync_status_ui();
                if finished_now {
                    send_timer_notification(&app, finished_mode, auto_started, next_minutes);
                }
            }
            glib::ControlFlow::Continue
        });
    }

    // Fullscreen auto-hide check every 500ms using a persistent X11 connection (Flow G)
    {
        let window = window.clone();
        let stage_fixed = stage_fixed.clone();
        let shell_slot = shell_slot.clone();
        let xid_cell = xid_cell.clone();
        let manually_hidden = manually_hidden.clone();
        let fs_hidden = fs_hidden.clone();
        let fs_slide_t = fs_slide_t.clone();
        let set_expanded = set_expanded.clone();
        let collapsed_width = collapsed_width.clone();
        let ensure_eq_phase_running = ensure_eq_phase_running.clone();
        let ensure_fs_anim = ensure_fs_anim.clone();
        let fs_mon = x11_mon.clone();
        let monitor_pref = monitor_pref.clone();
        glib::timeout_add_local(Duration::from_millis(500), move || {
            if manually_hidden.get() {
                return glib::ControlFlow::Continue;
            }
            if let (Some(xid), Some(ref mon)) = (xid_cell.get(), fs_mon.as_ref()) {
                let fs_t0 = perf::now();
                let mon_rect = resolve_monitor_rect(&window, monitor_pref.borrow().as_deref());
                let fullscreen = mon.is_active_window_fullscreen(xid, Some(mon_rect));
                if fullscreen && !fs_hidden.get() {
                    fs_hidden.set(true);
                    set_expanded(false);
                    clear_input_region(&window);
                    ensure_fs_anim();
                } else if !fullscreen && fs_hidden.get() {
                    fs_hidden.set(false);
                    let was_hidden = !window.is_visible();
                    if was_hidden {
                        let (y, op) = fullscreen_slide_geometry(fs_slide_t.get());
                        stage_fixed.move_(&shell_slot, 0.0, y);
                        shell_slot.set_opacity(op);
                        window.set_visible(true);
                        x11::configure_notch_window(xid, WINDOW_WIDTH, WINDOW_HEIGHT, mon_rect);
                    }
                    update_input_region(&window, false, collapsed_width.get());
                    ensure_eq_phase_running();
                    ensure_fs_anim();
                } else if !fullscreen && window.is_visible() {
                    mon.ensure_top_center(xid, WINDOW_WIDTH, WINDOW_HEIGHT, mon_rect);
                }
                if let Some(t0) = fs_t0 {
                    let ms = perf::ms(t0.elapsed());
                    if ms >= 1.5 {
                        perf::log(&format!("x11 fullscreen_poll (main thread): {ms:.2}ms"));
                    }
                }
            }
            glib::ControlFlow::Continue
        });
    }

    // Listen to tray commands
    {
        let app = app.clone();
        let window = window.clone();
        let stage_fixed = stage_fixed.clone();
        let shell_slot = shell_slot.clone();
        let xid_cell = xid_cell.clone();
        let monitor_pref = monitor_pref.clone();
        let manually_hidden = manually_hidden.clone();
        let fs_hidden = fs_hidden.clone();
        let fs_slide_t = fs_slide_t.clone();
        let set_expanded = set_expanded.clone();
        let clip_history = clip_history.clone();
        let last_cleared = last_cleared.clone();
        let undo_timer = undo_timer.clone();
        let clip_clear_btn = clip_clear_btn.clone();
        let sync_clipboard_ui = sync_clipboard_ui.clone();
        let hover_expand = hover_expand.clone();
        let hover_expand_flag = hover_expand_flag.clone();
        let refresh_tray = refresh_tray.clone();
        let autostart_flag = autostart_flag.clone();
        let save_app_state = save_app_state.clone();
        let collapsed_width = collapsed_width.clone();
        let ensure_eq_phase_running = ensure_eq_phase_running.clone();
        glib::spawn_future_local(async move {
            while let Ok(cmd) = tray_rx.recv().await {
                match cmd {
                    TrayCommand::ToggleVisible => {
                        let next_hidden = !manually_hidden.get();
                        manually_hidden.set(next_hidden);
                        if next_hidden {
                            set_expanded(false);
                            clear_input_region(&window);
                            window.set_visible(false);
                        } else {
                            fs_hidden.set(false);
                            fs_slide_t.set(1.0);
                            stage_fixed.move_(&shell_slot, 0.0, TOP_GAP as f64);
                            shell_slot.set_opacity(1.0);
                            window.set_visible(true);
                            if let Some(xid) = xid_cell.get() {
                                let mon = resolve_monitor_rect(&window, monitor_pref.borrow().as_deref());
                                x11::configure_notch_window(
                                    xid,
                                    WINDOW_WIDTH,
                                    WINDOW_HEIGHT,
                                    mon,
                                );
                            }
                            update_input_region(&window, false, collapsed_width.get());
                            ensure_eq_phase_running();
                        }
                    }
                    TrayCommand::ToggleHoverExpand => {
                        let next = !hover_expand.get();
                        hover_expand.set(next);
                        hover_expand_flag.store(next, Ordering::Relaxed);
                        refresh_tray();
                        save_app_state();
                    }
                    TrayCommand::ToggleAutostart => {
                        let enabled = crate::state::toggle_autostart();
                        autostart_flag.store(enabled, Ordering::Relaxed);
                        refresh_tray();
                    }
                    TrayCommand::CycleMonitor => {
                        if let Some(display) = gdk::Display::default() {
                            let monitors = display.monitors();
                            let n = monitors.n_items();
                            if n > 0 {
                                let cur_pref = monitor_pref.borrow().clone();
                                let conns: Vec<Option<String>> = (0..n)
                                    .map(|i| {
                                        monitors
                                            .item(i)
                                            .and_then(|o| o.downcast::<gdk::Monitor>().ok())
                                            .and_then(|m| m.connector().map(|c| c.to_string()))
                                    })
                                    .collect();
                                let conn_refs: Vec<Option<&str>> =
                                    conns.iter().map(|c| c.as_deref()).collect();
                                let cur_idx = cur_pref
                                    .as_deref()
                                    .and_then(|pref| match_monitor_index(&conn_refs, pref))
                                    .unwrap_or(0);
                                let next_idx = (cur_idx + 1) % (n as usize);
                                let next_pref = conns[next_idx]
                                    .clone()
                                    .unwrap_or_else(|| next_idx.to_string());
                                *monitor_pref.borrow_mut() = Some(next_pref);
                                save_app_state();
                                if let Some(xid) = xid_cell.get() {
                                    let mon = resolve_monitor_rect(
                                        &window,
                                        monitor_pref.borrow().as_deref(),
                                    );
                                    x11::configure_notch_window(
                                        xid,
                                        WINDOW_WIDTH,
                                        WINDOW_HEIGHT,
                                        mon,
                                    );
                                }
                            }
                        }
                    }
                    TrayCommand::ClearClipboard => {
                        let _ = take_clipboard_undo(&last_cleared, &undo_timer, &clip_clear_btn);
                        clip_history.borrow_mut().clear_unpinned();
                        sync_clipboard_ui();
                    }
                    TrayCommand::Quit => {
                        app.quit();
                        break;
                    }
                }
            }
        });
    }

    // Global X11 shortcut (Super+N, fallback Ctrl+Alt+N) toggles & pins Notch
    let hotkey_rx = x11::spawn_global_hotkey_listener(hotkey_ok_flag, refresh_tray);
    {
        let window = window.clone();
        let stage_fixed = stage_fixed.clone();
        let shell_slot = shell_slot.clone();
        let xid_cell = xid_cell.clone();
        let monitor_pref = monitor_pref.clone();
        let manually_hidden = manually_hidden.clone();
        let fs_hidden = fs_hidden.clone();
        let fs_slide_t = fs_slide_t.clone();
        let is_expanded = is_expanded.clone();
        let is_pinned = is_pinned.clone();
        let hover_timer = hover_timer.clone();
        let clip_collapse_timer = clip_collapse_timer.clone();
        let set_expanded = set_expanded.clone();
        let pending_focus = pending_focus.clone();
        let focus_notch = focus_notch.clone();
        let ensure_eq_phase_running = ensure_eq_phase_running.clone();
        glib::spawn_future_local(async move {
            while hotkey_rx.recv().await.is_ok() {
                if !manually_hidden.get() && (!window.is_visible() || fs_hidden.get()) {
                    continue;
                }
                cancel_timer(&hover_timer);
                cancel_timer(&clip_collapse_timer);
                if manually_hidden.get() {
                    manually_hidden.set(false);
                    fs_hidden.set(false);
                    fs_slide_t.set(1.0);
                    stage_fixed.move_(&shell_slot, 0.0, TOP_GAP as f64);
                    shell_slot.set_opacity(1.0);
                    window.set_visible(true);
                    if let Some(xid) = xid_cell.get() {
                        let mon = resolve_monitor_rect(&window, monitor_pref.borrow().as_deref());
                        x11::configure_notch_window(xid, WINDOW_WIDTH, WINDOW_HEIGHT, mon);
                    }
                    ensure_eq_phase_running();
                    is_pinned.set(true);
                    pending_focus.set(true);
                    set_expanded(true);
                    focus_notch();
                } else if !is_expanded.get() {
                    is_pinned.set(true);
                    pending_focus.set(true);
                    set_expanded(true);
                    focus_notch();
                } else {
                    set_expanded(false);
                }
            }
        });
    }

    window.present();
}

/// Linearly interpolates between two normalized RGB colors (`t` clamped to `0.0..=1.0`).
fn lerp_rgb(a: (f64, f64, f64), b: (f64, f64, f64), t: f64) -> (f64, f64, f64) {
    let t = t.clamp(0.0, 1.0);
    (
        a.0 + (b.0 - a.0) * t,
        a.1 + (b.1 - a.1) * t,
        a.2 + (b.2 - a.2) * t,
    )
}

/// Center X of the persistent thumb inside the `38×18` toggle switch.
fn capslock_switch_thumb_x(t: f64) -> f64 {
    9.0 + 20.0 * t.clamp(0.0, 1.0)
}

fn draw_capslock_keycap(cr: &gtk4::cairo::Context, t: f64, color: (f64, f64, f64)) {
    let t = t.clamp(0.0, 1.0);
    let (r, g, b) = color;
    cr.set_source_rgba(r, g, b, 0.06 + 0.14 * t);
    cairo_rounded_rect(cr, 0.5, 0.5, 17.0, 17.0, 4.5);
    let _ = cr.fill();

    cr.set_line_width(1.1);
    cr.set_source_rgba(r, g, b, 0.28 + 0.52 * t);
    cairo_rounded_rect(cr, 0.5, 0.5, 17.0, 17.0, 4.5);
    let _ = cr.stroke();

    // Upward arrow glyph (`⇪`) + bottom lock bar
    let (ar, ag, ab) = lerp_rgb(COLOR_HUD_MUTED, COLOR_CAPS_TEXT, t);

    cr.new_path();
    cr.move_to(9.0, 3.6);
    cr.line_to(13.2, 8.0);
    cr.line_to(10.8, 8.0);
    cr.line_to(10.8, 10.9);
    cr.line_to(7.2, 10.9);
    cr.line_to(7.2, 8.0);
    cr.line_to(4.8, 8.0);
    cr.close_path();

    if t > 0.01 {
        cr.set_source_rgba(ar, ag, ab, 0.92 * t);
        let _ = cr.fill_preserve();
    }
    cr.set_line_width(1.15);
    cr.set_source_rgba(ar, ag, ab, 0.85 + 0.15 * t);
    let _ = cr.stroke();

    cr.set_source_rgba(ar, ag, ab, 0.65 + 0.35 * t);
    cairo_rounded_rect(cr, 6.7, 12.6, 4.6, 1.8, 0.9);
    let _ = cr.fill();
}

fn draw_mic_keycap(cr: &gtk4::cairo::Context, t: f64) {
    let t = t.clamp(0.0, 1.0);
    let (r, g, b) = lerp_rgb(COLOR_STATUS_FINISHED, COLOR_STATUS_PLAYING, t);
    cr.set_source_rgba(r, g, b, 0.18);
    cairo_rounded_rect(cr, 0.5, 0.5, 17.0, 17.0, 4.5);
    let _ = cr.fill();

    cr.set_line_width(1.1);
    cr.set_source_rgba(r, g, b, 0.55);
    cairo_rounded_rect(cr, 0.5, 0.5, 17.0, 17.0, 4.5);
    let _ = cr.stroke();

    let (ir, ig, ib) = lerp_rgb(COLOR_MIC_MUTED_TEXT, COLOR_MIC_LIVE_TEXT, t);
    cr.set_source_rgba(ir, ig, ib, 0.96);
    cairo_rounded_rect(cr, 7.0, 3.2, 4.0, 6.8, 2.0);
    let _ = cr.fill();

    cr.set_line_width(1.2);
    cr.new_path();
    cr.arc(9.0, 8.2, 3.8, 0.0, PI);
    let _ = cr.stroke();

    cr.new_path();
    cr.move_to(9.0, 12.0);
    cr.line_to(9.0, 14.3);
    cr.move_to(6.8, 14.3);
    cr.line_to(11.2, 14.3);
    let _ = cr.stroke();

    if t < 0.98 {
        let slash_alpha = 0.95 * (1.0 - t);
        cr.set_line_width(1.6);
        cr.set_source_rgba(
            COLOR_MIC_MUTED_TEXT.0,
            COLOR_MIC_MUTED_TEXT.1,
            COLOR_MIC_MUTED_TEXT.2,
            slash_alpha,
        );
        cr.new_path();
        cr.move_to(4.2, 13.6);
        cr.line_to(13.8, 4.0);
        let _ = cr.stroke();
    }
}

fn draw_toggle_switch(cr: &gtk4::cairo::Context, kind: HudToggleKind, t: f64) {
    let t = t.clamp(0.0, 1.0);
    let (tr, tg, tb, fill_a, stroke_a, thumb_col) = match kind {
        HudToggleKind::CapsLock => {
            let (r, g, b) = lerp_rgb((1.0, 1.0, 1.0), COLOR_STATUS_PAUSED, t);
            let thumb = lerp_rgb(COLOR_HUD_MUTED, COLOR_CAPS_TEXT, t);
            (r, g, b, 0.08 + 0.17 * t, 0.18 + 0.42 * t, thumb)
        }
        HudToggleKind::MicMute => {
            let (r, g, b) = lerp_rgb(COLOR_STATUS_FINISHED, COLOR_STATUS_PLAYING, t);
            let thumb = lerp_rgb(COLOR_STATUS_FINISHED, COLOR_MIC_LIVE_TEXT, t);
            (r, g, b, 0.24, 0.60, thumb)
        }
    };

    cr.set_source_rgba(tr, tg, tb, fill_a);
    cairo_rounded_rect(cr, 0.5, 0.5, 37.0, 17.0, 8.5);
    let _ = cr.fill();

    cr.set_line_width(1.0);
    cr.set_source_rgba(tr, tg, tb, stroke_a);
    cairo_rounded_rect(cr, 0.5, 0.5, 37.0, 17.0, 8.5);
    let _ = cr.stroke();

    // Persistent thumb glides cx: 9.0 (OFF/MUTED left) <-> 29.0 (ON/LIVE right)
    let cx = capslock_switch_thumb_x(t);
    cr.set_source_rgba(thumb_col.0, thumb_col.1, thumb_col.2, 0.96);
    cr.arc(cx, 9.0, 6.0, 0.0, 2.0 * PI);
    let _ = cr.fill();
}

fn draw_hud_bar_icon(cr: &gtk4::cairo::Context, icon: HudBarIcon, color: (f64, f64, f64)) {
    let (r, g, b) = color;
    cr.set_line_cap(gtk4::cairo::LineCap::Round);
    cr.set_line_join(gtk4::cairo::LineJoin::Round);

    match icon {
        HudBarIcon::Volume { waves, muted } => {
            cr.new_path();
            cr.move_to(2.2, 6.8);
            cr.line_to(5.0, 6.8);
            cr.line_to(8.8, 3.6);
            cr.line_to(8.8, 14.4);
            cr.line_to(5.0, 11.2);
            cr.line_to(2.2, 11.2);
            cr.close_path();
            cr.set_source_rgba(r, g, b, 0.96);
            let _ = cr.fill_preserve();
            cr.set_line_width(1.1);
            let _ = cr.stroke();

            if muted || waves == 0 {
                cr.set_line_width(1.4);
                cr.set_source_rgba(r, g, b, 0.94);
                cr.new_path();
                cr.move_to(11.5, 6.2);
                cr.line_to(16.2, 11.8);
                cr.move_to(16.2, 6.2);
                cr.line_to(11.5, 11.8);
                let _ = cr.stroke();
            } else {
                const WAVES: [[(f64, f64); 4]; 3] = [
                    [(11.2, 7.0), (12.0, 8.0), (12.0, 10.0), (11.2, 11.0)],
                    [(13.0, 5.4), (14.3, 7.2), (14.3, 10.8), (13.0, 12.6)],
                    [(14.7, 3.8), (16.5, 6.4), (16.5, 11.6), (14.7, 14.2)],
                ];
                cr.set_line_width(1.3);
                cr.set_source_rgba(r, g, b, 0.95);
                for &[p0, c1, c2, p1] in WAVES.iter().take(waves.min(3) as usize) {
                    cr.new_path();
                    cr.move_to(p0.0, p0.1);
                    cr.curve_to(c1.0, c1.1, c2.0, c2.1, p1.0, p1.1);
                    let _ = cr.stroke();
                }
            }
        }
        HudBarIcon::Brightness => {
            cr.set_source_rgba(r, g, b, 0.96);
            cr.new_path();
            cr.arc(9.0, 9.0, 3.4, 0.0, 2.0 * PI);
            let _ = cr.fill();

            const RAYS: [((f64, f64), (f64, f64)); 8] = [
                ((9.0, 1.6), (9.0, 3.5)),
                ((9.0, 14.5), (9.0, 16.4)),
                ((1.6, 9.0), (3.5, 9.0)),
                ((14.5, 9.0), (16.4, 9.0)),
                ((3.8, 3.8), (5.1, 5.1)),
                ((14.2, 3.8), (12.9, 5.1)),
                ((3.8, 14.2), (5.1, 12.9)),
                ((14.2, 14.2), (12.9, 12.9)),
            ];
            cr.set_line_width(1.3);
            for &(p0, p1) in &RAYS {
                cr.new_path();
                cr.move_to(p0.0, p0.1);
                cr.line_to(p1.0, p1.1);
                let _ = cr.stroke();
            }
        }
        HudBarIcon::Battery { percent } => {
            cr.set_line_width(1.1);
            cr.set_source_rgba(r, g, b, 0.95);
            cairo_rounded_rect(cr, 2.5, 4.5, 13.0, 9.0, 2.0);
            let _ = cr.stroke();
            let pct = percent.min(100) as f64 / 100.0;
            if pct > 0.0 {
                cr.set_source_rgba(r, g, b, 1.0);
                cairo_rounded_rect(cr, 4.5, 6.5, (9.0 * pct).max(1.0), 5.0, 1.0);
                let _ = cr.fill();
            }
            cr.set_source_rgba(r, g, b, 0.95);
            cairo_rounded_rect(cr, 15.5, 7.0, 2.0, 4.0, 1.0);
            let _ = cr.fill();
        }
        HudBarIcon::Wifi { state } => {
            let alpha = match state {
                WifiState::Connected | WifiState::Limited | WifiState::NoInternet => 1.0,
                WifiState::Connecting => 0.55,
                WifiState::Disconnected => 0.18,
                WifiState::Off => 0.35,
            };
            cr.set_line_width(1.3);
            cr.set_source_rgba(r, g, b, alpha);
            for radius in [3.0_f64, 5.5, 8.0] {
                cr.arc(9.0, 14.0, radius, -2.45, -0.69);
                let _ = cr.stroke();
            }
            if matches!(state, WifiState::Limited | WifiState::NoInternet) {
                cr.set_source_rgba(0.961, 0.620, 0.043, 1.0);
                cr.arc(9.0, 14.0, 1.5, 0.0, 2.0 * PI);
                let _ = cr.fill();
            }
            if state == WifiState::Off {
                cr.set_source_rgba(0.612, 0.639, 0.686, 1.0);
                cr.move_to(3.0, 4.0);
                cr.line_to(15.0, 15.0);
                let _ = cr.stroke();
            }
        }
    }
}

fn build_hud_strip(
    mode: &Rc<Cell<HudMode>>,
    bar_icon: &Rc<Cell<HudBarIcon>>,
    progress: &Rc<Cell<f64>>,
    color: &Rc<Cell<(f64, f64, f64)>>,
) -> (
    GtkBox,
    DrawingArea,
    DrawingArea,
    Label,
    DrawingArea,
    DrawingArea,
    Label,
) {
    let row = GtkBox::new(Orientation::Horizontal, 8);
    row.set_hexpand(true);
    row.set_valign(Align::Center);
    row.set_visible(false);

    let icon = DrawingArea::builder()
        .content_width(18)
        .content_height(18)
        .valign(Align::Center)
        .build();
    {
        let bar_icon = bar_icon.clone();
        let color = color.clone();
        icon.set_draw_func(move |_, cr, _, _| {
            draw_hud_bar_icon(cr, bar_icon.get(), color.get());
        });
    }

    let caps_area = DrawingArea::builder()
        .content_width(18)
        .content_height(18)
        .valign(Align::Center)
        .build();
    caps_area.set_visible(false);
    {
        let mode = mode.clone();
        let progress = progress.clone();
        let color = color.clone();
        caps_area.set_draw_func(move |_, cr, _, _| match mode.get() {
            HudMode::Toggle(HudToggleKind::MicMute) => draw_mic_keycap(cr, progress.get()),
            _ => draw_capslock_keycap(cr, progress.get(), color.get()),
        });
    }

    let caps_title = Label::new(Some("Caps Lock"));
    caps_title.add_css_class("pill-title");
    caps_title.set_halign(Align::Start);
    caps_title.set_hexpand(true);
    caps_title.set_visible(false);

    let bar_area = DrawingArea::builder()
        .content_height(6)
        .hexpand(true)
        .valign(Align::Center)
        .build();
    {
        let progress = progress.clone();
        let color = color.clone();
        bar_area.set_draw_func(move |_, cr, width, height| {
            let w = width as f64;
            let h = height as f64;
            let r = h / 2.0;
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.14);
            cairo_rounded_rect(cr, 0.0, 0.0, w, h, r);
            let _ = cr.fill();

            let fill_w = w * progress.get().clamp(0.0, 1.0);
            if fill_w > 0.01 {
                let (r_c, g_c, b_c) = color.get();
                cr.set_source_rgba(r_c, g_c, b_c, 0.95);
                cairo_rounded_rect(cr, 0.0, 0.0, fill_w, h, r);
                let _ = cr.fill();
            }
        });
    }

    let switch_area = DrawingArea::builder()
        .content_width(38)
        .content_height(18)
        .valign(Align::Center)
        .build();
    switch_area.set_visible(false);
    {
        let mode = mode.clone();
        let progress = progress.clone();
        switch_area.set_draw_func(move |_, cr, _, _| {
            let kind = match mode.get() {
                HudMode::Toggle(kind) => kind,
                HudMode::Bar => HudToggleKind::CapsLock,
            };
            draw_toggle_switch(cr, kind, progress.get());
        });
    }

    let pct_label = Label::new(Some("50%"));
    pct_label.add_css_class("hud-percent");
    pct_label.set_halign(Align::End);

    row.append(&icon);
    row.append(&caps_area);
    row.append(&caps_title);
    row.append(&bar_area);
    row.append(&switch_area);
    row.append(&pct_label);

    (
        row,
        icon,
        caps_area,
        caps_title,
        bar_area,
        switch_area,
        pct_label,
    )
}

fn build_status_morph_area(
    morph_t: &Rc<Cell<f64>>,
    phase: &Rc<Cell<f64>>,
    color: &Rc<Cell<(f64, f64, f64)>>,
) -> DrawingArea {
    let area = DrawingArea::builder()
        .content_width(16)
        .content_height(16)
        .valign(Align::Center)
        .build();

    let morph_t = morph_t.clone();
    let phase = phase.clone();
    let color = color.clone();
    area.set_draw_func(move |_, cr, _, _| {
        let (r, g, b) = color.get();
        let bars = status_morph_bars(morph_t.get(), phase.get());
        for bar in bars {
            if bar.alpha <= 0.001 {
                continue;
            }
            cr.set_source_rgba(r, g, b, bar.alpha);
            cairo_rounded_rect(cr, bar.x, bar.y, bar.w, bar.h, bar.r);
            let _ = cr.fill();
        }
    });

    area
}

struct MediaCardWidgets {
    card: GtkBox,
    scrim: GtkBox,
    empty_overlay: GtkBox,
    info_box: GtkBox,
    title: Label,
    artist: Label,
    art: Picture,
    player_btn: Button,
    player_label: Label,
    status_morph: DrawingArea,
    scrubber_box: GtkBox,
    scrubber_area: DrawingArea,
    pos_label: Label,
    len_label: Label,
    controls: GtkBox,
    prev_btn: Button,
    toggle_btn: Button,
    next_btn: Button,
}

fn draw_media_empty_emblem(cr: &gtk4::cairo::Context) {
    // Outer concentric vinyl/acoustic disc (44×44)
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.031);
    cr.new_path();
    cr.arc(22.0, 22.0, 21.5, 0.0, 2.0 * PI);
    let _ = cr.fill();

    cr.set_line_width(1.0);
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.122);
    cr.new_path();
    cr.arc(22.0, 22.0, 21.5, 0.0, 2.0 * PI);
    let _ = cr.stroke();

    // Inner acoustic ring (30×30)
    cr.set_source_rgba(0.580, 0.639, 0.722, 0.22);
    cr.new_path();
    cr.arc(22.0, 22.0, 15.0, 0.0, 2.0 * PI);
    let _ = cr.stroke();

    // 3 quiet slate #94A3B8 wave bars echoing Status Morph
    const BARS: [(f64, f64, f64, f64); 3] = [
        (16.0, 17.0, 10.0, 0.78),
        (20.75, 14.0, 16.0, 0.92),
        (25.5, 18.5, 7.0, 0.78),
    ];
    for &(x, y, h, alpha) in &BARS {
        cr.set_source_rgba(0.580, 0.639, 0.722, alpha);
        cairo_rounded_rect(cr, x, y, 2.5, h, 1.25);
        let _ = cr.fill();
    }
}

fn build_media_card(
    status_morph_t: &Rc<Cell<f64>>,
    eq_phase: &Rc<Cell<f64>>,
    media_status_color: &Rc<Cell<(f64, f64, f64)>>,
    media_display_progress: &Rc<Cell<f64>>,
    scrubber_hover_t: &Rc<Cell<f64>>,
) -> MediaCardWidgets {
    let card = GtkBox::new(Orientation::Vertical, 0);
    card.add_css_class("section-card");
    card.add_css_class("media-card-shell");
    card.set_overflow(Overflow::Hidden);

    let overlay = Overlay::new();
    overlay.set_hexpand(true);
    overlay.set_vexpand(true);

    // Layer 0: Full-bleed album art background (kept visible with opacity 0.0 when empty)
    let art_picture = Picture::builder()
        .content_fit(ContentFit::Cover)
        .hexpand(true)
        .vexpand(true)
        .can_shrink(true)
        .build();
    art_picture.set_opacity(0.0);
    overlay.set_child(Some(&art_picture));

    // Layer 1: Dark gradient scrim (opacity follows media_ui_opacity)
    let scrim = GtkBox::new(Orientation::Vertical, 0);
    scrim.add_css_class("media-bg-scrim");
    scrim.set_hexpand(true);
    scrim.set_vexpand(true);
    scrim.set_can_target(false);
    scrim.set_sensitive(false);
    scrim.set_opacity(0.0);
    overlay.add_overlay(&scrim);

    // Layer 2: Centered empty-state geometric emblem + copy (opacity = 1.0 - media_ui_opacity)
    let empty_overlay = GtkBox::new(Orientation::Vertical, 0);
    empty_overlay.add_css_class("media-empty-overlay");
    empty_overlay.set_hexpand(true);
    empty_overlay.set_vexpand(true);
    empty_overlay.set_can_target(false);
    empty_overlay.set_sensitive(false);
    empty_overlay.set_focusable(false);

    let empty_center = GtkBox::new(Orientation::Vertical, 8);
    empty_center.set_halign(Align::Center);
    empty_center.set_valign(Align::Center);
    empty_center.set_vexpand(true);

    let empty_emblem = DrawingArea::builder()
        .content_width(44)
        .content_height(44)
        .halign(Align::Center)
        .valign(Align::Center)
        .build();
    empty_emblem.set_draw_func(|_, cr, _, _| draw_media_empty_emblem(cr));

    let empty_copy = GtkBox::new(Orientation::Vertical, 3);
    empty_copy.set_halign(Align::Center);

    let empty_title = Label::new(Some("No active player"));
    empty_title.add_css_class("media-empty-title");
    empty_title.set_halign(Align::Center);
    empty_title.set_ellipsize(gtk4::pango::EllipsizeMode::End);

    let empty_subtitle = Label::new(Some("Waiting for player"));
    empty_subtitle.add_css_class("media-empty-subtitle");
    empty_subtitle.set_halign(Align::Center);
    empty_subtitle.set_ellipsize(gtk4::pango::EllipsizeMode::End);

    empty_copy.append(&empty_title);
    empty_copy.append(&empty_subtitle);
    empty_center.append(&empty_emblem);
    empty_center.append(&empty_copy);
    empty_overlay.append(&empty_center);
    overlay.add_overlay(&empty_overlay);

    // Layer 3: Foreground content (header_row stays opacity=1.0; active controls cross-morph)
    let fg = GtkBox::new(Orientation::Vertical, 6);
    fg.add_css_class("media-fg");
    fg.set_hexpand(true);
    fg.set_vexpand(true);

    let header_row = GtkBox::new(Orientation::Horizontal, 6);
    let header = Label::new(Some("MEDIA"));
    header.add_css_class("section-label");
    header.set_hexpand(true);
    header.set_halign(Align::Start);
    header.set_valign(Align::Center);

    let player_label = Label::new(Some("Media"));
    player_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    player_label.set_max_width_chars(14);
    player_label.set_valign(Align::Center);

    let player_btn = Button::new();
    player_btn.set_child(Some(&player_label));
    player_btn.add_css_class("media-player-pill");
    player_btn.set_valign(Align::Center);
    player_btn.set_opacity(0.0);
    player_btn.set_can_target(false);
    player_btn.set_sensitive(false);

    let status_morph =
        build_status_morph_area(status_morph_t, eq_phase, media_status_color);
    header_row.append(&header);
    header_row.append(&player_btn);
    header_row.append(&status_morph);

    // Spacer lets the top of the album art show through cleanly
    let art_spacer = GtkBox::new(Orientation::Vertical, 0);
    art_spacer.set_vexpand(true);

    let info_box = GtkBox::new(Orientation::Vertical, 1);
    info_box.set_opacity(0.0);

    let title = Label::new(Some("Nothing playing"));
    title.add_css_class("media-title");
    title.set_halign(Align::Start);
    title.set_ellipsize(gtk4::pango::EllipsizeMode::End);

    let artist = Label::new(Some("Spotify, browser, or VLC"));
    artist.add_css_class("media-artist");
    artist.set_halign(Align::Start);
    artist.set_ellipsize(gtk4::pango::EllipsizeMode::End);

    info_box.append(&title);
    info_box.append(&artist);

    // Scrubber bar + timestamps (permanently allocated to avoid layout jump when empty)
    let scrubber_box = GtkBox::new(Orientation::Vertical, 2);
    scrubber_box.set_opacity(0.0);
    scrubber_box.set_can_target(false);
    let scrubber_area = DrawingArea::builder()
        .content_height(18)
        .hexpand(true)
        .build();
    scrubber_area.set_tooltip_text(Some("Click to seek"));
    {
        let media_display_progress = media_display_progress.clone();
        let scrubber_hover_t = scrubber_hover_t.clone();
        scrubber_area.set_draw_func(move |_, cr, width, height| {
            let w = width as f64;
            let cy = height as f64 / 2.0;
            let g = scrubber_geometry(scrubber_hover_t.get());
            let p = media_display_progress.get().clamp(0.0, 1.0);

            cr.set_source_rgba(1.0, 1.0, 1.0, g.track_alpha);
            cairo_rounded_rect(cr, 0.0, cy - g.track_h / 2.0, w, g.track_h, g.track_r);
            let _ = cr.fill();

            if p > 0.001 {
                let fill_w = w * p;
                let (r, gg, b) = COLOR_STATUS_PLAYING;
                cr.set_source_rgba(r, gg, b, 1.0);
                cairo_rounded_rect(cr, 0.0, cy - g.track_h / 2.0, fill_w, g.track_h, g.track_r);
                let _ = cr.fill();

                if g.thumb_alpha > 0.001 {
                    cr.set_source_rgba(1.0, 1.0, 1.0, g.thumb_alpha);
                    cr.arc(
                        fill_w.clamp(g.thumb_r, (w - g.thumb_r).max(g.thumb_r)),
                        cy,
                        g.thumb_r,
                        0.0,
                        2.0 * PI,
                    );
                    let _ = cr.fill();
                }
            }
        });
    }

    let time_row = GtkBox::new(Orientation::Horizontal, 4);
    let pos_label = Label::new(Some("00:00"));
    pos_label.add_css_class("media-time");
    pos_label.set_hexpand(true);
    pos_label.set_halign(Align::Start);

    let len_label = Label::new(Some("00:00"));
    len_label.add_css_class("media-time");
    len_label.set_halign(Align::End);

    time_row.append(&pos_label);
    time_row.append(&len_label);

    scrubber_box.append(&scrubber_area);
    scrubber_box.append(&time_row);

    let controls = GtkBox::new(Orientation::Horizontal, 6);
    controls.set_homogeneous(true);
    controls.set_valign(Align::End);
    controls.set_opacity(0.0);
    controls.set_can_target(false);

    let prev_btn = Button::with_label("⏮");
    prev_btn.add_css_class("notch-btn");
    prev_btn.set_hexpand(true);
    prev_btn.set_sensitive(false);
    prev_btn.set_can_target(false);

    let toggle_btn = Button::with_label("▶");
    toggle_btn.add_css_class("notch-btn");
    toggle_btn.set_hexpand(true);
    toggle_btn.set_sensitive(false);
    toggle_btn.set_can_target(false);

    let next_btn = Button::with_label("⏭");
    next_btn.add_css_class("notch-btn");
    next_btn.set_hexpand(true);
    next_btn.set_sensitive(false);
    next_btn.set_can_target(false);

    controls.append(&prev_btn);
    controls.append(&toggle_btn);
    controls.append(&next_btn);

    fg.append(&header_row);
    fg.append(&art_spacer);
    fg.append(&info_box);
    fg.append(&scrubber_box);
    fg.append(&controls);

    overlay.add_overlay(&fg);
    overlay.set_measure_overlay(&fg, true);
    card.append(&overlay);

    MediaCardWidgets {
        card,
        scrim,
        empty_overlay,
        info_box,
        title,
        artist,
        art: art_picture,
        player_btn,
        player_label,
        status_morph,
        scrubber_box,
        scrubber_area,
        pos_label,
        len_label,
        controls,
        prev_btn,
        toggle_btn,
        next_btn,
    }
}

fn wire_media_button(
    btn: &Button,
    media_state: &Rc<RefCell<Option<MediaInfo>>>,
    cmd_tx: &std::sync::mpsc::Sender<MediaRequest>,
    make_cmd: fn(String) -> MediaCommand,
) {
    let media_state = media_state.clone();
    let cmd_tx = cmd_tx.clone();
    btn.connect_clicked(move |_| {
        if let Some(info) = media_state.borrow().as_ref() {
            let _ = cmd_tx.send(MediaRequest::new(make_cmd(info.bus_name.clone())));
        }
    });
}

/// Fill width and tip-dot center X inside the Concept B Pomodoro linear progress track.
fn pomodoro_bar_geometry(width: f64, progress: f64) -> (f64, f64) {
    let w = width.max(0.0);
    let p = progress.clamp(0.0, 1.0);
    if w <= 0.0 || p <= 0.001 {
        return (0.0, 4.3_f64.min(w));
    }
    let fill_w = (w * p).max(7.0_f64.min(w)).min(w);
    let tip_x = (w * p).clamp(4.3, (w - 4.3).max(4.3));
    (fill_w, tip_x)
}

#[allow(clippy::type_complexity)]
fn build_pomodoro_card(
    progress: &Rc<Cell<f64>>,
    color: &Rc<Cell<(f64, f64, f64)>>,
) -> (
    GtkBox,
    Label,
    Label,
    Label,
    GtkBox,
    DrawingArea,
    Vec<GtkBox>,
    Button,
    Button,
    Button,
    Button,
    Button,
    Button,
    Button,
    Button,
) {
    let card = GtkBox::new(Orientation::Vertical, 5);
    card.add_css_class("section-card");
    card.add_css_class("pomodoro-card");

    // Row 1: Segmented Focus | Break pill + compact Auto chip
    let top_row = GtkBox::new(Orientation::Horizontal, 4);
    top_row.set_valign(Align::Start);

    let segment_box = GtkBox::new(Orientation::Horizontal, 2);
    segment_box.add_css_class("pomodoro-segment");
    segment_box.set_homogeneous(true);
    segment_box.set_hexpand(true);
    segment_box.set_halign(Align::Start);
    segment_box.set_valign(Align::Center);

    let focus_btn = Button::with_label("Focus");
    focus_btn.add_css_class("notch-btn");
    focus_btn.add_css_class("notch-btn-segment");
    focus_btn.add_css_class("notch-btn-primary");

    let break_btn = Button::with_label("Break");
    break_btn.add_css_class("notch-btn");
    break_btn.add_css_class("notch-btn-segment");

    segment_box.append(&focus_btn);
    segment_box.append(&break_btn);

    let auto_btn = Button::with_label("Auto");
    auto_btn.add_css_class("notch-btn");
    auto_btn.add_css_class("notch-btn-pill-sm");
    auto_btn.add_css_class("notch-btn-auto");
    auto_btn.set_valign(Align::Center);
    auto_btn.set_tooltip_text(Some("Auto-transition Focus → Break (off)"));

    top_row.append(&segment_box);
    top_row.append(&auto_btn);

    // Row 2 + Row 3: Hero 26px Tabular Countdown + Session Dots + Glowing Linear Bar
    let hit_box = GtkBox::new(Orientation::Vertical, 3);
    hit_box.set_vexpand(true);
    hit_box.set_valign(Align::Center);
    hit_box.set_tooltip_text(Some("Click timer or bar to Start / Pause"));

    let hero_row = GtkBox::new(Orientation::Horizontal, 4);
    let readout = Label::new(Some("25:00"));
    readout.add_css_class("pomodoro-readout");
    readout.set_halign(Align::Start);
    readout.set_valign(Align::Center);
    readout.set_hexpand(true);

    let meta_col = GtkBox::new(Orientation::Vertical, 3);
    meta_col.set_halign(Align::End);
    meta_col.set_valign(Align::Center);

    let mut session_dots = Vec::with_capacity(4);
    let dots_box = GtkBox::new(Orientation::Horizontal, 3);
    dots_box.set_halign(Align::End);
    for _ in 0..4 {
        let s_dot = GtkBox::new(Orientation::Horizontal, 0);
        s_dot.add_css_class("session-dot");
        dots_box.append(&s_dot);
        session_dots.push(s_dot);
    }
    let sub_label = Label::new(Some("FOCUS"));
    sub_label.add_css_class("pomodoro-sub");
    sub_label.set_halign(Align::End);

    meta_col.append(&dots_box);
    meta_col.append(&sub_label);

    hero_row.append(&readout);
    hero_row.append(&meta_col);

    let bar_area = DrawingArea::builder()
        .content_height(12)
        .hexpand(true)
        .build();
    {
        let progress = progress.clone();
        let color = color.clone();
        bar_area.set_draw_func(move |_, cr, width, height| {
            let w = width as f64;
            let cy = height as f64 / 2.0;
            let track_h = 7.0;
            let track_y = cy - track_h / 2.0;

            cr.set_source_rgba(1.0, 1.0, 1.0, 0.11);
            cairo_rounded_rect(cr, 0.0, track_y, w, track_h, track_h / 2.0);
            let _ = cr.fill();

            let (fill_w, tip_x) = pomodoro_bar_geometry(w, progress.get());
            if fill_w > 0.0 {
                let c = color.get();
                cr.set_source_rgba(c.0, c.1, c.2, 0.95);
                cairo_rounded_rect(cr, 0.0, track_y, fill_w, track_h, track_h / 2.0);
                let _ = cr.fill();

                let tip_c = lerp_rgb(c, (1.0, 1.0, 1.0), 0.45);
                cr.set_source_rgba(tip_c.0, tip_c.1, tip_c.2, 0.22);
                cr.arc(tip_x, cy, 5.8, 0.0, 2.0 * PI);
                let _ = cr.fill();

                cr.set_source_rgba(tip_c.0, tip_c.1, tip_c.2, 0.98);
                cr.arc(tip_x, cy, 4.3, 0.0, 2.0 * PI);
                let _ = cr.fill();
            }
        });
    }

    hit_box.append(&hero_row);
    hit_box.append(&bar_area);

    // Row 4: Joined -1m | +1m Stepper + Dynamic Duration Label
    let stepper_row = GtkBox::new(Orientation::Horizontal, 6);
    stepper_row.set_valign(Align::Center);

    let stepper_box = GtkBox::new(Orientation::Horizontal, 0);
    stepper_box.add_css_class("pomodoro-segment");
    stepper_box.set_halign(Align::Start);

    let minus_btn = Button::with_label("-1m");
    minus_btn.add_css_class("notch-btn");
    minus_btn.add_css_class("notch-btn-stepper");

    let divider = GtkBox::new(Orientation::Vertical, 0);
    divider.add_css_class("stepper-divider");

    let plus_btn = Button::with_label("+1m");
    plus_btn.add_css_class("notch-btn");
    plus_btn.add_css_class("notch-btn-stepper");

    stepper_box.append(&minus_btn);
    stepper_box.append(&divider);
    stepper_box.append(&plus_btn);

    let preset_label = Label::new(Some("25m Focus"));
    preset_label.add_css_class("pomodoro-preset");
    preset_label.set_hexpand(true);
    preset_label.set_halign(Align::End);
    preset_label.set_valign(Align::Center);

    stepper_row.append(&stepper_box);
    stepper_row.append(&preset_label);

    // Row 5: Bottom Capsule Dock ([ Start / Pause / Resume ] + [↺])
    let controls_row = GtkBox::new(Orientation::Horizontal, 6);
    controls_row.set_valign(Align::End);

    let timer_toggle_btn = Button::with_label("Start");
    timer_toggle_btn.add_css_class("notch-btn");
    timer_toggle_btn.add_css_class("notch-btn-pill");
    timer_toggle_btn.add_css_class("notch-btn-primary");
    timer_toggle_btn.set_hexpand(true);

    let next_phase_btn = Button::with_label("Start 5m Break");
    next_phase_btn.add_css_class("notch-btn");
    next_phase_btn.add_css_class("notch-btn-pill");
    next_phase_btn.add_css_class("notch-btn-primary");
    next_phase_btn.set_hexpand(true);
    next_phase_btn.set_visible(false);

    let reset_btn = Button::with_label("↺");
    reset_btn.add_css_class("notch-btn");
    reset_btn.add_css_class("notch-btn-pill-icon");
    reset_btn.set_tooltip_text(Some("Reset timer"));

    controls_row.append(&timer_toggle_btn);
    controls_row.append(&next_phase_btn);
    controls_row.append(&reset_btn);

    card.append(&top_row);
    card.append(&hit_box);
    card.append(&stepper_row);
    card.append(&controls_row);

    (
        card,
        readout,
        sub_label,
        preset_label,
        hit_box,
        bar_area,
        session_dots,
        minus_btn,
        plus_btn,
        focus_btn,
        break_btn,
        auto_btn,
        timer_toggle_btn,
        next_phase_btn,
        reset_btn,
    )
}

#[allow(clippy::too_many_arguments)]
fn wire_pomodoro_buttons(
    minus_btn: &Button,
    plus_btn: &Button,
    focus_btn: &Button,
    break_btn: &Button,
    auto_btn: &Button,
    timer_toggle_btn: &Button,
    next_phase_btn: &Button,
    reset_btn: &Button,
    timer_state: &Rc<RefCell<TimerState>>,
    sync_ui: &Rc<dyn Fn()>,
    on_auto_toggle: &Rc<dyn Fn()>,
) {
    {
        let timer_state = timer_state.clone();
        let sync_ui = sync_ui.clone();
        timer_toggle_btn.connect_clicked(move |_| {
            timer_state.borrow_mut().toggle_start_pause();
            sync_ui();
        });
    }
    {
        let timer_state = timer_state.clone();
        let sync_ui = sync_ui.clone();
        minus_btn.connect_clicked(move |_| {
            timer_state.borrow_mut().adjust_minutes(-1);
            sync_ui();
        });
    }
    {
        let timer_state = timer_state.clone();
        let sync_ui = sync_ui.clone();
        plus_btn.connect_clicked(move |_| {
            timer_state.borrow_mut().adjust_minutes(1);
            sync_ui();
        });
    }
    {
        let timer_state = timer_state.clone();
        let sync_ui = sync_ui.clone();
        focus_btn.connect_clicked(move |_| {
            timer_state.borrow_mut().switch_mode(TimerMode::Focus);
            sync_ui();
        });
    }
    {
        let timer_state = timer_state.clone();
        let sync_ui = sync_ui.clone();
        break_btn.connect_clicked(move |_| {
            timer_state.borrow_mut().switch_mode(TimerMode::Break);
            sync_ui();
        });
    }
    {
        let timer_state = timer_state.clone();
        let sync_ui = sync_ui.clone();
        let on_auto_toggle = on_auto_toggle.clone();
        auto_btn.connect_clicked(move |_| {
            timer_state.borrow_mut().toggle_auto_transition();
            on_auto_toggle();
            sync_ui();
        });
    }
    {
        let timer_state = timer_state.clone();
        let sync_ui = sync_ui.clone();
        next_phase_btn.connect_clicked(move |_| {
            timer_state.borrow_mut().start_next_phase();
            sync_ui();
        });
    }
    {
        let timer_state = timer_state.clone();
        let sync_ui = sync_ui.clone();
        reset_btn.connect_clicked(move |_| {
            timer_state.borrow_mut().reset();
            sync_ui();
        });
    }
}

fn timer_notification_body(
    finished_mode: TimerMode,
    auto_started: bool,
    next_minutes: u64,
) -> String {
    match (finished_mode, auto_started) {
        (TimerMode::Focus, true) => format!("Focus complete! {next_minutes}m break started."),
        (TimerMode::Focus, false) => format!("Focus complete! Ready for a {next_minutes}m break."),
        (TimerMode::Break, true) => format!("Break over! {next_minutes}m focus started."),
        (TimerMode::Break, false) => "Break over! Ready to focus.".to_string(),
    }
}

fn send_timer_notification(
    app: &Application,
    mode: TimerMode,
    auto_started: bool,
    next_minutes: u64,
) {
    let notif = gio::Notification::new("Notch Pomodoro");
    notif.set_body(Some(&timer_notification_body(mode, auto_started, next_minutes)));
    notif.set_priority(gio::NotificationPriority::High);
    app.send_notification(Some("timer-done"), &notif);
}

struct TrayStripState {
    slot: Fixed,
    buttons: Vec<Button>,
    overflow: Button,
    hairline: GtkBox,
    icon_theme: IconTheme,
    cache: RefCell<HashMap<String, (u64, gdk::Texture)>>,
    theme_paths: RefCell<HashSet<String>>,
    unsupported_context_menu: RefCell<HashSet<String>>,
    hide_bluetooth: Cell<bool>,
}

struct TopBarWidgets {
    root: GtkBox,
    pin_btn: Button,
    pin_icon: DrawingArea,
    pin_icon_state: Rc<Cell<bool>>,
    caffeine_btn: Button,
    caffeine_icon: DrawingArea,
    caffeine_icon_state: Rc<Cell<bool>>,
    calendar_btn: Button,
    calendar_icon: DrawingArea,
    calendar_icon_soon: Rc<Cell<bool>>,
    controls_btn: Button,
    battery_btn: Button,
    wifi_btn: Button,
    bt_btn: Button,
    battery_icon: DrawingArea,
    wifi_icon: DrawingArea,
    bt_icon: DrawingArea,
    battery_icon_state: Rc<Cell<(u8, BatteryState)>>,
    wifi_icon_state: Rc<Cell<WifiState>>,
    bt_icon_state: Rc<Cell<(bool, bool)>>,
    tray_strip: Rc<TrayStripState>,
}

fn build_popover_header(title: &str, pill_text: &str, pill_class: Option<&str>) -> GtkBox {
    let header = GtkBox::new(Orientation::Horizontal, 8);
    let title_label = Label::new(Some(title));
    title_label.add_css_class("system-popover-title");
    title_label.set_halign(Align::Start);
    title_label.set_hexpand(true);
    title_label.set_valign(Align::Center);

    let pill = Label::new(Some(pill_text));
    pill.add_css_class("system-popover-pill");
    if let Some(cls) = pill_class {
        pill.add_css_class(cls);
    }
    pill.set_halign(Align::End);
    pill.set_valign(Align::Center);

    header.append(&title_label);
    header.append(&pill);
    header
}

fn build_popover_meter(fraction: f64, rgb: (f64, f64, f64)) -> DrawingArea {
    let meter = DrawingArea::builder()
        .content_height(5)
        .hexpand(true)
        .build();
    let clamped = fraction.clamp(0.0, 1.0);
    meter.set_draw_func(move |_, cr, width, height| {
        let w = width as f64;
        let h = height as f64;
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let radius = h / 2.0;
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.09);
        cairo_rounded_rect(cr, 0.0, 0.0, w, h, radius);
        let _ = cr.fill();

        if clamped > 0.0 {
            let fill_w = (w * clamped).max(h);
            cr.set_source_rgba(rgb.0, rgb.1, rgb.2, 0.96);
            cairo_rounded_rect(cr, 0.0, 0.0, fill_w.min(w), h, radius);
            let _ = cr.fill();
        }
    });
    meter
}

struct ClipboardCardWidgets {
    card: GtkBox,
    stack: Stack,
    tab_clip_btn: Button,
    tab_shelf_btn: Button,
    fixed: Fixed,
    empty_label: Label,
    shelf_list: GtkBox,
    shelf_empty_box: GtkBox,
    status: Label,
    clear_btn: Button,
}

fn tray_icon_widget(item: &TrayItem, state: &TrayStripState) -> gtk4::Widget {
    if let Some(path) = &item.icon_theme_path {
        if state.theme_paths.borrow_mut().insert(path.clone()) {
            state.icon_theme.add_search_path(path);
        }
    }

    if let Some(TrayIcon::Name(name)) = &item.icon {
        if state.icon_theme.has_icon(name) {
            let image = Image::from_icon_name(name);
            image.set_pixel_size(16);
            image.set_halign(Align::Center);
            image.set_valign(Align::Center);
            return image.upcast();
        }
    }

    if let Some(TrayIcon::Pixmap {
        width,
        height,
        argb,
    }) = &item.icon
    {
        let mut hasher = DefaultHasher::new();
        argb.hash(&mut hasher);
        let hash = hasher.finish();
        let cached = state
            .cache
            .borrow()
            .get(&item.key)
            .filter(|(cached_hash, _)| *cached_hash == hash)
            .map(|(_, texture)| texture.clone());
        let texture = cached.unwrap_or_else(|| {
            let rgba = argb_to_rgba(argb);
            let texture: gdk::Texture = gdk::MemoryTexture::new(
                *width,
                *height,
                gdk::MemoryFormat::R8g8b8a8,
                &glib::Bytes::from(&rgba),
                (*width * 4) as usize,
            )
            .into();
            state
                .cache
                .borrow_mut()
                .insert(item.key.clone(), (hash, texture.clone()));
            texture
        });
        let image = Image::from_paintable(Some(&texture));
        image.set_pixel_size(16);
        image.set_halign(Align::Center);
        image.set_valign(Align::Center);
        return image.upcast();
    }

    let letter = item
        .id
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .to_string();
    let label = Label::new(Some(&letter));
    label.add_css_class("tray-fallback");
    label.set_size_request(16, 16);
    label.set_halign(Align::Center);
    label.set_valign(Align::Center);
    label.upcast()
}

fn tray_item_visible(item: &TrayItem, hide_bluetooth: bool) -> bool {
    if item.id == "com.notch.linux" {
        return false;
    }
    if hide_bluetooth {
        let lower_id = item.id.to_ascii_lowercase();
        let lower_title = item.title.to_ascii_lowercase();
        if lower_id.contains("blueman")
            || lower_id.contains("bluetooth")
            || lower_title.contains("blueman")
        {
            return false;
        }
    }
    true
}

fn tray_slot_width(slot_count: usize) -> i32 {
    if slot_count == 0 {
        0
    } else {
        (slot_count * 28 + (slot_count - 1) * 2) as i32
    }
}

fn sync_tray_strip(state: &TrayStripState, items: &[TrayItem]) {
    let hide_bt = state.hide_bluetooth.get();
    let items: Vec<&TrayItem> = items
        .iter()
        .filter(|item| tray_item_visible(item, hide_bt))
        .collect();
    let (visible, overflow) = tray_visible_policy(items.len());
    let slot_count = visible + usize::from(overflow > 0);

    for (index, button) in state.buttons.iter().enumerate() {
        if index < visible {
            let item = items[index];
            button.set_child(Some(&tray_icon_widget(item, state)));
            let label = format!("{}: {}", item.title, item.status);
            button.update_property(&[gtk4::accessible::Property::Label(&label)]);
            let tip = if state.unsupported_context_menu.borrow().contains(&item.key) {
                "Right-click unsupported — use app".to_string()
            } else {
                format!("{} · {}", item.title, item.status)
            };
            set_tooltip_if_changed(button, Some(&tip));
            set_visible_if_changed(button, true);
        } else {
            set_visible_if_changed(button, false);
        }
    }

    if overflow > 0 {
        let label = Label::new(Some(&format!("+{overflow}")));
        label.add_css_class("tray-overflow-text");
        state.overflow.set_child(Some(&label));
        let accessible = format!("{overflow} more tray icons");
        state
            .overflow
            .update_property(&[gtk4::accessible::Property::Label(&accessible)]);
        state
            .overflow
            .set_tooltip_text(Some(&format!("{overflow} more tray icons")));
        state.overflow.set_visible(true);
    } else {
        state.overflow.set_visible(false);
    }

    if slot_count == 0 {
        set_visible_if_changed(&state.hairline, false);
        set_visible_if_changed(&state.slot, false);
        state.slot.set_size_request(0, 28);
    } else {
        set_visible_if_changed(&state.hairline, true);
        state.hairline.set_opacity(1.0);
        set_visible_if_changed(&state.slot, true);
        state.slot.set_size_request(tray_slot_width(slot_count), 28);
    }
    state
        .cache
        .borrow_mut()
        .retain(|key, _| items.iter().any(|item| item.key == *key));
}

fn draw_pin_icon(cr: &gtk4::cairo::Context, size: f64, pinned: bool) {
    let _ = cr.save();
    let scale = (size / 16.0).max(0.5);
    cr.scale(scale, scale);

    if pinned {
        cr.set_source_rgba(0.988, 0.827, 0.302, 0.98); // #FCD34D
    } else {
        cr.set_source_rgba(0.612, 0.639, 0.686, 0.90); // #9CA3AF
    }
    cr.set_line_width(1.4 / scale.sqrt());
    cr.set_line_cap(gtk4::cairo::LineCap::Round);
    cr.set_line_join(gtk4::cairo::LineJoin::Round);

    // Classic angled push-pin silhouette (16x16 coordinate space)
    cr.move_to(9.5, 2.5);
    cr.line_to(13.5, 6.5);
    cr.line_to(11.4, 8.6);
    cr.line_to(11.0, 11.0);
    cr.line_to(5.0, 5.0);
    cr.line_to(7.4, 4.6);
    cr.close_path();
    if pinned {
        let _ = cr.fill_preserve();
    }
    let _ = cr.stroke();

    // Needle
    cr.move_to(8.0, 8.0);
    cr.line_to(3.0, 13.0);
    let _ = cr.stroke();
    let _ = cr.restore();
}

fn draw_bluetooth_icon(cr: &gtk4::cairo::Context, powered: bool, has_connected: bool) {
    if !powered {
        cr.set_source_rgba(0.420, 0.447, 0.502, 0.85); // #6B7280
    } else if has_connected {
        cr.set_source_rgba(0.376, 0.647, 0.980, 0.98); // #60A5FA
    } else {
        cr.set_source_rgba(0.898, 0.906, 0.922, 0.92); // #E5E7EB
    }
    cr.set_line_width(1.45);
    cr.set_line_cap(gtk4::cairo::LineCap::Round);
    cr.set_line_join(gtk4::cairo::LineJoin::Round);

    // Bluetooth rune centered in 16x16
    cr.move_to(8.0, 2.5);
    cr.line_to(8.0, 13.5);
    cr.line_to(11.5, 10.5);
    cr.line_to(4.5, 5.5);
    let _ = cr.stroke();

    cr.move_to(8.0, 2.5);
    cr.line_to(11.5, 5.5);
    cr.line_to(4.5, 10.5);
    let _ = cr.stroke();

    if powered && has_connected {
        cr.new_path();
        cr.arc(13.0, 8.0, 1.5, 0.0, 2.0 * PI);
        let _ = cr.fill();
    }
}

fn draw_caffeine_icon(cr: &gtk4::cairo::Context, active: bool) {
    if active {
        cr.set_source_rgba(0.988, 0.827, 0.302, 0.98); // #FCD34D
    } else {
        cr.set_source_rgba(0.612, 0.639, 0.686, 0.90); // #9CA3AF
    }
    cr.set_line_width(1.35);
    cr.set_line_cap(gtk4::cairo::LineCap::Round);
    cr.set_line_join(gtk4::cairo::LineJoin::Round);

    // Cup body (16x16)
    cr.move_to(3.0, 6.5);
    cr.line_to(11.0, 6.5);
    cr.line_to(11.0, 11.0);
    cr.curve_to(11.0, 12.7, 9.7, 13.8, 7.0, 13.8);
    cr.curve_to(4.3, 13.8, 3.0, 12.7, 3.0, 11.0);
    cr.close_path();
    if active {
        let _ = cr.fill_preserve();
    }
    let _ = cr.stroke();

    // Handle
    cr.move_to(11.0, 7.5);
    cr.line_to(12.6, 7.5);
    cr.curve_to(13.5, 7.5, 13.8, 8.3, 13.8, 9.2);
    cr.curve_to(13.8, 10.1, 13.5, 10.8, 12.6, 10.8);
    cr.line_to(11.0, 10.8);
    let _ = cr.stroke();

    // Steam wisps
    for sx in [5.5_f64, 8.5] {
        cr.move_to(sx, 2.5);
        cr.curve_to(sx - 0.5, 3.4, sx + 0.5, 4.0, sx, 4.8);
        let _ = cr.stroke();
    }
}

fn draw_calendar_icon(cr: &gtk4::cairo::Context, soon: bool) {
    if soon {
        cr.set_source_rgba(0.576, 0.773, 0.992, 0.96); // #93C5FD
    } else {
        cr.set_source_rgba(0.612, 0.639, 0.686, 0.90); // #9CA3AF
    }
    cr.set_line_width(1.3);
    cr.set_line_cap(gtk4::cairo::LineCap::Round);
    cr.set_line_join(gtk4::cairo::LineJoin::Round);

    cairo_rounded_rect(cr, 2.5, 3.5, 11.0, 10.0, 2.2);
    let _ = cr.stroke();

    cr.move_to(2.8, 6.8);
    cr.line_to(13.2, 6.8);
    let _ = cr.stroke();

    for px in [5.5_f64, 10.5] {
        cr.move_to(px, 2.2);
        cr.line_to(px, 4.2);
        let _ = cr.stroke();
    }

    if soon {
        cr.set_source_rgba(0.376, 0.647, 0.980, 0.98); // #60A5FA
        cr.new_path();
        cr.arc(10.5, 10.2, 1.7, 0.0, 2.0 * PI);
        let _ = cr.fill();
    }
}

fn draw_controls_icon(cr: &gtk4::cairo::Context) {
    cr.set_source_rgba(0.898, 0.906, 0.922, 0.92); // #E5E7EB
    cr.set_line_width(1.35);
    cr.set_line_cap(gtk4::cairo::LineCap::Round);

    cr.move_to(2.5, 5.5);
    cr.line_to(13.5, 5.5);
    let _ = cr.stroke();

    cr.move_to(2.5, 10.5);
    cr.line_to(13.5, 10.5);
    let _ = cr.stroke();

    cr.new_path();
    cr.arc(10.5, 5.5, 2.0, 0.0, 2.0 * PI);
    let _ = cr.fill();

    cr.new_path();
    cr.arc(5.5, 10.5, 2.0, 0.0, 2.0 * PI);
    let _ = cr.fill();
}

fn build_topbar() -> TopBarWidgets {
    let root = GtkBox::new(Orientation::Horizontal, 2);
    root.add_css_class("topbar");
    root.set_size_request(PAGE_BODY_WIDTH, TOPBAR_HEIGHT);
    root.set_hexpand(true);
    root.set_valign(Align::Center);

    let pin_icon_state = Rc::new(Cell::new(false));
    let pin_icon = DrawingArea::builder()
        .content_width(16)
        .content_height(16)
        .halign(Align::Center)
        .valign(Align::Center)
        .build();
    let pin_state_for_draw = pin_icon_state.clone();
    pin_icon.set_draw_func(move |_, cr, _, _| {
        draw_pin_icon(cr, 16.0, pin_state_for_draw.get());
    });
    let pin_btn = Button::new();
    pin_btn.add_css_class("pin-btn");
    pin_btn.set_size_request(28, 28);
    pin_btn.set_valign(Align::Center);
    pin_btn.set_child(Some(&pin_icon));
    pin_btn.set_tooltip_text(Some("Pin HUD (Super+N)"));
    pin_btn.update_property(&[gtk4::accessible::Property::Label("Pin HUD")]);

    let caffeine_icon_state = Rc::new(Cell::new(false));
    let caffeine_icon = DrawingArea::builder()
        .content_width(16)
        .content_height(16)
        .halign(Align::Center)
        .valign(Align::Center)
        .build();
    let caf_state_for_draw = caffeine_icon_state.clone();
    caffeine_icon.set_draw_func(move |_, cr, _, _| {
        draw_caffeine_icon(cr, caf_state_for_draw.get());
    });
    let caffeine_btn = Button::new();
    caffeine_btn.add_css_class("pin-btn");
    caffeine_btn.set_size_request(28, 28);
    caffeine_btn.set_valign(Align::Center);
    caffeine_btn.set_child(Some(&caffeine_icon));
    caffeine_btn.set_tooltip_text(Some("Keep-Awake: Off (click to stay awake)"));
    caffeine_btn.update_property(&[gtk4::accessible::Property::Label("Keep-Awake")]);

    let calendar_icon_soon = Rc::new(Cell::new(false));
    let calendar_icon = DrawingArea::builder()
        .content_width(16)
        .content_height(16)
        .halign(Align::Center)
        .valign(Align::Center)
        .build();
    let cal_soon_for_draw = calendar_icon_soon.clone();
    calendar_icon.set_draw_func(move |_, cr, _, _| {
        draw_calendar_icon(cr, cal_soon_for_draw.get());
    });
    let calendar_btn = Button::new();
    calendar_btn.add_css_class("pin-btn");
    calendar_btn.set_size_request(28, 28);
    calendar_btn.set_valign(Align::Center);
    calendar_btn.set_child(Some(&calendar_icon));
    calendar_btn.set_tooltip_text(Some("Upcoming Events"));
    calendar_btn.update_property(&[gtk4::accessible::Property::Label("Upcoming Events")]);

    let spacer = GtkBox::new(Orientation::Horizontal, 0);
    spacer.set_hexpand(true);

    let controls_icon = DrawingArea::builder()
        .content_width(16)
        .content_height(16)
        .halign(Align::Center)
        .valign(Align::Center)
        .build();
    controls_icon.set_draw_func(|_, cr, _, _| draw_controls_icon(cr));
    let controls_btn = Button::new();
    controls_btn.add_css_class("system-btn");
    controls_btn.set_size_request(28, 28);
    controls_btn.set_valign(Align::Center);
    controls_btn.set_child(Some(&controls_icon));
    controls_btn.set_tooltip_text(Some("Volume, Brightness & Audio Output"));
    controls_btn.update_property(&[gtk4::accessible::Property::Label("Quick Controls")]);

    let battery_icon_state = Rc::new(Cell::new((100_u8, BatteryState::Full)));
    let battery_icon = DrawingArea::builder()
        .content_width(16)
        .content_height(16)
        .halign(Align::Center)
        .valign(Align::Center)
        .build();
    let battery_state_for_draw = battery_icon_state.clone();
    battery_icon.set_draw_func(move |_, cr, _, _| {
        let _ = cr.save();
        cr.scale(16.0 / 18.0, 16.0 / 18.0);
        let (percent, state) = battery_state_for_draw.get();
        draw_hud_bar_icon(
            cr,
            HudBarIcon::Battery { percent },
            battery_tone(percent, state),
        );
        let _ = cr.restore();
    });
    let battery_btn = Button::new();
    battery_btn.add_css_class("system-btn");
    battery_btn.set_size_request(28, 28);
    battery_btn.set_valign(Align::Center);
    battery_btn.set_child(Some(&battery_icon));
    battery_btn.set_tooltip_text(Some("Battery"));
    battery_btn.update_property(&[gtk4::accessible::Property::Label("Battery")]);

    let wifi_icon_state = Rc::new(Cell::new(WifiState::Disconnected));
    let wifi_icon = DrawingArea::builder()
        .content_width(16)
        .content_height(16)
        .halign(Align::Center)
        .valign(Align::Center)
        .build();
    let wifi_state_for_draw = wifi_icon_state.clone();
    wifi_icon.set_draw_func(move |_, cr, _, _| {
        let _ = cr.save();
        cr.scale(16.0 / 18.0, 16.0 / 18.0);
        let state = wifi_state_for_draw.get();
        draw_hud_bar_icon(
            cr,
            HudBarIcon::Wifi { state },
            wifi_tone(state),
        );
        let _ = cr.restore();
    });
    let wifi_btn = Button::new();
    wifi_btn.add_css_class("system-btn");
    wifi_btn.set_size_request(28, 28);
    wifi_btn.set_valign(Align::Center);
    wifi_btn.set_child(Some(&wifi_icon));
    wifi_btn.set_tooltip_text(Some("Wi-Fi"));
    wifi_btn.update_property(&[gtk4::accessible::Property::Label("Wi-Fi")]);

    let bt_icon_state = Rc::new(Cell::new((false, false)));
    let bt_icon = DrawingArea::builder()
        .content_width(16)
        .content_height(16)
        .halign(Align::Center)
        .valign(Align::Center)
        .build();
    let bt_state_for_draw = bt_icon_state.clone();
    bt_icon.set_draw_func(move |_, cr, _, _| {
        let (powered, has_connected) = bt_state_for_draw.get();
        draw_bluetooth_icon(cr, powered, has_connected);
    });
    let bt_btn = Button::new();
    bt_btn.add_css_class("system-btn");
    bt_btn.set_size_request(28, 28);
    bt_btn.set_valign(Align::Center);
    bt_btn.set_child(Some(&bt_icon));
    bt_btn.set_tooltip_text(Some("Bluetooth"));
    bt_btn.update_property(&[gtk4::accessible::Property::Label("Bluetooth")]);
    bt_btn.set_visible(false);

    let hairline = GtkBox::new(Orientation::Vertical, 0);
    hairline.add_css_class("topbar-hairline");
    hairline.set_size_request(1, 16);
    hairline.set_valign(Align::Center);
    hairline.set_visible(false);

    let tray_slot = Fixed::new();
    tray_slot.add_css_class("tray-slot");
    tray_slot.set_size_request(0, 28);
    tray_slot.set_halign(Align::End);
    tray_slot.set_valign(Align::Center);
    tray_slot.set_visible(false);
    let mut tray_buttons = Vec::with_capacity(3);
    for index in 0..3 {
        let button = Button::new();
        button.add_css_class("tray-btn");
        button.set_size_request(28, 28);
        button.set_visible(false);
        tray_slot.put(&button, (index * 30) as f64, 0.0);
        tray_buttons.push(button);
    }
    let overflow_btn = Button::new();
    overflow_btn.add_css_class("tray-overflow");
    overflow_btn.set_size_request(28, 28);
    overflow_btn.set_visible(false);
    overflow_btn.update_property(&[gtk4::accessible::Property::Label("More tray icons")]);
    tray_slot.put(&overflow_btn, 60.0, 0.0);

    root.append(&pin_btn);
    root.append(&caffeine_btn);
    root.append(&calendar_btn);
    root.append(&spacer);
    root.append(&controls_btn);
    root.append(&battery_btn);
    root.append(&wifi_btn);
    root.append(&bt_btn);
    root.append(&hairline);
    root.append(&tray_slot);

    let icon_theme = IconTheme::for_display(
        &gdk::Display::default().expect("topbar needs a display"),
    );
    let tray_strip = Rc::new(TrayStripState {
        slot: tray_slot,
        buttons: tray_buttons,
        overflow: overflow_btn,
        hairline,
        icon_theme,
        cache: RefCell::new(HashMap::new()),
        theme_paths: RefCell::new(HashSet::new()),
        unsupported_context_menu: RefCell::new(HashSet::new()),
        hide_bluetooth: Cell::new(false),
    });

    TopBarWidgets {
        root,
        pin_btn,
        pin_icon,
        pin_icon_state,
        caffeine_btn,
        caffeine_icon,
        caffeine_icon_state,
        calendar_btn,
        calendar_icon,
        calendar_icon_soon,
        controls_btn,
        battery_btn,
        wifi_btn,
        bt_btn,
        battery_icon,
        wifi_icon,
        bt_icon,
        battery_icon_state,
        wifi_icon_state,
        bt_icon_state,
        tray_strip,
    }
}

fn build_clipboard_card() -> ClipboardCardWidgets {
    let card = GtkBox::new(Orientation::Vertical, 6);
    card.add_css_class("section-card");
    card.set_size_request(PAGE_BODY_WIDTH, 152);
    card.set_vexpand(true);

    let header = GtkBox::new(Orientation::Horizontal, 6);
    header.set_size_request(-1, 24);

    let seg = GtkBox::new(Orientation::Horizontal, 2);
    seg.add_css_class("mode-segmented");
    seg.set_valign(Align::Center);
    let tab_clip_btn = Button::with_label("Clipboard");
    tab_clip_btn.add_css_class("notch-btn");
    tab_clip_btn.add_css_class("notch-btn-segment");
    tab_clip_btn.add_css_class("notch-btn-segment-active");
    let tab_shelf_btn = Button::with_label("Shelf");
    tab_shelf_btn.add_css_class("notch-btn");
    tab_shelf_btn.add_css_class("notch-btn-segment");
    seg.append(&tab_clip_btn);
    seg.append(&tab_shelf_btn);

    let status = Label::new(None);
    status.add_css_class("clip-status");
    status.set_hexpand(true);
    status.set_halign(Align::Start);
    status.set_ellipsize(gtk4::pango::EllipsizeMode::End);

    let clear_btn = Button::with_label("Clear");
    clear_btn.add_css_class("notch-btn");
    clear_btn.add_css_class("clip-clear-btn");
    clear_btn.set_size_request(64, 24);

    header.append(&seg);
    header.append(&status);
    header.append(&clear_btn);

    let fixed = Fixed::new();
    fixed.add_css_class("clip-list");
    fixed.set_size_request(CLIP_ROW_WIDTH, 24);

    let empty_label = Label::new(Some("No recent copies yet"));
    empty_label.add_css_class("section-placeholder");
    empty_label.set_halign(Align::Start);
    empty_label.set_can_target(false);
    fixed.put(&empty_label, 0.0, 2.0);

    let scroller = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .max_content_height(92)
        .propagate_natural_height(true)
        .vexpand(true)
        .child(&fixed)
        .build();

    let shelf_container = GtkBox::new(Orientation::Vertical, 4);
    let shelf_empty_box = GtkBox::new(Orientation::Vertical, 2);
    shelf_empty_box.add_css_class("shelf-drop-empty");
    shelf_empty_box.set_valign(Align::Center);
    shelf_empty_box.set_vexpand(true);
    let shelf_hint = Label::new(Some("Drop files here to hold across workspaces"));
    shelf_hint.add_css_class("shelf-drop-hint");
    shelf_hint.set_halign(Align::Center);
    shelf_hint.set_valign(Align::Center);
    shelf_hint.set_vexpand(true);
    shelf_empty_box.append(&shelf_hint);

    let shelf_list = GtkBox::new(Orientation::Vertical, 4);
    shelf_list.set_visible(false);
    shelf_container.append(&shelf_empty_box);
    shelf_container.append(&shelf_list);

    let shelf_scroller = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .max_content_height(92)
        .propagate_natural_height(true)
        .vexpand(true)
        .child(&shelf_container)
        .build();

    let stack = Stack::new();
    stack.set_transition_type(StackTransitionType::Crossfade);
    stack.set_transition_duration(160);
    stack.set_vexpand(true);
    stack.add_named(&scroller, Some("clipboard"));
    stack.add_named(&shelf_scroller, Some("shelf"));
    stack.set_visible_child_name("clipboard");

    card.append(&header);
    card.append(&stack);
    ClipboardCardWidgets {
        card,
        stack,
        tab_clip_btn,
        tab_shelf_btn,
        fixed,
        empty_label,
        shelf_list,
        shelf_empty_box,
        status,
        clear_btn,
    }
}

fn update_clip_row_state(
    row: &GtkBox,
    hint_label: &Label,
    pin_btn: &Button,
    pin_icon: &DrawingArea,
    pin_icon_state: &Cell<bool>,
    idx: usize,
    pinned: bool,
) {
    if pin_icon_state.get() != pinned {
        pin_icon_state.set(pinned);
        pin_icon.queue_draw();
    }
    if pinned {
        row.add_css_class("clip-row-pinned");
        pin_btn.add_css_class("clip-pin-btn-active");
        pin_btn.set_tooltip_text(Some("Unpin item"));
        pin_btn.update_property(&[gtk4::accessible::Property::Label("Unpin item")]);
    } else {
        row.remove_css_class("clip-row-pinned");
        pin_btn.remove_css_class("clip-pin-btn-active");
        pin_btn.set_tooltip_text(Some("Pin item (keeps at top)"));
        pin_btn.update_property(&[gtk4::accessible::Property::Label("Pin item")]);
    }
    if idx < 9 {
        hint_label.set_text(&(idx + 1).to_string());
        hint_label.set_visible(true);
    } else {
        hint_label.set_visible(false);
    }
}

fn flash_clip_row(
    row: &GtkBox,
    clip_rows: &Rc<RefCell<Vec<ClipRowEntry>>>,
    timer_slot: &Rc<RefCell<Option<SourceId>>>,
) {
    cancel_timer(timer_slot);
    for entry in clip_rows.borrow().iter() {
        entry.row.remove_css_class("clip-row-copied");
    }
    row.add_css_class("clip-row-copied");
    let row = row.clone();
    let timer_ref = timer_slot.clone();
    let id = glib::timeout_add_local_once(Duration::from_millis(280), move || {
        timer_ref.borrow_mut().take();
        row.remove_css_class("clip-row-copied");
    });
    *timer_slot.borrow_mut() = Some(id);
}

fn flash_copied(status: &Label, timer_slot: &Rc<RefCell<Option<SourceId>>>) {
    cancel_timer(timer_slot);
    status.set_text("Copied!");
    let status = status.clone();
    let timer_ref = timer_slot.clone();
    let id = glib::timeout_add_local_once(Duration::from_millis(1200), move || {
        timer_ref.borrow_mut().take();
        status.set_text("");
    });
    *timer_slot.borrow_mut() = Some(id);
}

fn clear_input_region(window: &ApplicationWindow) {
    let Some(surface) = window.surface() else {
        return;
    };
    let region = Region::create();
    surface.set_input_region(&region);
}

fn update_input_region(window: &ApplicationWindow, expanded: bool, collapsed_w: i32) {
    let Some(surface) = window.surface() else {
        return;
    };
    let rect = if expanded {
        RectangleInt::new(0, 0, WINDOW_WIDTH, WINDOW_HEIGHT)
    } else {
        RectangleInt::new(
            (WINDOW_WIDTH - collapsed_w) / 2,
            0,
            collapsed_w,
            COLLAPSED_HEIGHT + TOP_GAP + 4,
        )
    };
    let region = Region::create_rectangle(&rect);
    surface.set_input_region(&region);
}

fn set_css_class_if(widget: &impl IsA<gtk4::Widget>, class: &str, active: bool) {
    if active {
        if !widget.has_css_class(class) {
            widget.add_css_class(class);
        }
    } else if widget.has_css_class(class) {
        widget.remove_css_class(class);
    }
}

fn set_text_if_changed(label: &Label, text: &str) {
    if label.text().as_str() != text {
        label.set_text(text);
    }
}

fn set_label_if_changed(btn: &Button, text: &str) {
    if btn.label().as_deref() != Some(text) {
        btn.set_label(text);
    }
}

fn set_visible_if_changed(widget: &impl IsA<gtk4::Widget>, visible: bool) {
    if widget.get_visible() != visible {
        widget.set_visible(visible);
    }
}

fn set_tooltip_if_changed(widget: &impl IsA<gtk4::Widget>, tip: Option<&str>) {
    if widget.tooltip_text().as_deref() != tip {
        widget.set_tooltip_text(tip);
    }
}

fn cancel_timer(slot: &Rc<RefCell<Option<SourceId>>>) {
    if let Some(id) = slot.borrow_mut().take() {
        id.remove();
    }
}

fn clear_hud_badge_classes(label: &Label) {
    for cls in [
        "hud-percent-caps-on",
        "hud-percent-caps-off",
        "hud-percent-mic-muted",
        "hud-percent-mic-live",
    ] {
        set_css_class_if(label, cls, false);
    }
}

fn take_clipboard_undo(
    last_cleared: &Rc<RefCell<Option<Vec<String>>>>,
    undo_timer: &Rc<RefCell<Option<SourceId>>>,
    clear_btn: &Button,
) -> Option<Vec<String>> {
    let saved = last_cleared.borrow_mut().take();
    cancel_timer(undo_timer);
    set_label_if_changed(clear_btn, "Clear");
    set_css_class_if(clear_btn, "notch-btn-undo", false);
    saved
}

fn match_monitor_index(connectors: &[Option<&str>], pref: &str) -> Option<usize> {
    let trimmed = pref.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(idx) = trimmed.parse::<usize>() {
        if idx < connectors.len() {
            return Some(idx);
        }
    }
    connectors
        .iter()
        .position(|c| c.is_some_and(|name| name.eq_ignore_ascii_case(trimmed)))
}

fn monitor_rect_from_gdk(mon: &gdk::Monitor) -> MonitorRect {
    let geom = mon.geometry();
    MonitorRect {
        x: geom.x(),
        y: geom.y(),
        width: geom.width(),
    }
}

fn resolve_monitor_rect(window: &ApplicationWindow, pref: Option<&str>) -> MonitorRect {
    let display = WidgetExt::display(window);
    let monitors = display.monitors();
    let count = monitors.n_items();
    let mut gdk_monitors = Vec::with_capacity(count as usize);
    for i in 0..count {
        if let Some(obj) = monitors.item(i) {
            if let Ok(m) = obj.downcast::<gdk::Monitor>() {
                gdk_monitors.push(m);
            }
        }
    }

    if let Some(pref_str) = pref {
        if !pref_str.eq_ignore_ascii_case("primary") && !pref_str.eq_ignore_ascii_case("auto") {
            let conns: Vec<_> = gdk_monitors.iter().map(|m| m.connector()).collect();
            let conn_refs: Vec<Option<&str>> = conns.iter().map(|c| c.as_deref()).collect();
            if let Some(idx) = match_monitor_index(&conn_refs, pref_str) {
                return monitor_rect_from_gdk(&gdk_monitors[idx]);
            }
        }
    }

    if let Ok(x11_disp) = display.downcast::<X11Display>() {
        let primary = x11_disp.primary_monitor();
        return monitor_rect_from_gdk(&primary);
    }

    if let Some(origin_mon) = gdk_monitors.iter().find(|m| {
        let g = m.geometry();
        g.x() == 0 && g.y() == 0
    }) {
        return monitor_rect_from_gdk(origin_mon);
    }

    if let Some(first) = gdk_monitors.first() {
        return monitor_rect_from_gdk(first);
    }

    MonitorRect {
        x: 0,
        y: 0,
        width: 1920,
    }
}

fn key_to_clipboard_index(keyval: gdk::Key) -> Option<usize> {
    match keyval {
        gdk::Key::_1 | gdk::Key::KP_1 => Some(0),
        gdk::Key::_2 | gdk::Key::KP_2 => Some(1),
        gdk::Key::_3 | gdk::Key::KP_3 => Some(2),
        gdk::Key::_4 | gdk::Key::KP_4 => Some(3),
        gdk::Key::_5 | gdk::Key::KP_5 => Some(4),
        gdk::Key::_6 | gdk::Key::KP_6 => Some(5),
        gdk::Key::_7 | gdk::Key::KP_7 => Some(6),
        gdk::Key::_8 | gdk::Key::KP_8 => Some(7),
        gdk::Key::_9 | gdk::Key::KP_9 => Some(8),
        _ => None,
    }
}

fn load_css() {
    let provider = CssProvider::new();
    provider.load_from_string(include_str!("style.css"));
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_number_and_keypad_keys_to_clipboard_indices() {
        assert_eq!(key_to_clipboard_index(gdk::Key::_1), Some(0));
        assert_eq!(key_to_clipboard_index(gdk::Key::_9), Some(8));
        assert_eq!(key_to_clipboard_index(gdk::Key::KP_1), Some(0));
        assert_eq!(key_to_clipboard_index(gdk::Key::KP_5), Some(4));
        assert_eq!(key_to_clipboard_index(gdk::Key::KP_9), Some(8));
        assert_eq!(key_to_clipboard_index(gdk::Key::_0), None);
        assert_eq!(key_to_clipboard_index(gdk::Key::Return), None);
        assert_eq!(key_to_clipboard_index(gdk::Key::space), None);
    }

    #[test]
    fn damp_toward_converges_without_overshoot() {
        let mut val = 0.0;
        let mut prev = val;
        let mut steps = 0;
        loop {
            let (next, anim) = damp_toward(val, 1.0, 16.0, 1.0 / 60.0, 0.005);
            assert!(next >= prev, "damped value must rise monotonically");
            assert!(next <= 1.0, "damped value must never overshoot target");
            val = next;
            prev = val;
            steps += 1;
            if !anim {
                break;
            }
            assert!(steps < 200, "failed to converge");
        }
        assert_eq!(val, 1.0);

        // Downward direction
        val = 1.0;
        prev = val;
        loop {
            let (next, anim) = damp_toward(val, 0.0, 14.0, 1.0 / 60.0, 0.005);
            assert!(next <= prev, "damped value must fall monotonically");
            assert!(next >= 0.0, "damped value must never undershoot target");
            val = next;
            prev = val;
            if !anim {
                break;
            }
        }
        assert_eq!(val, 0.0);
    }

    #[test]
    fn damp_toward_clamps_dt_to_safe_bounds() {
        let (low_clamped, _) = damp_toward(0.0, 1.0, 16.0, 0.0, 0.0001);
        let (at_min_dt, _) = damp_toward(0.0, 1.0, 16.0, 0.001, 0.0001);
        assert!((low_clamped - at_min_dt).abs() < 1e-12);

        let (high_clamped, _) = damp_toward(0.0, 1.0, 16.0, 5.0, 0.0001);
        let (at_max_dt, _) = damp_toward(0.0, 1.0, 16.0, 0.033, 0.0001);
        assert!((high_clamped - at_max_dt).abs() < 1e-12);
    }

    #[test]
    fn damp_toward_snaps_within_epsilon() {
        let (next, anim) = damp_toward(0.996, 1.0, 16.0, 1.0 / 60.0, 0.005);
        assert_eq!(next, 1.0);
        assert!(!anim);

        let (same, anim_same) = damp_toward(0.5, 0.5, 16.0, 1.0 / 60.0, 0.005);
        assert_eq!(same, 0.5);
        assert!(!anim_same);
    }

    #[test]
    fn damp_rgb_converges_per_channel() {
        let mut c = (0.96, 0.62, 0.04);
        let target = (0.18, 0.83, 0.75);
        let mut steps = 0;
        loop {
            let (next, anim) = damp_rgb(c, target, 12.0, 1.0 / 60.0, 0.003);
            c = next;
            steps += 1;
            if !anim {
                break;
            }
            assert!(steps < 200, "RGB failed to converge");
        }
        assert_eq!(c, target);
    }

    #[test]
    fn frame_dt_handles_initial_and_subsequent_frames() {
        let last = Cell::new(0_i64);
        assert!((frame_dt(&last, 1_000_000) - (1.0 / 60.0)).abs() < 1e-12);
        assert!((frame_dt(&last, 1_016_667) - 0.016_667).abs() < 1e-9);
        assert_eq!(frame_dt(&last, 1_000_000), 0.0);
    }

    #[test]
    fn status_morph_bars_converge_to_dot_and_expand_to_three_bars() {
        // morph_t = 0.0 -> all 3 bars centered at (4.5, 4.5, 7x7, r=3.5), outer bars alpha=0, bar 2 alpha=1
        let dot_bars = status_morph_bars(0.0, 1.23);
        for (idx, bar) in dot_bars.iter().enumerate() {
            assert!((bar.x - 4.5).abs() < 1e-12);
            assert!((bar.y - 4.5).abs() < 1e-12);
            assert!((bar.w - 7.0).abs() < 1e-12);
            assert!((bar.h - 7.0).abs() < 1e-12);
            assert!((bar.r - 3.5).abs() < 1e-12);
            let expected_alpha = if idx == 1 { 1.0 } else { 0.0 };
            assert!((bar.alpha - expected_alpha).abs() < 1e-12);
        }

        // morph_t <= 0.08 -> outer bars completely invisible before merging into dot
        let settled_outer = status_morph_bars(0.08, 0.5);
        assert_eq!(settled_outer[0].alpha, 0.0);
        assert_eq!(settled_outer[1].alpha, 1.0);
        assert_eq!(settled_outer[2].alpha, 0.0);

        // morph_t = 1.0, phase = 0.0 -> exact FigCraft Playing bar spread
        let play_bars = status_morph_bars(1.0, 0.0);
        assert!((play_bars[0].x - 1.5).abs() < 1e-12);
        assert!((play_bars[0].w - 3.0).abs() < 1e-12);
        assert!((play_bars[0].h - 8.0).abs() < 1e-3);
        assert!((play_bars[1].x - 6.5).abs() < 1e-12);
        assert!((play_bars[1].h - 13.0).abs() < 1e-3);
        assert!((play_bars[2].x - 11.5).abs() < 1e-12);
        assert!((play_bars[2].h - 6.0).abs() < 1e-3);
        for bar in play_bars {
            assert!((bar.r - 1.5).abs() < 1e-12);
            assert!((bar.alpha - 1.0).abs() < 1e-12);
        }

        // morph_t = 0.5 -> mid-morph converging state
        let mid_bars = status_morph_bars(0.5, 0.0);
        assert!(mid_bars[0].x > 1.5 && mid_bars[0].x < 4.5);
        assert!((mid_bars[0].w - 5.0).abs() < 1e-12);
        assert!((mid_bars[0].alpha - 0.75).abs() < 0.02);
        assert!((mid_bars[1].alpha - 1.0).abs() < 1e-12);
        assert!((mid_bars[2].alpha - 0.75).abs() < 0.02);
    }

    #[test]
    fn scrubber_geometry_interpolates_concentric_bloom() {
        let def = scrubber_geometry(0.0);
        assert_eq!(def.track_h, 3.0);
        assert_eq!(def.track_r, 1.5);
        assert!((def.track_alpha - 0.16).abs() < 1e-12);
        assert_eq!(def.thumb_r, 1.5);
        assert_eq!(def.thumb_alpha, 0.0);

        let hov = scrubber_geometry(1.0);
        assert_eq!(hov.track_h, 5.0);
        assert_eq!(hov.track_r, 2.5);
        assert!((hov.track_alpha - 0.24).abs() < 1e-12);
        assert_eq!(hov.thumb_r, 5.0);
        assert_eq!(hov.thumb_alpha, 1.0);

        let mid = scrubber_geometry(0.5);
        assert_eq!(mid.track_h, 4.0);
        assert_eq!(mid.thumb_r, 3.25);
        assert_eq!(mid.thumb_alpha, 0.5);
    }

    #[test]
    fn fullscreen_slide_geometry_interpolates_top_edge_and_opacity() {
        assert_eq!(fullscreen_slide_geometry(1.0), (6.0, 1.0));
        assert_eq!(fullscreen_slide_geometry(0.0), (-40.0, 0.0));
        let (mid_y, mid_op) = fullscreen_slide_geometry(0.5);
        assert!((mid_y - (-17.0)).abs() < 1e-12);
        assert!((mid_op - 0.5).abs() < 1e-12);
        assert_eq!(fullscreen_slide_geometry(1.5), (6.0, 1.0));
        assert_eq!(fullscreen_slide_geometry(-0.5), (-40.0, 0.0));
    }

    #[test]
    fn collapsed_pill_target_width_matches_flow_d_states() {
        assert_eq!(collapsed_pill_target_width(false, false, false), 224);
        assert_eq!(collapsed_pill_target_width(true, false, false), 224);
        assert_eq!(collapsed_pill_target_width(false, true, false), 224);
        assert_eq!(collapsed_pill_target_width(true, true, false), 288);
        assert_eq!(collapsed_pill_target_width(false, false, true), 264);
        assert_eq!(collapsed_pill_target_width(true, true, true), 288);
    }

    #[test]
    fn pill_cross_morph_opacity_fades_out_before_bento_cascade() {
        assert_eq!(pill_cross_morph_opacity(0.0), 1.0);
        assert!((pill_cross_morph_opacity(0.175) - 0.5).abs() < 1e-12);
        assert_eq!(pill_cross_morph_opacity(0.35), 0.0);
        assert_eq!(pill_cross_morph_opacity(1.0), 0.0);
        assert_eq!(pill_cross_morph_opacity(-0.1), 1.0);
    }

    #[test]
    fn format_next_phase_cta_uses_configured_minutes() {
        assert_eq!(format_next_phase_cta(TimerMode::Break, 5), "Start 5m Break");
        assert_eq!(format_next_phase_cta(TimerMode::Focus, 25), "Start 25m Focus");
        assert_eq!(format_next_phase_cta(TimerMode::Break, 180), "Start 180m Break");
        assert_eq!(format_next_phase_cta(TimerMode::Focus, 50), "Start 50m Focus");
    }

    #[test]
    fn timer_notification_body_reflects_mode_and_auto_transition() {
        assert_eq!(
            timer_notification_body(TimerMode::Focus, false, 5),
            "Focus complete! Ready for a 5m break."
        );
        assert_eq!(
            timer_notification_body(TimerMode::Focus, true, 10),
            "Focus complete! 10m break started."
        );
        assert_eq!(
            timer_notification_body(TimerMode::Break, false, 25),
            "Break over! Ready to focus."
        );
        assert_eq!(
            timer_notification_body(TimerMode::Break, true, 50),
            "Break over! 50m focus started."
        );
    }

    #[test]
    fn capslock_switch_and_rgb_interpolate_within_track_bounds() {
        assert_eq!(capslock_switch_thumb_x(-0.5), 9.0);
        assert_eq!(capslock_switch_thumb_x(0.0), 9.0);
        assert!((capslock_switch_thumb_x(0.5) - 19.0).abs() < 1e-12);
        assert_eq!(capslock_switch_thumb_x(1.0), 29.0);
        assert_eq!(capslock_switch_thumb_x(1.5), 29.0);

        let mid = lerp_rgb((0.0, 0.5, 1.0), (1.0, 1.0, 0.0), 0.5);
        assert!((mid.0 - 0.5).abs() < 1e-12);
        assert!((mid.1 - 0.75).abs() < 1e-12);
        assert!((mid.2 - 0.5).abs() < 1e-12);
    }

    #[test]
    fn pomodoro_bar_geometry_clamps_fill_and_tip_within_track() {
        assert_eq!(pomodoro_bar_geometry(160.0, 0.0), (0.0, 4.3));
        assert_eq!(pomodoro_bar_geometry(160.0, 0.0005), (0.0, 4.3));
        let (mid_w, mid_tip) = pomodoro_bar_geometry(160.0, 0.5);
        assert!((mid_w - 80.0).abs() < 1e-12);
        assert!((mid_tip - 80.0).abs() < 1e-12);
        let (full_w, full_tip) = pomodoro_bar_geometry(160.0, 1.0);
        assert!((full_w - 160.0).abs() < 1e-12);
        assert!((full_tip - 155.7).abs() < 1e-12);
    }

    #[test]
    fn matches_monitor_preference_by_index_or_connector() {
        let conns = [Some("DP-1"), Some("HDMI-1"), None];
        assert_eq!(match_monitor_index(&conns, "hdmi-1"), Some(1));
        assert_eq!(match_monitor_index(&conns, "0"), Some(0));
        assert_eq!(match_monitor_index(&conns, "2"), Some(2));
        assert_eq!(match_monitor_index(&conns, "3"), None);
        assert_eq!(match_monitor_index(&conns, "eDP-1"), None);
    }

    #[test]
    fn hud_volume_icon_state_maps_muted_and_three_wave_tiers() {
        assert_eq!(
            hud_volume_icon_state(50, true),
            HudBarIcon::Volume {
                waves: 0,
                muted: true
            }
        );
        assert_eq!(
            hud_volume_icon_state(0, false),
            HudBarIcon::Volume {
                waves: 0,
                muted: true
            }
        );
        assert_eq!(
            hud_volume_icon_state(1, false),
            HudBarIcon::Volume {
                waves: 1,
                muted: false
            }
        );
        assert_eq!(
            hud_volume_icon_state(34, false),
            HudBarIcon::Volume {
                waves: 1,
                muted: false
            }
        );
        assert_eq!(
            hud_volume_icon_state(35, false),
            HudBarIcon::Volume {
                waves: 2,
                muted: false
            }
        );
        assert_eq!(
            hud_volume_icon_state(69, false),
            HudBarIcon::Volume {
                waves: 2,
                muted: false
            }
        );
        assert_eq!(
            hud_volume_icon_state(70, false),
            HudBarIcon::Volume {
                waves: 3,
                muted: false
            }
        );
        assert_eq!(
            hud_volume_icon_state(100, false),
            HudBarIcon::Volume {
                waves: 3,
                muted: false
            }
        );
    }

    #[test]
    fn media_empty_overlay_opacity_cross_morphs_and_clamps() {
        assert_eq!(media_empty_overlay_opacity(0.0), 1.0);
        assert!((media_empty_overlay_opacity(0.35) - 0.65).abs() < 1e-12);
        assert_eq!(media_empty_overlay_opacity(1.0), 0.0);
        assert_eq!(media_empty_overlay_opacity(-0.5), 1.0);
        assert_eq!(media_empty_overlay_opacity(1.5), 0.0);
    }

    #[test]
    fn format_player_badge_truncates_long_names_before_switch_cue() {
        assert_eq!(format_player_badge("Spotify", false), "Spotify");
        assert_eq!(format_player_badge("Spotify", true), "Spotify ⇄");
        assert_eq!(
            format_player_badge("Chromium Web Browser", false),
            "Chromium Web …"
        );
        assert_eq!(
            format_player_badge("Chromium Web Browser", true),
            "Chromium W… ⇄"
        );
    }

    #[test]
    fn clock_and_cluster_are_mutually_exclusive() {
        let bat = |percent, state| BatteryInfo {
            present: true,
            percent,
            state,
            ..Default::default()
        };
        let wifi = |state| WifiInfo {
            present: true,
            enabled: state != WifiState::Off,
            state,
            ssid: None,
            strength: None,
            ipv4: None,
        };

        // Normal: Full battery + Connected Wi-Fi -> clock shown
        let r = evaluate_quiet_cluster(
            Some(bat(100, BatteryState::Full)),
            Some(wifi(WifiState::Connected)),
            false,
        );
        assert!(r.show_clock);
        assert!(!r.show_battery);
        assert!(!r.show_wifi);
        assert!(!r.next_low_hysteresis);

        // No hardware (desktop) -> clock shown
        let r = evaluate_quiet_cluster(None, None, false);
        assert!(r.show_clock);

        // Discharging 21% without prior hysteresis -> normal (clock)
        let r = evaluate_quiet_cluster(
            Some(bat(21, BatteryState::Discharging)),
            Some(wifi(WifiState::Connected)),
            false,
        );
        assert!(r.show_clock);
        assert!(!r.next_low_hysteresis);

        // Discharging 20% -> abnormal battery only, hysteresis armed
        let r = evaluate_quiet_cluster(
            Some(bat(20, BatteryState::Discharging)),
            Some(wifi(WifiState::Connected)),
            false,
        );
        assert!(!r.show_clock);
        assert!(r.show_battery);
        assert!(!r.show_wifi);
        assert!(r.next_low_hysteresis);

        // Hysteresis holds up to 25% while discharging, clears at 26%
        let r25 = evaluate_quiet_cluster(
            Some(bat(25, BatteryState::Discharging)),
            Some(wifi(WifiState::Connected)),
            true,
        );
        assert!(!r25.show_clock);
        assert!(r25.show_battery);
        assert!(r25.next_low_hysteresis);

        let r26 = evaluate_quiet_cluster(
            Some(bat(26, BatteryState::Discharging)),
            Some(wifi(WifiState::Connected)),
            true,
        );
        assert!(r26.show_clock);
        assert!(!r26.show_battery);
        assert!(!r26.next_low_hysteresis);

        // Charging -> abnormal; Full -> normal
        let r_chg = evaluate_quiet_cluster(Some(bat(50, BatteryState::Charging)), None, false);
        assert!(!r_chg.show_clock);
        assert!(r_chg.show_battery);

        // Wi-Fi Off / Limited / Disconnected -> abnormal Wi-Fi only
        for state in [WifiState::Off, WifiState::Limited, WifiState::Disconnected] {
            let rw = evaluate_quiet_cluster(
                Some(bat(80, BatteryState::Discharging)),
                Some(wifi(state)),
                false,
            );
            assert!(!rw.show_clock);
            assert!(!rw.show_battery);
            assert!(rw.show_wifi);
        }
    }

    #[test]
    fn escape_action_closes_popover_before_collapse() {
        assert_eq!(handle_escape_action(true), EscAction::ClosePopover);
        assert_eq!(handle_escape_action(false), EscAction::CollapseOrUnpin);
    }

    #[test]
    fn battery_fill_is_clamped() {
        assert_eq!(battery_fill_fraction(0), 0.0);
        assert_eq!(battery_fill_fraction(50), 0.5);
        assert_eq!(battery_fill_fraction(100), 1.0);
    }

    #[test]
    fn low_battery_tone_wins_over_charging() {
        assert_eq!(
            battery_tone(9, BatteryState::Charging),
            (0.937, 0.267, 0.267)
        );
        assert_eq!(
            battery_tone(20, BatteryState::Discharging),
            (0.961, 0.620, 0.043)
        );
    }

    #[test]
    fn battery_hud_fires_once_per_threshold() {
        let battery = |percent, state| BatteryInfo {
            present: true,
            percent,
            state,
            ..Default::default()
        };
        assert_eq!(
            battery_hud_event(
                Some(&battery(22, BatteryState::Discharging)),
                &battery(19, BatteryState::Discharging)
            ),
            Some(BatteryHud::Low(19))
        );
        assert_eq!(
            battery_hud_event(
                Some(&battery(19, BatteryState::Discharging)),
                &battery(17, BatteryState::Discharging)
            ),
            None
        );
        assert_eq!(
            battery_hud_event(
                Some(&battery(12, BatteryState::Discharging)),
                &battery(9, BatteryState::Discharging)
            ),
            Some(BatteryHud::Critical(9))
        );
        assert_eq!(
            battery_hud_event(
                Some(&battery(100, BatteryState::Charging)),
                &battery(100, BatteryState::Full)
            ),
            None
        );
        assert_eq!(
            battery_hud_event(
                Some(&battery(100, BatteryState::Full)),
                &battery(100, BatteryState::Discharging)
            ),
            Some(BatteryHud::Unplugged)
        );
    }

    #[test]
    fn keyboard_activation_uses_button_center_when_pointer_is_outside() {
        let rect = (100, 50, 24, 24);
        assert_eq!(resolve_activate_coords((500, 500), rect), (112, 62));
        assert_eq!(resolve_activate_coords((110, 60), rect), (110, 60));
    }

    #[test]
    fn tray_policy_keeps_three_or_uses_two_plus_overflow() {
        assert_eq!(tray_visible_policy(0), (0, 0));
        assert_eq!(tray_visible_policy(3), (3, 0));
        assert_eq!(tray_visible_policy(4), (2, 2));
        assert_eq!(tray_visible_policy(5), (2, 3));
    }

    #[test]
    fn clipboard_header_budget_is_exact() {
        assert_eq!(EXPANDED_WIDTH, 408);
        assert_eq!(EXPANDED_HEIGHT, 382);
        assert_eq!(4 + TOPBAR_HEIGHT + 2 + PAGE_BODY_HEIGHT + 6, EXPANDED_HEIGHT - 2);
        assert_eq!(clipboard_header_budget(), 364);
        // Top bar: 28(pin) + 28(bat) + 28(wifi) + 28(bt) + 1(hairline) + 88(tray: 3*28 + 2*2) <= 386
        assert_eq!(28 * 3 + 2 * 2, 88);
        const { assert!(28 + 28 + 28 + 28 + 1 + 88 <= PAGE_BODY_WIDTH); }
        assert_eq!(tray_slot_width(0), 0);
        assert_eq!(tray_slot_width(1), 28);
        assert_eq!(tray_slot_width(2), 58);
        assert_eq!(tray_slot_width(3), 88);
    }

    #[test]
    fn tray_filter_hides_notch_and_redundant_blueman_when_bt_active() {
        let mk = |id: &str| TrayItem {
            key: format!("k:{id}"),
            id: id.to_string(),
            title: id.to_string(),
            status: "Active".to_string(),
            icon: None,
            icon_theme_path: None,
            item_is_menu: false,
        };
        assert!(!tray_item_visible(&mk("com.notch.linux"), false));
        assert!(tray_item_visible(&mk("blueman"), false));
        assert!(!tray_item_visible(&mk("blueman"), true));
        assert!(tray_item_visible(&mk("nm-applet"), true));
    }

    #[test]
    fn wifi_hud_does_not_fire_on_every_strength_tick() {
        let wifi = |state, strength| WifiInfo {
            present: true,
            enabled: true,
            state,
            ssid: Some("Home".into()),
            strength: Some(strength),
            ipv4: None,
        };
        assert_eq!(
            wifi_hud_event(
                Some(&wifi(WifiState::Connected, 80)),
                &wifi(WifiState::Connected, 70)
            ),
            None
        );
        assert_eq!(
            wifi_hud_event(
                Some(&wifi(WifiState::Connected, 80)),
                &wifi(WifiState::Off, 0)
            ),
            Some(WifiHud::Off)
        );
    }
}
