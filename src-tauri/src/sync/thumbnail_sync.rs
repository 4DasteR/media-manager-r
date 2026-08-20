use crate::app_state::AppState;
use crate::application_error::ApplicationError;
use crate::service::file_service::FileService;
use crate::sync::data_sync;
use crate::thumbnail_gen::{delete_thumbnail, generate_thumbnail};
use crate::util::get_cpus;
use ahash::AHashSet;
use rayon::iter::IntoParallelIterator;
use rayon::iter::ParallelIterator;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use tauri::{Emitter, Manager};

/// Thread pool for thumbnail operations.
static THUMBNAIL_POOL: LazyLock<rayon::ThreadPool> = LazyLock::new(|| {
    rayon::ThreadPoolBuilder::new()
        .num_threads(get_cpus())
        .build()
        .expect("Failed to create thumbnail thread pool")
});

/// Synchronizes all thumbnails in the given directory with their corresponding files in the database.
///
/// # Arguments
/// * `app_handle` - reference to the application handle.
/// * `thumbnails_dir` - absolute path to the thumbnails directory.
///
/// # Errors
/// Returns `Err` if:
/// * Database connection cannot be established.
/// * Files' paths, hashes, and types cannot be obtained from the database.
/// * Thumbnails' paths cannot be obtained from the given directory.
/// * Thumbnail generation fails.
///
pub async fn sync(
    app_handle: &tauri::AppHandle,
    thumbnails_dir: &Path,
) -> Result<(), ApplicationError> {
    let state: tauri::State<AppState> = app_handle.state();
    let thumbnails_dir_for_scan = thumbnails_dir.to_path_buf();

    // Loading file data from the database
    // Loading paths of existing thumbnails in given directory.
    let (db_data, existing_thumbnails) = tokio::try_join!(
        async {
            let pool = state.pool.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let conn = pool
                    .get()
                    .map_err(|e| ApplicationError::Other(e.to_string()))?;
                FileService::get_all_paths_hashes_and_types(&conn).map_err(ApplicationError::from)
            })
            .await?
        },
        async {
            tauri::async_runtime::spawn_blocking(move || -> AHashSet<String> {
                data_sync::get_thumbnails_hashes(&thumbnails_dir_for_scan)
                    .into_iter()
                    .collect()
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

    // Deletes thumbnails for files that are no longer in the database
    if !to_delete.is_empty() {
        let thumbnail_dir_path = PathBuf::from(thumbnails_dir);
        let _ = tauri::async_runtime::spawn_blocking(move || {
            let _ = delete_thumbnail(thumbnail_dir_path, to_delete);
        })
        .await;
    }

    // Creates vector of the hashes to be used as new thumbnail generation tasks
    let mut tasks: Vec<_> = db_data
        .into_iter()
        .filter(|(_, hash, _)| !existing_thumbnails.contains(hash))
        .collect();

    if tasks.is_empty() {
        return Ok(());
    }

    // Optimize new thumbnail generation tasks
    // by organizing tasks by their type and directories for more efficient reads
    tasks.sort_unstable_by(|(path_a, _, type_a), (path_b, _, type_b)| {
        type_a.cmp(type_b).then_with(|| {
            let dir_a = Path::new(path_a).parent();
            let dir_b = Path::new(path_b).parent();
            dir_a.cmp(&dir_b).then_with(|| path_a.cmp(path_b))
        })
    });

    let app_handle_clone = app_handle.clone();
    let thumbnails_dir_clone = thumbnails_dir.to_path_buf();

    // Thumbnail generation
    tauri::async_runtime::spawn_blocking(move || {
        let _ = app_handle_clone.emit("thumbnail-generation", "start");
        let start_time = std::time::Instant::now();

        THUMBNAIL_POOL.install(|| {
            tasks.into_par_iter().for_each(|(path, hash, media)| {
                let _ = generate_thumbnail(&path, media, &hash, &thumbnails_dir_clone);
            });
        });

        let _ = app_handle_clone.emit("thumbnail-generation", "finish");

        let elapsed = start_time.elapsed();
        println!("Thumbnail generation batch completed in {:.2?}", elapsed);
    })
    .await?;

    Ok(())
}
