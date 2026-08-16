use crate::application_error::ApplicationError;
use crate::data_sync;
use rusqlite::Connection;
use tauri::{Emitter, Manager};

pub fn get_dir_or_app_data(
    dir: &Option<String>,
    app_handle: &tauri::AppHandle,
    app_dir_parent: &Option<&str>,
) -> Result<String, ApplicationError> {
    Ok(match dir {
        Some(dir) => dir.clone(),
        None => {
            let app_dir = app_handle
                .path()
                .app_data_dir()?
                .to_string_lossy()
                .to_string();
            let prefix = match app_dir_parent {
                Some(prefix) => format!("{}/", prefix),
                None => "".to_string(),
            };
            format!("{}{}", prefix, app_dir)
        }
    })
}

pub fn get_cpus() -> usize {
    (num_cpus::get_physical() * 3 / 5).max(1)
}

/// Helper function for synchronizing database with filesystem.
/// Emits sync events via IPC channel to the frontend.
///
/// # Events
/// * `sync-started` - synchronization process has started.
/// * `sync-completed` - synchronization process has ended, with boolean payload.
///
pub fn sync_app_data(app_handle: &tauri::AppHandle, conn: &mut Connection, dirs: &[String]) {
    let _ = &app_handle.emit("sync-started", ());
    match data_sync::sync_database_with_filesystem(app_handle, conn, dirs) {
        Ok(_) => {
            let _ = app_handle.emit("sync-completed", true);
        }
        Err(_) => {
            let _ = app_handle.emit("sync-completed", false);
        }
    }
}
