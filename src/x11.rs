use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use async_channel::{Receiver, Sender};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ConfigureWindowAux, ConnectionExt, GrabMode, InputFocus,
    MapState, ModMask, StackMode,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
}

fn intern(conn: &impl Connection, name: &[u8]) -> Option<u32> {
    conn.intern_atom(false, name).ok()?.reply().ok().map(|r| r.atom)
}

/// Marks the X11 window `override_redirect = true` before mapping so the WM
/// never overrides its `(x, y)` coordinates or lowers it behind normal windows.
pub fn prepare_dock_window(xid: u32, width: i32, mon: MonitorRect) {
    let Ok((conn, _)) = x11rb::connect(None) else {
        return;
    };
    let _ = conn.change_window_attributes(
        xid,
        &ChangeWindowAttributesAux::new().override_redirect(1),
    );
    let x = mon.x + (mon.width - width) / 2;
    let y = mon.y;
    let _ = conn.configure_window(
        xid,
        &ConfigureWindowAux::new()
            .x(x)
            .y(y)
            .stack_mode(StackMode::ABOVE),
    );
    let _ = conn.flush();
}

/// Unmaps from WM management, sets `override_redirect = true`, positions at
/// top-center `(x, y)` with `StackMode::ABOVE`, and remaps directly on X11.
pub fn configure_notch_window(xid: u32, width: i32, height: i32, mon: MonitorRect) {
    let Ok((conn, _)) = x11rb::connect(None) else {
        return;
    };
    let x = mon.x + (mon.width - width) / 2;
    let y = mon.y;
    let _ = conn.unmap_window(xid);
    let _ = conn.change_window_attributes(
        xid,
        &ChangeWindowAttributesAux::new().override_redirect(1),
    );
    let _ = conn.configure_window(
        xid,
        &ConfigureWindowAux::new()
            .x(x)
            .y(y)
            .width(width as u32)
            .height(height as u32)
            .stack_mode(StackMode::ABOVE),
    );
    let _ = conn.map_window(xid);
    let _ = conn.flush();
}

/// Gives X11 keyboard focus to `xid` (needed for `override_redirect` windows).
pub fn focus_notch_window(xid: u32) {
    let Ok((conn, _)) = x11rb::connect(None) else {
        return;
    };
    let _ = conn.set_input_focus(InputFocus::POINTER_ROOT, xid, x11rb::CURRENT_TIME);
    let _ = conn.flush();
}

/// Returns the currently active X11 window (`_NET_ACTIVE_WINDOW`), if any.
pub fn active_window() -> Option<u32> {
    let (conn, screen_num) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[screen_num].root;
    let net_active = intern(&conn, b"_NET_ACTIVE_WINDOW")?;
    let reply = conn
        .get_property(false, root, net_active, AtomEnum::WINDOW, 0, 1)
        .ok()?
        .reply()
        .ok()?;
    reply
        .value32()
        .and_then(|mut it| it.next())
        .filter(|&w| w != 0)
}

/// Returns `true` if `xid` currently holds X11 keyboard input focus.
pub fn has_input_focus(xid: u32) -> bool {
    let Ok((conn, _)) = x11rb::connect(None) else {
        return false;
    };
    conn.get_input_focus()
        .ok()
        .and_then(|c| c.reply().ok())
        .is_some_and(|r| r.focus == xid)
}

/// Restores X11 keyboard input focus to `prev_xid` if still viewable, or falls
/// back to `InputFocus::POINTER_ROOT` on the root window.
pub fn restore_input_focus(prev_xid: Option<u32>) {
    let Ok((conn, screen_num)) = x11rb::connect(None) else {
        return;
    };
    let root = conn.setup().roots[screen_num].root;
    let target = prev_xid
        .filter(|&id| {
            id != 0
                && conn
                    .get_window_attributes(id)
                    .ok()
                    .and_then(|c| c.reply().ok())
                    .is_some_and(|attrs| attrs.map_state == MapState::VIEWABLE)
        })
        .unwrap_or(root);
    let _ = conn.set_input_focus(InputFocus::POINTER_ROOT, target, x11rb::CURRENT_TIME);
    let _ = conn.flush();
}

