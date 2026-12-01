use std::time::Instant;

use tauri::{AppHandle, Manager};

use crate::models::ModelInfo;
use crate::models_cache::{self, ModelsCache};
use crate::state::AppState;

#[tauri::command]
pub async fn fetch_models(app: AppHandle) -> Result<Vec<ModelInfo>, String> {
    {
        let state = app.state::<AppState>();
        let cache = state
            .models_cache
            .lock()
            .map_err(|_| "the model cache lock was poisoned".to_string())?;
        if let Some(cached) = cache.as_ref() {
            if cached.at.elapsed() < models_cache::CACHE_TTL {
                return Ok(cached.models.clone());
            }
        }
    }

    let http = app.state::<AppState>().http.clone();
    let models = models_cache::fetch(&http).await?;

    let state = app.state::<AppState>();
    let mut cache = state
        .models_cache
        .lock()
        .map_err(|_| "the model cache lock was poisoned".to_string())?;
    *cache = Some(ModelsCache {
        at: Instant::now(),
        models: models.clone(),
    });

    Ok(models)
}
