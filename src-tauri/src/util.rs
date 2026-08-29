use crate::app_state::AppState;
use crate::application_error::ApplicationError;
use crate::data_sync;
use rusqlite::Connection;
use std::path::PathBuf;
use std::thread::available_parallelism;
use tauri::{Emitter, Manager};

pub fn get_thumbnails_dir(app_handle: tauri::AppHandle) -> Result<PathBuf, ApplicationError> {
    let state = app_handle.state::<AppState>();
    let settings_thumbnails_dir = &state.settings.read()?.thumbnails_dir;

    Ok(match settings_thumbnails_dir {
        Some(dir) => PathBuf::from(dir),
        None => app_handle.path().app_data_dir()?.join("thumbnails"),
    })
}

pub fn get_cpus() -> usize {
    available_parallelism().map(|n| n.get()).unwrap_or(1)
}

/// Helper function for synchronizing database with filesystem.
/// Emits sync events via IPC channel to the frontend.
///
/// # Events
/// * `sync-started` - synchronization process has started.
/// * `sync-completed` - synchronization process has ended, with boolean payload.
///
pub fn sync_app_data(app_handle: &tauri::AppHandle, conn: &mut Connection, dirs: &[PathBuf]) {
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
