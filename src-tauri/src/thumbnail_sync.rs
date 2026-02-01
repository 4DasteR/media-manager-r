use crate::app_state::AppState;
use crate::application_error::ApplicationError;
use crate::data_sync;
use crate::thumbnail_gen::{delete_thumbnail, generate_thumbnail};
use crate::util::get_cpus;
use ahash::AHashSet;
use rayon::iter::IntoParallelIterator;
use rayon::iter::ParallelIterator;
use std::path::Path;
use std::sync::OnceLock;
use tauri::{Emitter, Manager};

static THUMBNAIL_POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();

fn get_thumbnail_pool() -> &'static rayon::ThreadPool {
    THUMBNAIL_POOL.get_or_init(|| {
        let num_cpus = get_cpus().saturating_sub(1).max(1);
        rayon::ThreadPoolBuilder::new()
            .num_threads(num_cpus)
            .build()
            .expect("Failed to create thumbnail thread pool")
    })
}

pub async fn sync(
    app_handle: &tauri::AppHandle,
    thumbnails_dir: &str,
) -> Result<(), ApplicationError> {
    let state: tauri::State<AppState> = app_handle.state();
    let thumbnails_dir_for_scan = thumbnails_dir.to_string();

    let (db_data, existing_thumbnails) = tokio::try_join!(
        async {
            state
                .get_all_paths_hashes_and_types()
                .map_err(ApplicationError::from)
        },
        async {
            tauri::async_runtime::spawn_blocking(move || -> AHashSet<String> {
                data_sync::get_thumbnails(&thumbnails_dir_for_scan)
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

    if !to_delete.is_empty() {
        let thumbnail_dir_clone = thumbnails_dir.to_string();
        let _ = tauri::async_runtime::spawn_blocking(move || {
            let _ = delete_thumbnail(&thumbnail_dir_clone, to_delete);
        })
        .await;
    }

    let mut tasks: Vec<_> = db_data
        .into_iter()
        .filter(|(_, hash, _)| !existing_thumbnails.contains(hash))
        .collect();

    if tasks.is_empty() {
        return Ok(());
    }

    tasks.sort_unstable_by(|(path_a, _, type_a), (path_b, _, type_b)| {
        type_a.cmp(type_b).then_with(|| {
            let dir_a = Path::new(path_a).parent();
            let dir_b = Path::new(path_b).parent();
            dir_a.cmp(&dir_b).then_with(|| path_a.cmp(path_b))
        })
    });

    let app_handle_clone = app_handle.clone();
    let thumbnails_dir_clone = thumbnails_dir.to_string();

    tauri::async_runtime::spawn_blocking(move || {
        let _ = app_handle_clone.emit("thumbnail-generation", "start");
        let start_time = std::time::Instant::now();

        let pool = get_thumbnail_pool();

        pool.install(|| {
            tasks.into_par_iter().for_each(|(path, hash, media)| {
                let _ = generate_thumbnail(&path, &media, &hash, &thumbnails_dir_clone);
            });
        });

        let _ = app_handle_clone.emit("thumbnail-generation", "finish");

        println!(
            "Thumbnail generation batch completed in {:.2?}",
            start_time.elapsed()
        );
    })
    .await?;

    Ok(())
}
