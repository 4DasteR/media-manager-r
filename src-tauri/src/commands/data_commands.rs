use crate::app_state::AppState;
use crate::application_error::ApplicationError;
use crate::data_sync::{FileMetadataExtended, FileMetadataWithTags};
use crate::service::collection_service::{CollectionService, DynamicCollection};
use crate::service::container_service::{Container, ContainerService};
use crate::service::file_service::{FileFilter, FileService, SortOption};
use crate::service::tag_service::{Tag, TagService};
use crate::util::sync_app_data;
use r2d2::PooledConnection;
use r2d2_sqlite::SqliteConnectionManager;
use std::collections::HashMap;
use std::fs;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Emitter, Manager};

static DATA_SYNC_FLAG: AtomicBool = AtomicBool::new(false);
const MAX_IPC_FILE_SIZE: u64 = 2 * 1024 * 1024;

struct DataSyncGuard;

impl DataSyncGuard {
    fn acquire() -> Option<Self> {
        DATA_SYNC_FLAG
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| Self)
    }
}

impl Drop for DataSyncGuard {
    fn drop(&mut self) {
        DATA_SYNC_FLAG.store(false, Ordering::Release);
    }
}

// ============================ Helper functions ===========================

fn get_conn(
    state: &tauri::State<AppState>,
) -> Result<PooledConnection<SqliteConnectionManager>, ApplicationError> {
    state
        .pool
        .get()
        .map_err(|e| ApplicationError::Other(e.to_string()))
}

fn get_conn_or_default(
    state: &tauri::State<AppState>,
) -> Option<PooledConnection<SqliteConnectionManager>> {
    state.pool.get().ok()
}

// ============================= File commands =============================

#[tauri::command]
pub fn get_page(
    state: tauri::State<AppState>,
    page_num: u64,
    page_size: u64,
    sort_option: SortOption,
    file_filter: FileFilter,
) -> Vec<FileMetadataWithTags> {
    let conn = match get_conn_or_default(&state) {
        Some(c) => c,
        None => return Vec::new(),
    };
    FileService::get_page(&conn, page_num, page_size, sort_option, file_filter).unwrap_or_default()
}

#[tauri::command]
pub fn get_file(
    state: tauri::State<AppState>,
    file_id: u64,
) -> Result<FileMetadataExtended, ApplicationError> {
    let conn = get_conn(&state)?;
    FileService::get_file(&conn, file_id).map_err(ApplicationError::from)
}

#[tauri::command]
pub async fn read_image_file(path: String) -> Result<Vec<u8>, ApplicationError> {
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<u8>, ApplicationError> {
        let target = Path::new(&path);
        if !target.exists() {
            return Err(ApplicationError::Other("File not found".to_string()));
        }

        let metadata = fs::metadata(target)?;
        if metadata.len() > MAX_IPC_FILE_SIZE {
            return Err(ApplicationError::Other(format!(
                "Image too large ({} MB)",
                metadata.len() / 1024 / 1024
            )));
        }

        Ok(fs::read(target)?)
    })
    .await
    .map_err(ApplicationError::from)?
}

#[tauri::command]
pub async fn move_file(
    app_handle: tauri::AppHandle,
    old_path: String,
    new_path: String,
) -> Result<(), ApplicationError> {
    tauri::async_runtime::spawn_blocking(move || -> Result<(), ApplicationError> {
        let state = app_handle.state::<AppState>();
        FileService::rename_or_move_file(&old_path, &new_path)?;

        let conn = get_conn(&state)?;
        FileService::update_path(&conn, &old_path, &new_path).map_err(ApplicationError::from)
    })
    .await
    .map_err(ApplicationError::from)?
}

#[tauri::command]
pub async fn delete_file(
    app_handle: tauri::AppHandle,
    path: String,
) -> Result<(), ApplicationError> {
    tauri::async_runtime::spawn_blocking(move || -> Result<(), ApplicationError> {
        let state = app_handle.state::<AppState>();
        fs::remove_file(&path)?;

        let conn = get_conn(&state)?;
        FileService::delete(&conn, &path).map_err(ApplicationError::from)
    })
    .await
    .map_err(ApplicationError::from)?
}

