use crate::app_state::{AppState, FileFilter, SortOption};
use crate::application_error::ApplicationError;
use crate::data_sync::{FileMetadataExtended, FileMetadataWithTags};
use crate::tags_operations;
use crate::tags_operations::Tag;
use crate::util::sync_app_data;
use crate::{containers_operations, data_operations};
use std::collections::HashMap;
use std::fs;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Emitter, Manager};

static DATA_SYNC_FLAG: AtomicBool = AtomicBool::new(false);
const MAX_IPC_FILE_SIZE: u64 = 2 * 1024 * 1024;

#[tauri::command]
pub fn get_page(
    state: tauri::State<AppState>,
    page_num: u64,
    page_size: u64,
    sort_option: SortOption,
    file_filter: FileFilter,
) -> Vec<FileMetadataWithTags> {
    state
        .get_page(page_num, page_size, sort_option, file_filter)
        .unwrap_or_default()
}

#[tauri::command]
pub fn get_file(
    state: tauri::State<AppState>,
    file_id: u64,
) -> Result<FileMetadataExtended, ApplicationError> {
    let file = state.get_file(file_id)?;
    Ok(file)
}

#[tauri::command]
pub async fn read_image_file(path: String) -> Result<Vec<u8>, ApplicationError> {
    tauri::async_runtime::spawn_blocking(move || {
        let target = Path::new(&path);

        if !target.exists() {
            return Err("File not found".into());
        }

        let metadata = fs::metadata(target)?;

        if metadata.len() > MAX_IPC_FILE_SIZE {
            return Err(format!("Image too large ({} MB)", metadata.len() / 1024 / 1024).into());
        }

        Ok(fs::read(target)?)
    })
    .await?
}

#[tauri::command]
pub fn get_tags_like(state: tauri::State<AppState>, like: String, limit: Option<u64>) -> Vec<Tag> {
    state.get_tags_like_limit(&like, limit).unwrap_or_default()
}

#[tauri::command]
pub fn get_tags_with_count_paged(
    state: tauri::State<AppState>,
    page_num: u64,
    page_size: u64,
    search: Option<String>,
) -> HashMap<String, u64> {
    state
        .get_tags_with_count_paged(page_num, page_size, search.as_deref())
        .unwrap_or_default()
}

#[tauri::command]
pub fn get_total_tags_count(state: tauri::State<AppState>, search: Option<String>) -> u64 {
    state
        .get_total_table_count("tags", search.as_deref())
        .unwrap_or(0)
}

#[tauri::command]
pub fn add_tag(state: tauri::State<AppState>, tag: String) -> Result<(), ApplicationError> {
    let pool = state.pool.clone();
    let conn = match pool.get() {
        Ok(conn) => conn,
        Err(e) => return Err(ApplicationError::Other(e.to_string())),
    };
    tags_operations::insert_tag_into_db(&conn, tag)?;
    Ok(())
}

#[tauri::command]
pub fn delete_tag(state: tauri::State<AppState>, tag: String) -> Result<(), ApplicationError> {
    let pool = state.pool.clone();
    let conn = match pool.get() {
        Ok(conn) => conn,
        Err(e) => return Err(ApplicationError::Other(e.to_string())),
    };
    tags_operations::delete_tag_from_db(&conn, tag)?;
    Ok(())
}

#[tauri::command]
pub fn add_tag_to_file(
    state: tauri::State<AppState>,
    file_id: u64,
    tag_id: u64,
) -> Result<(), ApplicationError> {
    let pool = state.pool.clone();
    let conn = match pool.get() {
        Ok(conn) => conn,
        Err(e) => return Err(ApplicationError::Other(e.to_string())),
    };
    tags_operations::add_tag_to_file(&conn, file_id, tag_id)?;
    Ok(())
}

#[tauri::command]
pub async fn import_tags_to_file(
    state: tauri::State<'_, AppState>,
    file_id: u64,
    import_path: String,
) -> Result<(), ApplicationError> {
    let tag_names = tauri::async_runtime::spawn_blocking(move || {
        let file = File::open(import_path)?;
        let reader = BufReader::new(file);
        let tags = serde_json::from_reader(reader)?;
        Ok::<Vec<_>, ApplicationError>(tags)
    })
    .await??;

    let pool = state.pool.clone();
    let conn = match pool.get() {
        Ok(conn) => conn,
        Err(e) => return Err(ApplicationError::Other(e.to_string())),
    };
    tags_operations::add_tags_to_file_by_name(&conn, file_id, &tag_names)?;
    Ok(())
}

