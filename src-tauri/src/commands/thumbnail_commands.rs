use crate::app_state::AppState;
use crate::application_error::ApplicationError;
use crate::data_sync;
use crate::thumbnail_gen::{delete_thumbnail, generate_thumbnail, THUMBNAIL_PREFIX};
use crate::util::{get_cpus, get_dir_or_app_data};
use rayon::iter::IntoParallelRefIterator;
use rayon::prelude::*;
use std::collections::HashSet;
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

    let (data, existing_thumbnails) = tokio::try_join!(
        async {
            state
                .get_all_paths_hashes_and_types()
                .map_err(ApplicationError::from)
        },
        async {
            let dir_clone = thumbnails_dir.clone();
            tauri::async_runtime::spawn_blocking(move || data_sync::get_thumbnails(&dir_clone))
                .await
                .map_err(ApplicationError::from)
        }
    )?;

    let data_hashes: HashSet<String> = data.iter().map(|(_, hash, _)| hash.clone()).collect();

    let to_generate: HashSet<&String> = data_hashes.difference(&existing_thumbnails).collect();

    let to_delete: HashSet<String> = existing_thumbnails
        .difference(&data_hashes)
        .cloned()
        .collect();

    if !to_delete.is_empty() {
        let thumbnail_dir_clone = thumbnails_dir.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let _ = delete_thumbnail(&thumbnail_dir_clone, to_delete);
        });
    }

    if to_generate.is_empty() {
        THUMBNAIL_GEN_FLAG.store(false, Ordering::Relaxed);
        return Ok(());
    }

    let filter_hashes = |(_, hash, _): &(_, String, _)| -> bool { to_generate.contains(hash) };

    let data_filtered: Vec<_> = match to_generate.len() {
        0 => Vec::new(),
        1..1000 => data.into_iter().filter(filter_hashes).collect(),
        _ => data.into_par_iter().filter(filter_hashes).collect(),
    };

    let start_time = std::time::Instant::now();
    tauri::async_runtime::spawn_blocking(move || {
        let _ = app_handle.emit("thumbnail-generation", "start");
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(get_cpus())
            .stack_size(4 * 1024 * 1024)
            .build()
            .unwrap();

        for chunk in data_filtered.chunks(20) {
            pool.install(|| {
                chunk.par_iter().for_each(|(path, hash, media)| {
                    let _ = generate_thumbnail(path, media, hash, &thumbnails_dir);
                });
            });
        }

        let _ = app_handle.emit("thumbnail-generation", "finish");
        THUMBNAIL_GEN_FLAG.store(false, Ordering::Relaxed);
        let total_duration = start_time.elapsed();
        println!(
            "Total thumbnail generation completed in {:.2?}",
            total_duration
        );
    });

    Ok(())
}
