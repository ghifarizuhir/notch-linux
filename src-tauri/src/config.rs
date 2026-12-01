use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ConfigFile {
    pub api_key: Option<String>,
    pub model: String,
    pub launch_at_login: bool,
    pub hotkey: String,
    pub last_tab: String,
}

impl Default for ConfigFile {
    fn default() -> Self {
        Self {
            api_key: None,
            model: "anthropic/claude-haiku-5.5".to_string(),
            launch_at_login: true,
            hotkey: "Ctrl+Shift+Space".to_string(),
            last_tab: "chat".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicConfig {
    pub has_key: bool,
    pub model: String,
    pub launch_at_login: bool,
    pub hotkey: String,
    pub last_tab: String,
}

pub fn load_or_default(path: &Path) -> Result<ConfigFile, String> {
    match std::fs::read_to_string(path) {
        Ok(contents) => match serde_json::from_str(&contents) {
            Ok(config) => Ok(config),
            Err(error) => {
                let backup = path.with_extension("json.bak");
                let _ = std::fs::rename(path, &backup);
                eprintln!(
                    "notch: config was invalid ({error}); backed it up to {} and using defaults",
                    backup.display()
                );
                Ok(ConfigFile::default())
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(ConfigFile::default()),
        Err(error) => Err(format!("could not read {}: {error}", path.display())),
    }
}

pub fn save(path: &Path, config: &ConfigFile) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    let parent = path
        .parent()
        .ok_or_else(|| format!("{} has no parent directory", path.display()))?;
    std::fs::create_dir_all(parent)
        .map_err(|e| format!("could not create {}: {e}", parent.display()))?;

    let file_name = path
        .file_name()
        .ok_or_else(|| format!("{} has no file name", path.display()))?
        .to_string_lossy();
    let temp_path = parent.join(format!("{file_name}.tmp"));

    let contents = serde_json::to_vec_pretty(config)
        .map_err(|e| format!("could not serialize the config: {e}"))?;

    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&temp_path)
        .map_err(|e| format!("could not write {}: {e}", temp_path.display()))?;
    file.write_all(&contents)
        .map_err(|e| format!("could not write {}: {e}", temp_path.display()))?;
    file.sync_all()
        .map_err(|e| format!("could not flush {}: {e}", temp_path.display()))?;
    drop(file);

    std::fs::rename(&temp_path, path)
        .map_err(|e| format!("could not replace {}: {e}", path.display()))?;
    Ok(())
}

pub fn public(config: &ConfigFile) -> PublicConfig {
    PublicConfig {
        has_key: config.api_key.is_some(),
        model: config.model.clone(),
        launch_at_login: config.launch_at_login,
        hotkey: config.hotkey.clone(),
        last_tab: config.last_tab.clone(),
    }
}

pub fn config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("could not resolve the config directory: {e}"))?;
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("could not create the config directory: {e}"))?;
    Ok(dir.join("config.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let cfg = ConfigFile {
            api_key: Some("sk-or-secret".into()),
            ..Default::default()
        };
        save(&path, &cfg).unwrap();
        assert_eq!(
            load_or_default(&path).unwrap().api_key.as_deref(),
            Some("sk-or-secret")
        );
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn corrupt_config_is_backed_up_and_defaults_are_used() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(&path, "{not json").unwrap();
        let cfg = load_or_default(&path).unwrap();
        assert_eq!(cfg.model, "anthropic/claude-haiku-5.5");
        assert!(dir.path().join("config.json.bak").exists());
    }

    #[test]
    fn public_config_never_contains_the_key() {
        let cfg = ConfigFile {
            api_key: Some("sk-or-secret".into()),
            ..Default::default()
        };
        let json = serde_json::to_string(&public(&cfg)).unwrap();
        assert!(!json.contains("sk-or-secret"));
        assert!(json.contains("\"hasKey\":true"));
    }
}