#[tauri::command]
pub fn flip_file_favorited(
    state: tauri::State<AppState>,
    file_id: u64,
    is_favorited: bool,
) -> Result<(), ApplicationError> {
    let conn = get_conn(&state)?;
    FileService::update_favorite(&conn, file_id, is_favorited).map_err(ApplicationError::from)
}

#[tauri::command]
pub fn get_additional_data(
    state: tauri::State<AppState>,
    file_filter: FileFilter,
) -> Result<(u64, bool), ApplicationError> {
    let conn = get_conn(&state)?;
    FileService::get_files_total_count(&conn, file_filter).map_err(ApplicationError::from)
}

// ============================== Tag commands ==============================

#[tauri::command]
pub fn get_tags_like(state: tauri::State<AppState>, like: String, limit: Option<u64>) -> Vec<Tag> {
    let conn = match get_conn_or_default(&state) {
        Some(c) => c,
        None => return Vec::new(),
    };
    TagService::get_like_limit(&conn, &like, limit).unwrap_or_default()
}

#[tauri::command]
pub fn get_tags_with_count_paged(
    state: tauri::State<AppState>,
    page_num: u64,
    page_size: u64,
    search: Option<String>,
) -> HashMap<String, u64> {
    let conn = match get_conn_or_default(&state) {
        Some(c) => c,
        None => return HashMap::new(),
    };
    TagService::get_with_count_paged(&conn, page_num, page_size, search.as_deref())
        .unwrap_or_default()
}

#[tauri::command]
pub fn get_total_tags_count(state: tauri::State<AppState>, search: Option<String>) -> u64 {
    let conn = match get_conn_or_default(&state) {
        Some(c) => c,
        None => return 0,
    };
    TagService::get_total_count(&conn, search.as_deref()).unwrap_or(0)
}

#[tauri::command]
pub fn add_tag(state: tauri::State<AppState>, tag: String) -> Result<(), ApplicationError> {
    let conn = get_conn(&state)?;
    TagService::insert(&conn, tag).map_err(ApplicationError::from)
}

#[tauri::command]
pub fn delete_tag(state: tauri::State<AppState>, tag: String) -> Result<(), ApplicationError> {
    let conn = get_conn(&state)?;
    TagService::delete(&conn, tag).map_err(ApplicationError::from)
}

#[tauri::command]
pub fn add_tag_to_file(
    state: tauri::State<AppState>,
    file_id: u64,
    tag_id: u64,
) -> Result<(), ApplicationError> {
    let conn = get_conn(&state)?;
    TagService::add_to_file(&conn, file_id, tag_id).map_err(ApplicationError::from)
}

#[tauri::command]
pub async fn import_tags_to_file(
    state: tauri::State<'_, AppState>,
    file_id: u64,
    import_path: String,
) -> Result<(), ApplicationError> {
    let tag_names =
        tauri::async_runtime::spawn_blocking(move || -> Result<Vec<String>, ApplicationError> {
            let file = File::open(import_path)?;
            let tags: Vec<String> = serde_json::from_reader(BufReader::new(file))?;
            Ok(tags)
        })
        .await
        .map_err(ApplicationError::from)??;

    let conn = get_conn(&state)?;
    TagService::add_many_to_file_by_name(&conn, file_id, &tag_names).map_err(ApplicationError::from)
}

#[tauri::command]
pub fn remove_tag_from_file(
    state: tauri::State<AppState>,
    file_id: u64,
    tag_id: u64,
) -> Result<(), ApplicationError> {
    let conn = get_conn(&state)?;
    TagService::remove_from_file(&conn, file_id, tag_id).map_err(ApplicationError::from)
}

// =========================== Container commands ===========================

#[tauri::command]
pub fn get_containers_like(
    state: tauri::State<AppState>,
    like: String,
    limit: Option<u64>,
) -> Vec<Container> {
    let conn = match get_conn_or_default(&state) {
        Some(c) => c,
        None => return Vec::new(),
    };
    ContainerService::get_like_limit(&conn, &like, limit).unwrap_or_default()
}

