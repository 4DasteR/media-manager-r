use crate::config_loader::Settings;
use crate::file_watcher::FileWatcherManager;
use r2d2_sqlite::SqliteConnectionManager;
use std::sync::{Arc, Mutex, PoisonError, RwLock};

#[derive(thiserror::Error, Debug)]
pub enum StateError {
    #[error("Database connection pool error")]
    Connection(#[from] r2d2::Error),

    #[error("Database query error")]
    Query(#[from] rusqlite::Error),

    #[error("{0}")]
    Poison(String),
}

impl<T> From<PoisonError<T>> for StateError {
    fn from(err: PoisonError<T>) -> Self {
        Self::Poison(err.to_string())
    }
}

pub type DbPool = r2d2::Pool<SqliteConnectionManager>;

pub struct AppState {
    pub settings: Arc<RwLock<Settings>>,
    pub file_watcher: Mutex<FileWatcherManager>,
    pub pool: DbPool,
}