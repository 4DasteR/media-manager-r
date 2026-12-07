use crate::application_error::ApplicationError;
use crate::sync::thumbnail_sync::sync;
use crate::util;
use rayon::iter::ParallelIterator;
use rayon::prelude::IntoParallelIterator;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static THUMBNAIL_GEN_FLAG: AtomicBool = AtomicBool::new(false);
static THUMBNAIL_GEN_PENDING: AtomicBool = AtomicBool::new(false);

struct ThumbnailGenGuard;

impl ThumbnailGenGuard {
    fn acquire() -> Option<Self> {
        THUMBNAIL_GEN_FLAG
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| Self)
    }
}

impl Drop for ThumbnailGenGuard {
    fn drop(&mut self) {
        THUMBNAIL_GEN_FLAG.store(false, Ordering::Release);
    }
}

#[tauri::command]
pub fn get_thumbnails_dir(app_handle: tauri::AppHandle) -> Result<PathBuf, ApplicationError> {
    util::get_thumbnails_dir(app_handle)
}

#[tauri::command]
pub async fn read_thumbnail(
    app_handle: tauri::AppHandle,
    hash: String,
) -> Result<Vec<u8>, ApplicationError> {
    tauri::async_runtime::spawn_blocking(move || {
        let thumbnails_dir = util::get_thumbnails_dir(app_handle)?;
        let target_path = thumbnails_dir.join(format!("{hash}.webp"));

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
    let root_path = util::get_thumbnails_dir(app_handle)?;
    let results = tauri::async_runtime::spawn_blocking(move || {
        file_hashes
            .into_par_iter()
            .filter_map(|hash| {
                let file_path = root_path.join(format!("{hash}.webp"));
                fs::read(&file_path).ok().map(|bytes| (hash, bytes))
            })
            .collect()
    })
    .await?;

    Ok(results)
}

#[tauri::command]
pub async fn sync_thumbnails(app_handle: tauri::AppHandle) -> Result<(), ApplicationError> {
    let _guard = match ThumbnailGenGuard::acquire() {
        Some(guard) => guard,
        None => {
            THUMBNAIL_GEN_PENDING.store(true, Ordering::Release);
            return Ok(());
        }
    };

    let thumbnails_dir = util::get_thumbnails_dir(app_handle.clone())?;

    fs::create_dir_all(&thumbnails_dir)?;

    THUMBNAIL_GEN_PENDING.store(true, Ordering::Release);

    while THUMBNAIL_GEN_PENDING.swap(false, Ordering::Acquire) {
        sync(&app_handle, &thumbnails_dir).await?;
    }

    Ok(())
}
