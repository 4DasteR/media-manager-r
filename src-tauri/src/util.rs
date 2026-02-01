use crate::application_error::ApplicationError;
use tauri::Manager;

pub fn get_dir_or_app_data(
    dir: &Option<String>,
    app_handle: &tauri::AppHandle,
    app_dir_parent: &Option<&str>,
) -> Result<String, ApplicationError> {
    Ok(match dir {
        Some(dir) => dir.clone(),
        None => {
            let app_dir = app_handle
                .path()
                .app_data_dir()?
                .to_string_lossy()
                .to_string();
            let prefix = match app_dir_parent {
                Some(prefix) => format!("{}/", prefix),
                None => "".to_string(),
            };
            format!("{}{}", prefix, app_dir)
        }
    })
}

pub fn get_cpus() -> usize {
    (num_cpus::get_physical() * 3 / 5).max(1)
}
