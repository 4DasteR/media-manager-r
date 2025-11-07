use crate::app_state::AppState;
use crate::application_error::ApplicationError;
use crate::config_loader::Settings;
use crate::data_sync;

#[tauri::command]
pub fn get_settings(state: tauri::State<AppState>) -> Result<Settings, ApplicationError> {
    Ok(state.settings.lock()?.clone())
}

#[tauri::command(rename_all = "snake_case")]
pub fn update_settings(
    state: tauri::State<AppState>,
    app_handle: tauri::AppHandle,
    directories: Vec<String>,
    page_size: u64,
) -> Result<bool, ApplicationError> {
    let (needs_rescan, sync_dirs) = {
        let mut settings = state.settings.lock()?;

        let directories_changed = settings.directories != directories;
        let page_size_changed = settings.page_size != page_size;

        if !directories_changed && !page_size_changed {
            return Ok(false);
        }

        if directories_changed {
            settings.directories = directories;
        }

        if page_size_changed {
            settings.page_size = page_size.max(12).min(18);
        }

        settings.save()?;

        (directories_changed, settings.directories.clone())
    };

    if needs_rescan {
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

            match data_sync::sync_database_with_filesystem(&mut conn, &sync_dirs) {
                _ => {
                    return;
                }
            }
        });
    }

    Ok(true)
}
