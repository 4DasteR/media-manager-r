use crate::app_state::{AppState, SortOption};
use crate::application_error::ApplicationError;
use crate::data_sync;
use crate::data_sync::FileMetadataWithTags;
use crate::tags_operations;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Emitter;

static DATA_SYNC_FLAG: AtomicBool = AtomicBool::new(false);
const MAX_IPC_FILE_SIZE: u64 = 10 * 1024 * 1024;

#[tauri::command]
pub fn get_page(
    state: tauri::State<AppState>,
    page_num: u64,
    page_size: u64,
    sort_option: SortOption,
) -> Vec<FileMetadataWithTags> {
    state
        .get_page(page_num, page_size, sort_option)
        .unwrap_or_default()
}

#[tauri::command]
pub fn get_file(
    state: tauri::State<AppState>,
    file_id: u64,
) -> Result<FileMetadataWithTags, ApplicationError> {
    let file = state.get_file(file_id)?;
    Ok(file)
}

#[tauri::command]
pub async fn read_image_file(path: String) -> Result<Vec<u8>, ApplicationError> {
    let target = Path::new(&path);

    if !target.exists() {
        return Err("File not found".into());
    }

    let metadata = fs::metadata(target)?;

    if metadata.len() > MAX_IPC_FILE_SIZE {
        return Err(format!("Image too large ({} MB)", metadata.len() / 1024 / 1024).into());
    }

    Ok(fs::read(target)?)
}

#[tauri::command]
pub fn get_tags(state: tauri::State<AppState>) -> Vec<String> {
    state.get_tags().unwrap_or_default()
}

#[tauri::command]
pub fn add_tags(state: tauri::State<AppState>, tags: Vec<String>) -> Result<(), ApplicationError> {
    let pool = state.pool.clone();
    let mut conn = match pool.get() {
        Ok(conn) => conn,
        Err(e) => return Err(ApplicationError::Other(e.to_string())),
    };
    tags_operations::insert_tags_into_db(&mut conn, &tags)?;
    Ok(())
}

#[tauri::command]
pub fn delete_tag(state: tauri::State<AppState>, tag: String) -> Result<(), ApplicationError> {
    let pool = state.pool.clone();
    let mut conn = match pool.get() {
        Ok(conn) => conn,
        Err(e) => return Err(ApplicationError::Other(e.to_string())),
    };
    tags_operations::delete_tag_from_db(&mut conn, tag)?;
    Ok(())
}

#[tauri::command]
pub fn get_additional_data(state: tauri::State<AppState>) -> Result<u64, ApplicationError> {
    let total = state.get_files_total_count()?;
    Ok(total)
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
