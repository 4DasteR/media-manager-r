mod app_state;
mod commands;
mod config_loader;
mod data_sync;

mod application_error;
mod thumbnail_gen;

use crate::app_state::AppState;
use crate::commands::data_commands::*;
use crate::commands::settings_commands::*;
use crate::commands::thumbnail_commands::*;
use crate::config_loader::Settings;
use ffmpeg_sidecar::download::auto_download;
use std::sync::Mutex;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let settings = Settings::new().expect("Failed to initialize settings");
    auto_download().expect("Failed to download ffmpeg");
    let pool = data_sync::establish_pool(5).expect("Failed to establish connection pool");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState {
            settings: Mutex::new(settings),
            pool: pool.clone(),
        })
        .invoke_handler(tauri::generate_handler![
            get_files_by_page,
            get_settings,
            update_settings,
            start_sync,
            sync_thumbnails
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