#[tauri::command]
pub fn remove_tag_from_file(
    state: tauri::State<AppState>,
    file_id: u64,
    tag_id: u64,
) -> Result<(), ApplicationError> {
    let pool = state.pool.clone();
    let conn = match pool.get() {
        Ok(conn) => conn,
        Err(e) => return Err(ApplicationError::Other(e.to_string())),
    };
    tags_operations::remove_tag_from_file(&conn, file_id, tag_id)?;
    Ok(())
}

#[tauri::command]
pub fn add_container(
    state: tauri::State<AppState>,
    container: String,
) -> Result<(), ApplicationError> {
    let pool = state.pool.clone();
    let conn = match pool.get() {
        Ok(conn) => conn,
        Err(e) => return Err(ApplicationError::Other(e.to_string())),
    };
    containers_operations::insert_container_into_db(&conn, container)?;
    Ok(())
}

#[tauri::command]
pub fn delete_container(
    state: tauri::State<AppState>,
    container: String,
) -> Result<(), ApplicationError> {
    let pool = state.pool.clone();
    let conn = match pool.get() {
        Ok(conn) => conn,
        Err(e) => return Err(ApplicationError::Other(e.to_string())),
    };
    containers_operations::delete_container_from_db(&conn, container)?;
    Ok(())
}

#[tauri::command]
pub fn add_container_to_file(
    state: tauri::State<AppState>,
    file_id: u64,
    container_id: u64,
) -> Result<(), ApplicationError> {
    let pool = state.pool.clone();
    let conn = match pool.get() {
        Ok(conn) => conn,
        Err(e) => return Err(ApplicationError::Other(e.to_string())),
    };
    containers_operations::add_container_to_file(&conn, file_id, container_id)?;
    Ok(())
}

#[tauri::command]
pub fn remove_container_from_file(
    state: tauri::State<AppState>,
    file_id: u64,
    container_id: u64,
) -> Result<(), ApplicationError> {
    let pool = state.pool.clone();
    let conn = match pool.get() {
        Ok(conn) => conn,
        Err(e) => return Err(ApplicationError::Other(e.to_string())),
    };
    containers_operations::remove_container_from_file(&conn, file_id, container_id)?;
    Ok(())
}

#[tauri::command]
pub fn get_total_containers_count(state: tauri::State<AppState>, search: Option<String>) -> u64 {
    state
        .get_total_table_count("containers", search.as_deref())
        .unwrap_or(0)
}

#[tauri::command]
pub async fn move_file(
    app_handle: tauri::AppHandle,
    old_path: String,
    new_path: String,
) -> Result<(), ApplicationError> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app_handle.state::<AppState>();
        data_operations::rename_or_move_file(&old_path, &new_path)?;

        let pool = state.pool.clone();
        let conn = pool.get().map_err(|e| e.to_string())?;

        data_operations::update_file_path_in_db(&conn, &old_path, &new_path)?;

        Ok(())
    })
    .await?
}

#[tauri::command]
pub async fn delete_file(
    app_handle: tauri::AppHandle,
    path: String,
) -> Result<(), ApplicationError> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app_handle.state::<AppState>();
        fs::remove_file(&path)?;

        let pool = state.pool.clone();
        let conn = pool.get().map_err(|e| e.to_string())?;

        data_operations::delete_file_in_db(&conn, &path)?;

        Ok(())
    })
    .await?
}

#[tauri::command]
pub fn flip_file_favorited(
    state: tauri::State<AppState>,
    file_id: u64,
    is_favorited: bool,
) -> Result<(), ApplicationError> {
    let pool = state.pool.clone();
    let conn = pool.get().map_err(|e| e.to_string())?;
    data_operations::update_file_favorite(&conn, file_id, is_favorited)?;
    Ok(())
}

#[tauri::command]
pub fn get_additional_data(
    state: tauri::State<AppState>,
    file_filter: FileFilter,
) -> Result<(u64, bool), ApplicationError> {
    let total = state.get_files_total_count(file_filter)?;
    Ok(total)
}

#[tauri::command]
pub fn start_sync(app_handle: tauri::AppHandle) -> Result<(), ApplicationError> {
    if DATA_SYNC_FLAG
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        return Ok(());
    }

    let state = app_handle.state::<AppState>();
    let pool = state.pool.clone();
    let settings_dirs = state.settings.read()?.directories.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let mut conn = match pool.get() {
            Ok(conn) => conn,
            Err(_) => {
                let _ = app_handle.emit("sync-completed", false);
                return;
            }
        };

        sync_app_data(&app_handle, &mut conn, &settings_dirs);
        DATA_SYNC_FLAG.store(false, Ordering::Relaxed);
    });

    Ok(())
}
