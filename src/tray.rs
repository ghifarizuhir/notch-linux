use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use async_channel::Sender;
use ksni::menu::{CheckmarkItem, StandardItem};
use ksni::{Icon, MenuItem, Tray, TrayService};

#[derive(Debug, Clone, Copy)]
pub enum TrayCommand {
    ToggleVisible,
    ToggleHoverExpand,
    ToggleAutostart,
    CycleMonitor,
    ClearClipboard,
    Quit,
}

struct NotchTray {
    tx: Sender<TrayCommand>,
    hover_expand: Arc<AtomicBool>,
    autostart: Arc<AtomicBool>,
    hotkey_ok: Arc<AtomicBool>,
}

impl Tray for NotchTray {
    fn id(&self) -> String {
        "com.notch.linux".to_string()
    }

    fn title(&self) -> String {
        "Notch".to_string()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        // Minimal 16x16 ARGB32 pill icon so it always renders without external icon files.
        let size = 16i32;
        let mut data = vec![0u8; (size * size * 4) as usize];
        for y in 4..12 {
            for x in 1..15 {
                let is_corner = (y == 4 || y == 11) && (x == 1 || x == 14);
                if !is_corner {
                    let idx = ((y * size + x) * 4) as usize;
                    // ARGB in network byte order (A, R, G, B)
                    data[idx] = 255;
                    data[idx + 1] = 235;
                    data[idx + 2] = 240;
                    data[idx + 3] = 250;
                }
            }
        }
        vec![Icon {
            width: size,
            height: size,
            data,
        }]
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let toggle_label = if self.hotkey_ok.load(Ordering::Relaxed) {
            "Show / Hide Notch".to_string()
        } else {
            "Show / Hide Notch (Hotkey unavailable)".to_string()
        };
        vec![
            MenuItem::Standard(StandardItem {
                label: toggle_label,
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.tx.send_blocking(TrayCommand::ToggleVisible);
                }),
                ..Default::default()
            }),
            MenuItem::Checkmark(CheckmarkItem {
                label: "Hover to Expand".to_string(),
                checked: self.hover_expand.load(Ordering::Relaxed),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.tx.send_blocking(TrayCommand::ToggleHoverExpand);
                }),
                ..Default::default()
            }),
            MenuItem::Checkmark(CheckmarkItem {
                label: "Start on Login".to_string(),
                checked: self.autostart.load(Ordering::Relaxed),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.tx.send_blocking(TrayCommand::ToggleAutostart);
                }),
                ..Default::default()
            }),
            MenuItem::Standard(StandardItem {
                label: "Switch Monitor".to_string(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.tx.send_blocking(TrayCommand::CycleMonitor);
                }),
                ..Default::default()
            }),
            MenuItem::Standard(StandardItem {
                label: "Clear Clipboard".to_string(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.tx.send_blocking(TrayCommand::ClearClipboard);
                }),
                ..Default::default()
            }),
            MenuItem::Separator,
            MenuItem::Standard(StandardItem {
                label: format!("Notch v{}", env!("CARGO_PKG_VERSION")),
                enabled: false,
                ..Default::default()
            }),
            MenuItem::Standard(StandardItem {
                label: "Quit".to_string(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.tx.send_blocking(TrayCommand::Quit);
                }),
                ..Default::default()
            }),
        ]
    }
}

pub fn spawn_tray(
    tx: Sender<TrayCommand>,
    hover_expand: Arc<AtomicBool>,
    autostart: Arc<AtomicBool>,
    hotkey_ok: Arc<AtomicBool>,
) -> Arc<dyn Fn() + Send + Sync> {
    let service = TrayService::new(NotchTray {
        tx,
        hover_expand,
        autostart,
        hotkey_ok,
    });
    let handle = service.handle();
    service.spawn();
    Arc::new(move || {
        handle.update(|_| {});
    })
}
