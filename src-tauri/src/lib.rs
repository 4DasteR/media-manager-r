mod app_state;
mod application_error;
mod commands;
mod config_loader;
mod file_watcher;
mod service;
mod sync;
mod thumbnail_gen;
mod util;

use crate::app_state::AppState;
use crate::commands::data_commands::*;
use crate::commands::settings_commands::*;
use crate::commands::thumbnail_commands::*;
use crate::config_loader::Settings;
use crate::file_watcher::FileWatcherManager;
use crate::service::tag_service::TagService;
use ffmpeg_sidecar::download::auto_download;
use service::tag_service;
use std::fs;
use std::sync::{Arc, Mutex, RwLock};
use sync::data_sync;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to resolve app data directory");

            fs::create_dir_all(&app_data_dir).expect("Failed to create app data directory");

            // Settings file setup
            let config_path = app_data_dir.join("config.toml");
            let settings = Settings::new(&config_path).expect("Failed to initialize settings");

            // FFmpeg download
            auto_download().expect("Failed to download ffmpeg");

            // Database pool setup
            let database_path = app_data_dir.join("data/data.db");
            let pool = data_sync::establish_pool(&database_path, 5)
                .expect("Failed to establish connection pool");

            // State initialization
            app.manage(AppState {
                settings: Arc::new(RwLock::new(settings)),
                file_watcher: Mutex::new(FileWatcherManager::new()),
                pool: pool.clone(),
            });

            let app_handle = app.handle().clone();
            let thumbnails_dir = util::get_thumbnails_dir(app_handle.clone())
                .expect("Failed to obtain thumbnails directory");
            fs::create_dir_all(thumbnails_dir).expect("Failed to create thumbnails directory");

            let state = app.state::<AppState>();

            let directories = state
                .settings
                .read()
                .expect("Failed to lock settings")
                .directories
                .clone();

            if !directories.is_empty() {
                let mut file_watcher = state
                    .file_watcher
                    .lock()
                    .expect("Failed to lock file watcher");

                if let Err(e) = file_watcher.start(app_handle, directories) {
                    eprintln!("Failed to start file watcher: {}", e);
                }
            }

            if let Ok(mut conn) = state.pool.clone().get() {
                if let Err(e) = TagService::seed(&mut conn) {
                    eprintln!("Failed to seed tags: {}", e);
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_page,
            get_settings,
            update_settings,
            start_sync,
            sync_thumbnails,
            get_tags_like,
            add_tag,
            delete_tag,
            get_additional_data,
            get_file,
            read_thumbnail,
            read_thumbnails,
            read_image_file,
            add_tag_to_file,
            remove_tag_from_file,
            move_file,
            delete_file,
            get_tags_with_count_paged,
            get_total_tags_count,
            import_tags_to_file,
            flip_file_favorited,
            add_container,
            delete_container,
            add_container_to_file,
            remove_container_from_file,
            get_total_containers_count,
            get_containers_like,
            get_containers_with_count_paged,
            get_thumbnails_dir,
            get_collections,
            add_collection_or_replace,
            delete_collection,
            get_collection_by_name,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
