use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64};

use rusqlite::Connection;
use tauri::{AppHandle, Manager};
use tokio_util::sync::CancellationToken;

use crate::chat::actions::PendingActions;
use crate::config::ConfigFile;
use crate::models_cache::ModelsCache;

pub struct AppState {
    pub expanded: AtomicBool,
    pub anim_epoch: AtomicU64,
    pub blur_epoch: AtomicU64,
    pub config_path: PathBuf,
    pub config: Mutex<ConfigFile>,
    pub db: Mutex<Connection>,
    pub http: reqwest::Client,
    pub streaming: AtomicBool,
    pub chat_cancel: Mutex<Option<CancellationToken>>,
    pub pending_actions: PendingActions,
    pub models_cache: Mutex<Option<ModelsCache>>,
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
        let http = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(10))
            .build()
            .map_err(|e| format!("could not create the HTTP client: {e}"))?;

        Ok(Self {
            expanded: AtomicBool::new(false),
            anim_epoch: AtomicU64::new(0),
            blur_epoch: AtomicU64::new(0),
            config_path,
            config: Mutex::new(config),
            db: Mutex::new(db),
            http,
            streaming: AtomicBool::new(false),
            chat_cancel: Mutex::new(None),
            pending_actions: PendingActions::default(),
            models_cache: Mutex::new(None),
        })
    }
}
