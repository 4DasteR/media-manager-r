use crate::app_state::AppState;
use crate::application_error::ApplicationError;
use crate::thumbnail_gen::THUMBNAIL_PREFIX;
use crate::thumbnail_sync::sync;
use crate::util::get_dir_or_app_data;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

static THUMBNAIL_GEN_FLAG: AtomicBool = AtomicBool::new(false);
static THUMBNAIL_GEN_PENDING: AtomicBool = AtomicBool::new(false);

#[tauri::command]
pub async fn read_thumbnail(
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
    hash: String,
) -> Result<Vec<u8>, ApplicationError> {
    let thumbnails_dir = get_dir_or_app_data(
        &state.settings.lock()?.thumbnails_dir,
        &app_handle,
        THUMBNAIL_PREFIX,
    )?;

    let target_path = Path::new(&thumbnails_dir).join(format!("{}.webp", hash));

    let authorized_root = fs::canonicalize(&thumbnails_dir)?;
    let canonical_target = fs::canonicalize(&target_path)?;
    if !canonical_target.starts_with(&authorized_root) {
        return Err("Access Denied: Attempted to read file outside of thumbnail directory".into());
    }

    Ok(fs::read(target_path)?)
}

#[tauri::command]
pub async fn read_thumbnails(
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
    file_hashes: Vec<String>,
) -> Result<HashMap<String, Vec<u8>>, ApplicationError> {
    let thumbnails_dir = get_dir_or_app_data(
        &state.settings.lock()?.thumbnails_dir,
        &app_handle,
        THUMBNAIL_PREFIX,
    )?;

    let root_path = Path::new(&thumbnails_dir);
    let mut results = HashMap::new();

    for hash in file_hashes {
        let file_path = root_path.join(format!("{}.webp", hash));
        if file_path.exists() {
            if let Ok(bytes) = fs::read(file_path) {
                results.insert(hash, bytes);
            }
        }
    }

    Ok(results)
}

#[tauri::command]
pub fn thumbnail_exists(
    state: tauri::State<AppState>,
    app_handle: tauri::AppHandle,
    hash: String,
) -> Result<bool, ApplicationError> {
    let thumbnails_dir = get_dir_or_app_data(
        &state.settings.lock()?.thumbnails_dir,
        &app_handle,
        THUMBNAIL_PREFIX,
    )?;
    let thumbnail_path = Path::new(&thumbnails_dir).join(format!("{}.webp", &hash));
    Ok(thumbnail_path.exists() && thumbnail_path.is_file())
}

#[tauri::command]
pub fn thumbnails_exist(
    state: tauri::State<AppState>,
    app_handle: tauri::AppHandle,
    hashes: Vec<String>,
) -> Result<HashMap<String, bool>, ApplicationError> {
    let thumbnails_dir = get_dir_or_app_data(
        &state.settings.lock()?.thumbnails_dir,
        &app_handle,
        THUMBNAIL_PREFIX,
    )?;
    let exist = hashes
        .iter()
        .map(|hash| {
            let thumbnail_path = Path::new(&thumbnails_dir).join(format!("{}.webp", &hash));
            (
                hash.clone(),
                thumbnail_path.exists() && thumbnail_path.is_file(),
            )
        })
        .collect();
    Ok(exist)
}

#[tauri::command]
pub async fn sync_thumbnails(
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
) -> Result<(), ApplicationError> {
    if THUMBNAIL_GEN_FLAG
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        THUMBNAIL_GEN_PENDING.store(true, Ordering::Release);
        return Ok(());
    }

    let thumbnails_dir = get_dir_or_app_data(
        &state.settings.lock()?.thumbnails_dir,
        &app_handle,
        THUMBNAIL_PREFIX,
    )?;

    let _ = fs::create_dir_all(&thumbnails_dir);

    THUMBNAIL_GEN_PENDING.store(true, Ordering::Release);

    while THUMBNAIL_GEN_PENDING.swap(false, Ordering::Acquire) {
        sync(&state, &app_handle, &thumbnails_dir).await?;
    }

    THUMBNAIL_GEN_FLAG.store(false, Ordering::Release);
    Ok(())
}
