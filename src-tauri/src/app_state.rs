use crate::config_loader::Settings;
use crate::file_watcher::FileWatcherManager;
use r2d2_sqlite::SqliteConnectionManager;
use std::sync::{Arc, Mutex, RwLock};

/// Application state representation containing core components.
pub struct AppState {
    pub settings: Arc<RwLock<Settings>>,
    pub file_watcher: Mutex<FileWatcherManager>,
    pub pool: r2d2::Pool<SqliteConnectionManager>,
}
