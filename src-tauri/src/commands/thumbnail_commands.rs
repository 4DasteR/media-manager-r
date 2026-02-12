use crate::app_state::AppState;
use crate::application_error::ApplicationError;
use crate::thumbnail_gen::THUMBNAIL_PREFIX;
use crate::thumbnail_sync::sync;
use crate::util::get_dir_or_app_data;
use rayon::iter::ParallelIterator;
use rayon::prelude::IntoParallelIterator;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Manager;

static THUMBNAIL_GEN_FLAG: AtomicBool = AtomicBool::new(false);
static THUMBNAIL_GEN_PENDING: AtomicBool = AtomicBool::new(false);

#[tauri::command]
pub async fn read_thumbnail(
    app_handle: tauri::AppHandle,
    hash: String,
) -> Result<Vec<u8>, ApplicationError> {
    let state = app_handle.state::<AppState>();
    let thumbnails_dir = get_dir_or_app_data(
        &state.settings.read()?.thumbnails_dir,
        &app_handle,
        THUMBNAIL_PREFIX,
    )?;

    tauri::async_runtime::spawn_blocking(move || {
        let target_path = Path::new(&thumbnails_dir).join(format!("{}.webp", hash));

        let authorized_root = fs::canonicalize(&thumbnails_dir)?;
        let canonical_target = fs::canonicalize(&target_path)?;
        if !canonical_target.starts_with(&authorized_root) {
            return Err(
                "Access Denied: Attempted to read file outside of thumbnail directory".into(),
            );
        }

        Ok(fs::read(target_path)?)
    })
    .await?
}

#[tauri::command]
pub async fn read_thumbnails(
    app_handle: tauri::AppHandle,
    file_hashes: Vec<String>,
) -> Result<HashMap<String, Vec<u8>>, ApplicationError> {
    let state = app_handle.state::<AppState>();
    let thumbnails_dir = get_dir_or_app_data(
        &state.settings.read()?.thumbnails_dir,
        &app_handle,
        THUMBNAIL_PREFIX,
    )?;

    let results = tauri::async_runtime::spawn_blocking(move || {
        let root_path = Path::new(&thumbnails_dir);

        file_hashes
            .into_par_iter()
            .filter_map(|hash| {
                let file_path = root_path.join(format!("{}.webp", &hash));
                fs::read(&file_path).ok().map(|bytes| (hash, bytes))
            })
            .collect()
    })
    .await?;

    Ok(results)
}

#[tauri::command]
pub fn thumbnail_exists(
    app_handle: tauri::AppHandle,
    hash: String,
) -> Result<bool, ApplicationError> {
    let state = app_handle.state::<AppState>();
    let thumbnails_dir = get_dir_or_app_data(
        &state.settings.read()?.thumbnails_dir,
        &app_handle,
        THUMBNAIL_PREFIX,
    )?;
    let thumbnail_path = Path::new(&thumbnails_dir).join(format!("{}.webp", &hash));
    Ok(thumbnail_path.exists() && thumbnail_path.is_file())
}

#[tauri::command]
pub async fn thumbnails_exist(
    app_handle: tauri::AppHandle,
    hashes: Vec<String>,
) -> Result<HashMap<String, bool>, ApplicationError> {
    let state = app_handle.state::<AppState>();
    let thumbnails_dir = get_dir_or_app_data(
        &state.settings.read()?.thumbnails_dir,
        &app_handle,
        THUMBNAIL_PREFIX,
    )?;
    let exist = tauri::async_runtime::spawn_blocking(move || {
        hashes
            .iter()
            .map(|hash| {
                let thumbnail_path = Path::new(&thumbnails_dir).join(format!("{}.webp", &hash));
                (
                    hash.clone(),
                    thumbnail_path.exists() && thumbnail_path.is_file(),
                )
            })
            .collect()
    })
    .await?;

    Ok(exist)
}

#[tauri::command]
pub async fn sync_thumbnails(app_handle: tauri::AppHandle) -> Result<(), ApplicationError> {
    if THUMBNAIL_GEN_FLAG
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        THUMBNAIL_GEN_PENDING.store(true, Ordering::Release);
        return Ok(());
    }

    let state = app_handle.state::<AppState>();
    let thumbnails_dir = get_dir_or_app_data(
        &state.settings.read()?.thumbnails_dir,
        &app_handle,
        THUMBNAIL_PREFIX,
    )?;

    let _ = fs::create_dir_all(&thumbnails_dir);

    THUMBNAIL_GEN_PENDING.store(true, Ordering::Release);

    while THUMBNAIL_GEN_PENDING.swap(false, Ordering::Acquire) {
        sync(&app_handle, &thumbnails_dir).await?;
    }

    THUMBNAIL_GEN_FLAG.store(false, Ordering::Release);
    Ok(())
}
