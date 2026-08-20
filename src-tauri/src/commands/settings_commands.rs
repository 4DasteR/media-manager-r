use crate::app_state::AppState;
use crate::application_error::ApplicationError;
use crate::config_loader::Settings;
use crate::service::file_service::FileService;
use crate::util;
use crate::util::sync_app_data;
use std::path::PathBuf;

#[tauri::command]
pub fn get_settings(state: tauri::State<AppState>) -> Result<Settings, ApplicationError> {
    Ok(state.settings.read()?.clone())
}

#[tauri::command]
pub fn update_settings(
    state: tauri::State<AppState>,
    app_handle: tauri::AppHandle,
    directories: Vec<PathBuf>,
    thumbnails_dir: Option<PathBuf>,
) -> Result<bool, ApplicationError> {
    // Acquire read lock, to avoid deadlock further
    let old_thumbnails_dir = util::get_thumbnails_dir(app_handle.clone())?;

    let (needs_rescan, needs_thumbnail_move) = {
        // Acquire write lock
        let mut settings = state.settings.write()?;

        let directories_changed = settings.directories != directories;
        let thumbnails_dir_changed = settings.thumbnails_dir != thumbnails_dir;

        if !directories_changed && !thumbnails_dir_changed {
            return Ok(false);
        }

        if directories_changed {
            settings.directories = directories.clone();
        }

        if thumbnails_dir_changed {
            settings.thumbnails_dir = thumbnails_dir.clone();
        }

        settings.save()?;

        (directories_changed, thumbnails_dir_changed)
    };

    if needs_rescan {
        let rescan_handle = app_handle.clone();
        let sync_dirs = directories;
        let mut watcher = state.file_watcher.lock()?;
        if let Err(e) = watcher.start(app_handle.clone(), sync_dirs.clone()) {
            eprintln!("Failed to restart file watcher: {}", e);
        }

        let pool = state.pool.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let mut conn = match pool.get() {
                Ok(conn) => conn,
                Err(_) => {
                    return;
                }
            };
            sync_app_data(&rescan_handle, &mut conn, &sync_dirs);
        });
    }

    if needs_thumbnail_move {
        let old_thumbnails_dir_str = old_thumbnails_dir.clone();
        let new_thumbnails_dir = util::get_thumbnails_dir(app_handle)?;
        let settings_arc = state.settings.clone();
        tauri::async_runtime::spawn_blocking(move || {
            match FileService::move_files(&old_thumbnails_dir_str, &new_thumbnails_dir) {
                Ok(()) => {}
                Err(_) => {
                    if let Ok(mut settings) = settings_arc.write() {
                        settings.thumbnails_dir = Some(old_thumbnails_dir);
                        let _ = settings.save();
                    }
                }
            };
        });
    }

    Ok(true)
}