const XK_N_LOWER: u32 = 0x006e;
const XK_N_UPPER: u32 = 0x004e;

fn find_keycode_for_keysyms(
    min_keycode: u8,
    keysyms_per_keycode: u8,
    keysyms: &[u32],
    targets: &[u32],
) -> Option<u8> {
    let stride = keysyms_per_keycode as usize;
    if stride == 0 {
        return None;
    }
    for (idx, chunk) in keysyms.chunks(stride).enumerate() {
        if chunk.iter().any(|sym| targets.contains(sym)) {
            return u8::try_from(min_keycode as usize + idx).ok();
        }
    }
    None
}

fn try_grab_combo(conn: &RustConnection, root: u32, keycode: u8, base_mods: ModMask) -> bool {
    let lock_variants = [
        base_mods,
        base_mods | ModMask::M2,
        base_mods | ModMask::LOCK,
        base_mods | ModMask::M2 | ModMask::LOCK,
    ];
    let mut grabbed = Vec::new();
    for mods in lock_variants {
        let Ok(cookie) = conn.grab_key(
            false,
            root,
            mods,
            keycode,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
        ) else {
            for prev in grabbed {
                let _ = conn.ungrab_key(keycode, root, prev);
            }
            let _ = conn.flush();
            return false;
        };
        if cookie.check().is_err() {
            for prev in grabbed {
                let _ = conn.ungrab_key(keycode, root, prev);
            }
            let _ = conn.flush();
            return false;
        }
        grabbed.push(mods);
    }
    let _ = conn.flush();
    true
}

/// Spawns a background X11 listener for `Super+N` (falling back to `Ctrl+Alt+N`).
/// Updates `hotkey_available` and calls `on_status_change` if grabbing fails.
pub fn spawn_global_hotkey_listener(
    hotkey_available: Arc<AtomicBool>,
    on_status_change: Arc<dyn Fn() + Send + Sync>,
) -> Receiver<()> {
    let (tx, rx) = async_channel::unbounded();
    std::thread::spawn(move || run_hotkey_loop(tx, hotkey_available, on_status_change));
    rx
}