#[tauri::command]
pub fn get_containers_with_count_paged(
    state: tauri::State<AppState>,
    page_num: u64,
    page_size: u64,
    search: Option<String>,
) -> HashMap<String, u64> {
    let conn = match get_conn_or_default(&state) {
        Some(c) => c,
        None => return HashMap::new(),
    };
    ContainerService::get_with_count_paged(&conn, page_num, page_size, search.as_deref())
        .unwrap_or_default()
}

#[tauri::command]
pub fn get_total_containers_count(state: tauri::State<AppState>, search: Option<String>) -> u64 {
    let conn = match get_conn_or_default(&state) {
        Some(c) => c,
        None => return 0,
    };
    ContainerService::get_total_count(&conn, search.as_deref()).unwrap_or(0)
}

#[tauri::command]
pub fn add_container(
    state: tauri::State<AppState>,
    container: String,
) -> Result<(), ApplicationError> {
    let conn = get_conn(&state)?;
    ContainerService::insert(&conn, container).map_err(ApplicationError::from)
}

#[tauri::command]
pub fn delete_container(
    state: tauri::State<AppState>,
    container: String,
) -> Result<(), ApplicationError> {
    let conn = get_conn(&state)?;
    ContainerService::delete(&conn, container).map_err(ApplicationError::from)
}

#[tauri::command]
pub fn add_container_to_file(
    state: tauri::State<AppState>,
    file_id: u64,
    container_id: u64,
) -> Result<(), ApplicationError> {
    let conn = get_conn(&state)?;
    ContainerService::add_to_file(&conn, file_id, container_id).map_err(ApplicationError::from)
}

#[tauri::command]
pub fn remove_container_from_file(
    state: tauri::State<AppState>,
    file_id: u64,
    container_id: u64,
) -> Result<(), ApplicationError> {
    let conn = get_conn(&state)?;
    ContainerService::remove_from_file(&conn, file_id, container_id).map_err(ApplicationError::from)
}

// ====================== Dynamic collection commands ======================

#[tauri::command]
pub fn get_collections(
    state: tauri::State<AppState>,
    search: Option<String>,
) -> Result<Vec<DynamicCollection>, ApplicationError> {
    let conn = get_conn(&state)?;
    CollectionService::get(&conn, search.as_deref()).map_err(ApplicationError::from)
}

#[tauri::command]
pub fn get_collection_by_name(
    state: tauri::State<AppState>,
    name: String,
) -> Result<Option<DynamicCollection>, ApplicationError> {
    let conn = get_conn(&state)?;
    CollectionService::get_by_name(&conn, &name).map_err(|e| e.into())
}

#[tauri::command]
pub fn add_collection_or_replace(
    state: tauri::State<AppState>,
    collection_name: String,
    filter_query: String,
) -> Result<(), ApplicationError> {
    let conn = get_conn(&state)?;
    CollectionService::upsert(&conn, collection_name, filter_query).map_err(ApplicationError::from)
}

#[tauri::command]
pub fn delete_collection(
    state: tauri::State<AppState>,
    collection_name: String,
) -> Result<(), ApplicationError> {
    let conn = get_conn(&state)?;
    CollectionService::delete(&conn, collection_name).map_err(ApplicationError::from)
}

// ======================== Synchronization command ========================
//
#[tauri::command]
pub fn start_sync(app_handle: tauri::AppHandle) -> Result<(), ApplicationError> {
    let sync_guard = match DataSyncGuard::acquire() {
        Some(guard) => guard,
        None => return Ok(()),
    };

    let state = app_handle.state::<AppState>();
    let settings_dirs = state.settings.read()?.directories.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let _guard = sync_guard;
        let state = app_handle.state::<AppState>();
        let mut conn = match get_conn(&state) {
            Ok(conn) => conn,
            Err(_) => {
                let _ = app_handle.emit("sync-completed", false);
                return;
            }
        };

        sync_app_data(&app_handle, &mut conn, &settings_dirs);
    });

    Ok(())
}
