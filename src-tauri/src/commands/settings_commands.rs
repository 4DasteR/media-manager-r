use crate::app_state::AppState;
use crate::application_error::ApplicationError;
use crate::config_loader::Settings;
use crate::data_sync;
use crate::data_sync::move_files;
use crate::thumbnail_gen::THUMBNAIL_PREFIX;
use crate::util::get_dir_or_app_data;

#[tauri::command]
pub fn get_settings(state: tauri::State<AppState>) -> Result<Settings, ApplicationError> {
    Ok(state.settings.lock()?.clone())
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_settings(
    state: tauri::State<AppState>,
    app_handle: tauri::AppHandle,
    directories: Vec<String>,
    thumbnails_dir: Option<String>,
    page_size: u64,
) -> Result<bool, ApplicationError> {
    let (needs_rescan, needs_thumbnail_move, old_thumbnails_dir) = {
        let mut settings = state.settings.lock()?;

        let directories_changed = settings.directories != directories;
        let page_size_changed = settings.page_size != page_size;
        let thumbnails_dir_changed = settings.thumbnails_dir != thumbnails_dir;
        let old_thumbnails_dir = settings.thumbnails_dir.clone();

        if !directories_changed && !page_size_changed && !thumbnails_dir_changed {
            return Ok(false);
        }

        if directories_changed {
            settings.directories = directories.clone();
        }

        if page_size_changed {
            settings.page_size = page_size.max(12).min(18);
        }

        if thumbnails_dir_changed {
            settings.thumbnails_dir = thumbnails_dir.clone();
        }

        settings.save()?;

        (
            directories_changed,
            thumbnails_dir_changed,
            old_thumbnails_dir,
        )
    };

    if needs_rescan {
        let sync_dirs = directories;
        let mut watcher = state.file_watcher.lock()?;
        if let Err(e) = watcher.start(sync_dirs.clone(), state.pool.clone(), app_handle.clone()) {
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

            let _ = data_sync::sync_database_with_filesystem(&mut conn, &sync_dirs);
        });
    }

    if needs_thumbnail_move {
        let old_thumbnails_dir_str =
            get_dir_or_app_data(&old_thumbnails_dir, &app_handle, THUMBNAIL_PREFIX)?;
        let new_thumbnails_dir =
            get_dir_or_app_data(&thumbnails_dir, &app_handle, THUMBNAIL_PREFIX)?;
        let settings_arc = state.settings.clone();
        tauri::async_runtime::spawn_blocking(move || {
            match move_files(&old_thumbnails_dir_str, &new_thumbnails_dir) {
                Ok(true) => {}
                Ok(false) | Err(_) => {
                    if let Ok(mut settings) = settings_arc.lock() {
                        settings.thumbnails_dir = old_thumbnails_dir;
                        let _ = settings.save();
                    }
                }
            };
        });
    }

    Ok(true)
}
