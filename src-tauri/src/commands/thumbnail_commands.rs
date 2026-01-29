use crate::app_state::AppState;
use crate::application_error::ApplicationError;
use crate::data_sync;
use crate::data_sync::MediaType;
use crate::thumbnail_gen::{
    delete_thumbnail, generate_thumbnail, get_thumbnail_pool, THUMBNAIL_PREFIX,
};
use crate::util::get_dir_or_app_data;
use ahash::AHashSet;
use rayon::prelude::*;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Emitter;

static THUMBNAIL_GEN_FLAG: AtomicBool = AtomicBool::new(false);

#[tauri::command]
pub fn get_thumbnails_dir(
    state: tauri::State<AppState>,
    app_handle: tauri::AppHandle,
) -> Result<String, ApplicationError> {
    get_dir_or_app_data(
        &state.settings.lock()?.thumbnails_dir,
        &app_handle,
        THUMBNAIL_PREFIX,
    )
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
        return Ok(());
    }

    let thumbnails_dir = get_dir_or_app_data(
        &state.settings.lock()?.thumbnails_dir,
        &app_handle,
        THUMBNAIL_PREFIX,
    )?;

    let _ = fs::create_dir_all(&thumbnails_dir);

    let (db_data, existing_thumbnails) = tokio::try_join!(
        async {
            state
                .get_all_paths_hashes_and_types()
                .map_err(ApplicationError::from)
        },
        async {
            let dir_clone = thumbnails_dir.clone();
            tauri::async_runtime::spawn_blocking(move || -> AHashSet<String> {
                data_sync::get_thumbnails(&dir_clone).into_iter().collect()
            })
            .await
            .map_err(ApplicationError::from)
        }
    )?;

    let current_db_hashes: AHashSet<&String> = db_data.iter().map(|(_, hash, _)| hash).collect();

    let to_delete: Vec<_> = existing_thumbnails
        .iter()
        .filter(|hash| !current_db_hashes.contains(hash))
        .cloned()
        .collect();

    if !to_delete.is_empty() {
        let thumbnail_dir_clone = thumbnails_dir.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let _ = delete_thumbnail(&thumbnail_dir_clone, to_delete);
        });
    }

    let mut tasks: Vec<_> = db_data
        .into_iter()
        .filter(|(_, hash, _)| !existing_thumbnails.contains(hash))
        .collect();

    if tasks.is_empty() {
        THUMBNAIL_GEN_FLAG.store(false, Ordering::Relaxed);
        return Ok(());
    }

    tasks.sort_unstable_by(|(path_a, _, type_a), (path_b, _, type_b)| {
        type_a.cmp(type_b).then_with(|| {
            let dir_a = Path::new(path_a).parent();
            let dir_b = Path::new(path_b).parent();
            dir_a.cmp(&dir_b).then_with(|| path_a.cmp(path_b))
        })
    });

    tauri::async_runtime::spawn_blocking(move || {
        let _ = app_handle.emit("thumbnail-generation", "start");
        let start_time = std::time::Instant::now();

        let pool = get_thumbnail_pool();

        pool.install(|| {
            tasks.into_par_iter().for_each(|(path, hash, media)| {
                let _ = generate_thumbnail(&path, &media, &hash, &thumbnails_dir);
            });
        });

        let _ = app_handle.emit("thumbnail-generation", "finish");
        THUMBNAIL_GEN_FLAG.store(false, Ordering::Release);

        println!(
            "Total thumbnail generation completed in {:.2?}",
            start_time.elapsed()
        );
    });

    Ok(())
}
