use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::ShortcutState;
use tauri_plugin_notification::NotificationExt;

use crate::state::AppState;
use crate::window::{self, ShortcutAction};

fn is_expanded(app: &AppHandle) -> bool {
    app.state::<AppState>()
        .expanded
        .load(std::sync::atomic::Ordering::SeqCst)
}

fn is_focused(app: &AppHandle) -> bool {
    app.get_webview_window("notch")
        .and_then(|window| window.is_focused().ok())
        .unwrap_or(false)
}

fn focus_window(app: &AppHandle) {
    if activate_via_x11().is_ok() {
        return;
    }
    if let Some(window) = app.get_webview_window("notch") {
        let _ = window.set_focus();
    }
}

fn activate_via_x11() -> Result<(), Box<dyn std::error::Error>> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask};

    let (connection, screen_number) = x11rb::rust_connection::RustConnection::connect(None)?;
    let root = connection.setup().roots[screen_number].root;
    let pid_atom = connection.intern_atom(false, b"_NET_WM_PID")?.reply()?.atom;
    let client_list_atom = connection
        .intern_atom(false, b"_NET_CLIENT_LIST")?
        .reply()?
        .atom;

    let mut target = None;
    if let Ok(cookie) =
        connection.get_property(false, root, client_list_atom, AtomEnum::WINDOW, 0, 1024)
    {
        if let Ok(list) = cookie.reply() {
            if let Some(windows) = list.value32() {
                for window in windows {
                    let property = connection
                        .get_property(false, window, pid_atom, AtomEnum::CARDINAL, 0, 1)?
                        .reply()?;
                    if property.value32().and_then(|mut values| values.next())
                        == Some(std::process::id())
                    {
                        target = Some(window);
                        break;
                    }
                }
            }
        }
    }

    if target.is_none() {
        let tree = connection.query_tree(root)?.reply()?;
        for window in tree.children {
            let property = connection
                .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 1024)?
                .reply()?;
            let bytes = property.value;
            if bytes.windows(5).any(|chunk| chunk == b"notch") {
                target = Some(window);
                break;
            }
        }
    }

    let Some(window) = target else {
        return Err("notch window not found".into());
    };

    let atom = connection
        .intern_atom(false, b"_NET_ACTIVE_WINDOW")?
        .reply()?
        .atom;
    let event = ClientMessageEvent::new(32, window, atom, [2, 0, 0, 0, 0]);
    connection.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        event,
    )?;
    connection.flush()?;
    Ok(())
}

fn expand_and_focus(app: &AppHandle, open_chat: bool) {
    let _ = window::set_expanded(app, true);
    focus_window(app);
    if open_chat {
        let _ = app.emit("notch://focus-chat", ());
    }
}

pub fn show_existing(app: &AppHandle) {
    expand_and_focus(app, true);
}

pub fn handle_toggle(app: &AppHandle) {
    let expanded = is_expanded(app);
    let focused = is_focused(app);
    let action = window::shortcut_action(expanded, focused);
    match action {
        ShortcutAction::Expand => expand_and_focus(app, true),
        ShortcutAction::Refocus => {
            focus_window(app);
            let _ = app.emit("notch://focus-chat", ());
        }
        ShortcutAction::Collapse => {
            let _ = window::set_expanded(app, false);
        }
    }
}

pub fn register_shortcut(app: &AppHandle) {
    let builder =
        match tauri_plugin_global_shortcut::Builder::new().with_shortcuts(["ctrl+shift+space"]) {
            Ok(builder) => builder,
            Err(error) => {
                eprintln!("notch: could not prepare the global shortcut: {error}");
                return;
            }
        };

    let plugin = builder
        .with_handler(|app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                handle_toggle(app);
            }
        })
        .build();

    if let Err(error) = app.plugin(plugin) {
        eprintln!("notch: could not register the global shortcut: {error}");
    }
}

pub fn setup_tray(app: &AppHandle) -> Result<(), String> {
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| "no application icon is available for the tray".to_string())?;

    let open = MenuItem::with_id(app, "open", "Open", true, None::<&str>)
        .map_err(|error| error.to_string())?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)
        .map_err(|error| error.to_string())?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)
        .map_err(|error| error.to_string())?;
    let menu =
        Menu::with_items(app, &[&open, &settings, &quit]).map_err(|error| error.to_string())?;

    TrayIconBuilder::with_id("notch-tray")
        .icon(icon)
        .tooltip("Notch")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => expand_and_focus(app, false),
            "settings" => {
                expand_and_focus(app, false);
                let _ = app.emit("notch://open-settings", ());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                handle_toggle(tray.app_handle());
            }
        })
        .build(app)
        .map_err(|error| error.to_string())?;

    Ok(())
}

pub fn apply_autostart(app: &AppHandle) {
    if cfg!(debug_assertions) {
        log::info!("autostart skipped in dev");
        return;
    }

    let enabled = app
        .state::<AppState>()
        .config
        .lock()
        .map(|config| config.launch_at_login)
        .unwrap_or(true);

    use tauri_plugin_autostart::ManagerExt;
    let manager = app.autolaunch();
    let result = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    if let Err(error) = result {
        eprintln!("notch: could not apply autostart: {error}");
    }
}

pub fn warn_if_wayland(app: &AppHandle) {
    let wayland = std::env::var("XDG_SESSION_TYPE")
        .map(|value| value == "wayland")
        .unwrap_or(false)
        || std::env::var_os("WAYLAND_DISPLAY").is_some();

    if !wayland {
        return;
    }

    log::warn!("Notch is running on Wayland; window pinning may not work.");
    if let Err(error) = app
        .notification()
        .builder()
        .title("Notch")
        .body("Notch is built for X11 — window pinning may not work on Wayland.")
        .show()
    {
        eprintln!("notch: could not show the Wayland warning: {error}");
    }
}