fn run_hotkey_loop(
    tx: Sender<()>,
    hotkey_available: Arc<AtomicBool>,
    on_status_change: Arc<dyn Fn() + Send + Sync>,
) {
    let Ok((conn, screen_num)) = x11rb::connect(None) else {
        hotkey_available.store(false, Ordering::Relaxed);
        on_status_change();
        return;
    };
    let setup = conn.setup();
    let root = setup.roots[screen_num].root;
    let min_kc = setup.min_keycode;
    let max_kc = setup.max_keycode;
    let count = max_kc.saturating_sub(min_kc).saturating_add(1);

    let Ok(map_cookie) = conn.get_keyboard_mapping(min_kc, count) else {
        hotkey_available.store(false, Ordering::Relaxed);
        on_status_change();
        return;
    };
    let Ok(map) = map_cookie.reply() else {
        hotkey_available.store(false, Ordering::Relaxed);
        on_status_change();
        return;
    };
    let Some(keycode) = find_keycode_for_keysyms(
        min_kc,
        map.keysyms_per_keycode,
        &map.keysyms,
        &[XK_N_LOWER, XK_N_UPPER],
    ) else {
        hotkey_available.store(false, Ordering::Relaxed);
        on_status_change();
        return;
    };

    let grabbed = try_grab_combo(&conn, root, keycode, ModMask::M4)
        || try_grab_combo(&conn, root, keycode, ModMask::CONTROL | ModMask::M1);
    if !grabbed {
        hotkey_available.store(false, Ordering::Relaxed);
        on_status_change();
        return;
    }

    while let Ok(event) = conn.wait_for_event() {
        if let Event::KeyPress(ev) = event {
            if ev.detail == keycode && tx.send_blocking(()).is_err() {
                break;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn rects_intersect(ax: i32, ay: i32, aw: i32, ah: i32, bx: i32, by: i32, bw: i32, bh: i32) -> bool {
    aw > 0
        && ah > 0
        && bw > 0
        && bh > 0
        && ax < bx + bw
        && ax + aw > bx
        && ay < by + bh
        && ay + ah > by
}

pub struct FullscreenMonitor {
    conn: RustConnection,
    root: u32,
    net_active: u32,
    net_wm_state: u32,
    fullscreen: u32,
}

impl FullscreenMonitor {
    pub fn connect() -> Option<Self> {
        let (conn, screen_num) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots[screen_num].root;
        let net_active = intern(&conn, b"_NET_ACTIVE_WINDOW")?;
        let net_wm_state = intern(&conn, b"_NET_WM_STATE")?;
        let fullscreen = intern(&conn, b"_NET_WM_STATE_FULLSCREEN")?;
        Some(Self {
            conn,
            root,
            net_active,
            net_wm_state,
            fullscreen,
        })
    }

    /// Pointer position in root/screen coordinates.
    pub fn pointer_root(&self) -> Option<(i32, i32)> {
        let reply = self.conn.query_pointer(self.root).ok()?.reply().ok()?;
        Some((reply.root_x as i32, reply.root_y as i32))
    }

    /// Root/screen origin of an X11 window.
    pub fn window_origin(&self, xid: u32) -> Option<(i32, i32)> {
        let trans = self
            .conn
            .translate_coordinates(xid, self.root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        Some((trans.dst_x as i32, trans.dst_y as i32))
    }

    /// Ensures `xid` has `override_redirect = true` and sits at top-center `(x, y)` on `mon`.
    pub fn ensure_top_center(&self, xid: u32, width: i32, height: i32, mon: MonitorRect) {
        let Ok(attrs_cookie) = self.conn.get_window_attributes(xid) else {
            return;
        };
        let Ok(attrs) = attrs_cookie.reply() else {
            return;
        };

        let expected_x = mon.x + (mon.width - width) / 2;
        let expected_y = mon.y;

        if !attrs.override_redirect {
            configure_notch_window(xid, width, height, mon);
            return;
        }

        let Ok(trans_cookie) = self.conn.translate_coordinates(xid, self.root, 0, 0) else {
            return;
        };
        if let Ok(trans) = trans_cookie.reply() {
            if (trans.dst_x as i32 - expected_x).abs() > 2
                || (trans.dst_y as i32 - expected_y).abs() > 2
            {
                let _ = self.conn.configure_window(
                    xid,
                    &ConfigureWindowAux::new()
                        .x(expected_x)
                        .y(expected_y)
                        .width(width as u32)
                        .height(height as u32)
                        .stack_mode(StackMode::ABOVE),
                );
                let _ = self.conn.flush();
            }
        }
    }

    /// Returns the currently active X11 window (`_NET_ACTIVE_WINDOW`) using the persistent connection.
    pub fn active_window(&self) -> Option<u32> {
        let reply = self
            .conn
            .get_property(false, self.root, self.net_active, AtomEnum::WINDOW, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        reply
            .value32()
            .and_then(|mut it| it.next())
            .filter(|&w| w != 0)
    }

    /// Gives X11 keyboard focus to `xid` using the persistent connection.
    pub fn focus_window(&self, xid: u32) {
        let _ = self
            .conn
            .set_input_focus(InputFocus::POINTER_ROOT, xid, x11rb::CURRENT_TIME);
        let _ = self.conn.flush();
    }

    /// Returns `true` if `xid` currently holds X11 keyboard input focus.
    pub fn has_input_focus(&self, xid: u32) -> bool {
        self.conn
            .get_input_focus()
            .ok()
            .and_then(|c| c.reply().ok())
            .is_some_and(|r| r.focus == xid)
    }

    /// Restores X11 keyboard input focus to `prev_xid` if still viewable, else root.
    pub fn restore_input_focus(&self, prev_xid: Option<u32>) {
        let target = prev_xid
            .filter(|&id| {
                id != 0
                    && self
                        .conn
                        .get_window_attributes(id)
                        .ok()
                        .and_then(|c| c.reply().ok())
                        .is_some_and(|attrs| attrs.map_state == MapState::VIEWABLE)
            })
            .unwrap_or(self.root);
        let _ = self
            .conn
            .set_input_focus(InputFocus::POINTER_ROOT, target, x11rb::CURRENT_TIME);
        let _ = self.conn.flush();
    }

    /// Returns true if the currently focused X11 window (excluding `own_xid`) is fullscreen
    /// on `mon` (or on any monitor if `mon` is `None`).
    pub fn is_active_window_fullscreen(&self, own_xid: u32, mon: Option<MonitorRect>) -> bool {
        let Ok(cookie) =
            self.conn
                .get_property(false, self.root, self.net_active, AtomEnum::WINDOW, 0, 1)
        else {
            return false;
        };
        let Ok(reply) = cookie.reply() else {
            return false;
        };

        let Some(active_win) = reply.value32().and_then(|mut it| it.next()) else {
            return false;
        };

        if active_win == 0 || active_win == own_xid {
            return false;
        }

        let Ok(state_cookie) = self.conn.get_property(
            false,
            active_win,
            self.net_wm_state,
            AtomEnum::ATOM,
            0,
            32,
        ) else {
            return false;
        };
        let Ok(state_reply) = state_cookie.reply() else {
            return false;
        };

        let has_fullscreen = state_reply
            .value32()
            .map(|mut it| it.any(|atom| atom == self.fullscreen))
            .unwrap_or(false);
        if !has_fullscreen {
            return false;
        }

        let Some(m) = mon else {
            return true;
        };
        let Ok(geom_cookie) = self.conn.get_geometry(active_win) else {
            return true;
        };
        let Ok(trans_cookie) = self.conn.translate_coordinates(active_win, self.root, 0, 0) else {
            return true;
        };
        let (Ok(geom), Ok(trans)) = (geom_cookie.reply(), trans_cookie.reply()) else {
            return true;
        };
        rects_intersect(
            trans.dst_x as i32,
            trans.dst_y as i32,
            geom.width as i32,
            geom.height as i32,
            m.x,
            m.y,
            m.width,
            40,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_keycode_from_keyboard_mapping() {
        // min_keycode = 55, stride = 2:
        // keycode 55 -> [0x0061 ('a'), 0x0041 ('A')]
        // keycode 56 -> [0x0062 ('b'), 0x0042 ('B')]
        // keycode 57 -> [0x006e ('n'), 0x004e ('N')]
        let keysyms = vec![0x0061, 0x0041, 0x0062, 0x0042, 0x006e, 0x004e];
        assert_eq!(
            find_keycode_for_keysyms(55, 2, &keysyms, &[XK_N_LOWER, XK_N_UPPER]),
            Some(57)
        );
        assert_eq!(
            find_keycode_for_keysyms(55, 2, &keysyms, &[0x007a]),
            None
        );
    }

    #[test]
    fn intersects_fullscreen_window_only_on_matching_monitor() {
        // Window fills monitor 0 (0,0 1920x1080)
        assert!(rects_intersect(0, 0, 1920, 1080, 0, 0, 1920, 40));
        // Notch sits on monitor 1 (1920,0 2560x40) -> no false hide!
        assert!(!rects_intersect(0, 0, 1920, 1080, 1920, 0, 2560, 40));
        // Fullscreen window on monitor 1 intersects monitor 1
        assert!(rects_intersect(1920, 0, 2560, 1440, 1920, 0, 2560, 40));
    }
}
