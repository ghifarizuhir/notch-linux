use std::sync::atomic::Ordering;
use std::time::Duration;

use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Position, Size};

use crate::state::AppState;

pub const COLLAPSED_WIDTH: f64 = 224.0;
pub const COLLAPSED_HEIGHT: f64 = 60.0;
pub const EXPANDED_WIDTH: f64 = 484.0;
pub const EXPANDED_HEIGHT: f64 = 624.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, serde::Serialize)]
struct NotchState {
    expanded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutAction {
    Expand,
    Collapse,
    Refocus,
}

pub fn shortcut_action(expanded: bool, focused: bool) -> ShortcutAction {
    if !expanded {
        ShortcutAction::Expand
    } else if focused {
        ShortcutAction::Collapse
    } else {
        ShortcutAction::Refocus
    }
}

/// Re-apply the current geometry without animating, e.g. after a scale change.
pub fn reapply(app: &AppHandle, expanded: bool) -> Result<(), String> {
    let window = app
        .get_webview_window("notch")
        .ok_or_else(|| "notch window is missing".to_string())?;
    let width = monitor_logical_width(&window)?;
    apply_geometry(&window, geometry(width, expanded))
}

pub fn geometry(monitor_logical_width: f64, expanded: bool) -> Geometry {
    let (width, height) = if expanded {
        (EXPANDED_WIDTH, EXPANDED_HEIGHT)
    } else {
        (COLLAPSED_WIDTH, COLLAPSED_HEIGHT)
    };
    Geometry {
        x: (monitor_logical_width - width) / 2.0,
        y: 0.0,
        width,
        height,
    }
}

fn monitor_logical_width(window: &tauri::WebviewWindow) -> Result<f64, String> {
    let monitor = window
        .current_monitor()
        .map_err(|e| format!("could not read the current monitor: {e}"))?
        .ok_or_else(|| "no monitor is attached".to_string())?;
    Ok(monitor.size().width as f64 / monitor.scale_factor())
}

fn logical_geometry(window: &tauri::WebviewWindow) -> Result<Geometry, String> {
    let scale = window
        .scale_factor()
        .map_err(|e| format!("could not read the scale factor: {e}"))?;
    let size = window
        .outer_size()
        .map_err(|e| format!("could not read the window size: {e}"))?;
    let position = window
        .outer_position()
        .map_err(|e| format!("could not read the window position: {e}"))?;

    Ok(Geometry {
        x: position.x as f64 / scale,
        y: position.y as f64 / scale,
        width: size.width as f64 / scale,
        height: size.height as f64 / scale,
    })
}

fn apply_geometry(window: &tauri::WebviewWindow, geometry: Geometry) -> Result<(), String> {
    window
        .set_size(Size::Logical(LogicalSize::new(
            geometry.width,
            geometry.height,
        )))
        .map_err(|e| format!("could not resize the notch: {e}"))?;
    window
        .set_position(Position::Logical(LogicalPosition::new(
            geometry.x, geometry.y,
        )))
        .map_err(|e| format!("could not position the notch: {e}"))?;
    Ok(())
}

/// Position the window at the top center and show it for the first time.
pub fn init_window(app: &AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("notch")
        .ok_or_else(|| "notch window is missing".to_string())?;
    let width = monitor_logical_width(&window)?;
    apply_geometry(&window, geometry(width, false))?;

    if let Err(error) = window.set_visible_on_all_workspaces(true) {
        eprintln!("notch: could not stick the window to all workspaces: {error}");
    }

    window
        .show()
        .map_err(|e| format!("could not show the notch: {e}"))?;

    // Apply again after mapping: GTK may allocate the webview's natural size
    // on the first show, ignoring the pre-show geometry.
    apply_geometry(&window, geometry(width, false))?;

    Ok(())
}

/// Expand or collapse the notch. Returns immediately; the resize is animated.
pub fn set_expanded(app: &AppHandle, expanded: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    if state.expanded.load(Ordering::SeqCst) == expanded {
        let _ = app.emit("notch://state", NotchState { expanded });
        return Ok(());
    }

    let window = app
        .get_webview_window("notch")
        .ok_or_else(|| "notch window is missing".to_string())?;
    let monitor_width = monitor_logical_width(&window)?;
    let from = logical_geometry(&window)?;
    let to = geometry(monitor_width, expanded);

    let epoch = state.anim_epoch.fetch_add(1, Ordering::SeqCst) + 1;
    state.expanded.store(expanded, Ordering::SeqCst);
    let _ = app.emit("notch://state", NotchState { expanded });

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        for step in 1..=10u32 {
            if app.state::<AppState>().anim_epoch.load(Ordering::SeqCst) != epoch {
                return;
            }

            let t = step as f64 / 10.0;
            let eased = 1.0 - (1.0 - t).powi(3);
            let frame = Geometry {
                x: from.x + (to.x - from.x) * eased,
                y: from.y + (to.y - from.y) * eased,
                width: from.width + (to.width - from.width) * eased,
                height: from.height + (to.height - from.height) * eased,
            };
            let _ = apply_geometry(&window, frame);

            if step < 10 {
                tokio::time::sleep(Duration::from_millis(15)).await;
            }
        }
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_collapsed_pill_on_the_screen() {
        assert_eq!(
            geometry(1440.0, false),
            Geometry {
                x: 608.0,
                y: 0.0,
                width: 224.0,
                height: 60.0
            }
        );
    }

    #[test]
    fn centers_expanded_panel_with_fractional_offset() {
        let g = geometry(1439.0, true);
        assert_eq!((g.x, g.y, g.width, g.height), (477.5, 0.0, 484.0, 624.0));
    }

    #[test]
    fn shortcut_expands_when_hidden_and_refocuses_when_open_elsewhere() {
        assert_eq!(shortcut_action(false, false), ShortcutAction::Expand);
        assert_eq!(shortcut_action(true, false), ShortcutAction::Refocus);
        assert_eq!(shortcut_action(true, true), ShortcutAction::Collapse);
    }
}
