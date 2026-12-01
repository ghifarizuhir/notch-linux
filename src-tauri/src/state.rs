use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Mutex;

use rusqlite::Connection;
use tauri::{AppHandle, Manager};

use crate::config::ConfigFile;

pub struct AppState {
    pub expanded: AtomicBool,
    pub anim_epoch: AtomicU64,
    pub config_path: PathBuf,
    pub config: Mutex<ConfigFile>,
    pub db: Mutex<Connection>,
}

impl AppState {
    pub fn load(app: &AppHandle) -> Result<Self, String> {
        let config_path = crate::config::config_path(app)?;
        let config = crate::config::load_or_default(&config_path)?;

        let data_dir = app
            .path()
            .app_data_dir()
            .map_err(|e| format!("could not resolve the data directory: {e}"))?;
        std::fs::create_dir_all(&data_dir)
            .map_err(|e| format!("could not create the data directory: {e}"))?;
        let db = crate::db::open(&data_dir.join("notch.db"))?;

        Ok(Self {
            expanded: AtomicBool::new(false),
            anim_epoch: AtomicU64::new(0),
            config_path,
            config: Mutex::new(config),
            db: Mutex::new(db),
        })
    }
}
