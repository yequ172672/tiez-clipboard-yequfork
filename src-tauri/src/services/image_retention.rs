use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use crate::app_state::{AppDataDir, SessionHistory};
use crate::database::DbState;
use crate::infrastructure::repository::clipboard_repo::ClipboardRepository;
use crate::infrastructure::repository::settings_repo::SettingsRepository;

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            let app = app.clone();
            if let Err(error) = tauri::async_runtime::spawn_blocking(move || sweep(&app)).await {
                eprintln!("Image retention task failed: {error}");
            }
        }
    });
}

fn sweep(app: &AppHandle) {
    let db = app.state::<DbState>();
    let Ok(keep_images) = db.settings_repo.get("app.keep_images") else {
        return;
    };
    if keep_images.as_deref() == Some("true") {
        return;
    }
    let hours = db.settings_repo.get("app.image_retention_hours")
        .ok().flatten().and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(24).clamp(1, 720);
    let cutoff = chrono::Utc::now().timestamp_millis() - hours * 3_600_000;
    let app_data = app.state::<AppDataDir>();
    let result = {
        let dir = app_data.0.lock().unwrap();
        db.repo.clear_filtered(Some(&dir), Some("image"), None, Some(cutoff))
    };
    let deleted = match result {
        Ok(count) => count,
        Err(error) => {
            eprintln!("Could not clean old clipboard images: {error}");
            return;
        }
    };
    let session_history = app.state::<SessionHistory>();
    let deleted_session = {
        let mut entries = session_history.0.lock().unwrap();
        let before = entries.len();
        entries.retain(|entry| {
            let created = if entry.created_at > 0 { entry.created_at } else { entry.timestamp };
            entry.content_type != "image" || entry.is_pinned || !entry.tags.is_empty() || created > cutoff
        });
        entries.len() != before
    };
    if deleted_session {
        crate::services::clipboard::sweep_session_files(app);
    }
    if deleted > 0 || deleted_session {
        let _ = app.emit("clipboard-changed", ());
        if deleted > 0 {
            crate::services::cloud_sync::request_cloud_sync(app.clone());
        }
    }
}
