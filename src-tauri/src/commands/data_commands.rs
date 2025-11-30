use crate::app_state::{AppState, SortOption};
use crate::application_error::ApplicationError;
use crate::data_sync;
use crate::data_sync::FileMetadataWithTags;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Emitter;

static DATA_SYNC_FLAG: AtomicBool = AtomicBool::new(false);

#[tauri::command]
pub fn get_files_by_page(
    state: tauri::State<AppState>,
    page_num: u64,
    sort_option: SortOption,
) -> Vec<FileMetadataWithTags> {
    state.get_page(page_num, sort_option).unwrap_or_default()
}

#[tauri::command]
pub fn get_tags(state: tauri::State<AppState>) -> Vec<String>{
    state.get_tags().unwrap_or_default()
}

#[tauri::command]
pub fn start_sync(
    state: tauri::State<AppState>,
    app_handle: tauri::AppHandle,
) -> Result<(), ApplicationError> {
    if DATA_SYNC_FLAG
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        return Ok(());
    }

    let pool = state.pool.clone();
    let settings_dirs = state.settings.lock()?.directories.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let mut conn = match pool.get() {
            Ok(conn) => conn,
            Err(_) => {
                let _ = app_handle.emit("sync-completed", false);
                return;
            }
        };

        match data_sync::sync_database_with_filesystem(&mut conn, &settings_dirs) {
            Ok(_) => {
                let _ = app_handle.emit("sync-completed", true);
            }
            Err(_) => {
                let _ = app_handle.emit("sync-completed", false);
            }
        }
        DATA_SYNC_FLAG.store(false, Ordering::Relaxed);
    });

    Ok(())
}
