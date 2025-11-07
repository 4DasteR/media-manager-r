use crate::config_loader::Settings;
use crate::data_sync::{FileMetadata, MediaType};
use crate::file_watcher::FileWatcherManager;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{params, Row};
use std::sync::{Mutex, PoisonError};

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
        StateError::Poison(err.to_string())
    }
}

pub type DbPool = r2d2::Pool<SqliteConnectionManager>;

pub struct AppState {
    pub settings: Mutex<Settings>,
    pub file_watcher: Mutex<FileWatcherManager>,
    pub pool: DbPool,
}

fn row_to_file_metadata(row: &Row) -> rusqlite::Result<FileMetadata> {
    Ok(FileMetadata {
        path: row.get(0)?,
        hash: row.get(1)?,
        media_type: row.get(2)?,
        mime_type: row.get(3)?,
        size: row.get(4)?,
        extension: row.get(5)?,
        width: row.get(6)?,
        height: row.get(7)?,
        duration: row.get(8)?,
        created_at: row.get(9)?,
        modified_at: row.get(10)?,
    })
}

impl AppState {
    pub fn get_all_paths_hashes_and_types(
        &self,
    ) -> Result<Vec<(String, String, MediaType)>, StateError> {
        let conn = self.pool.get()?;
        let query = "SELECT path, hash, media_type FROM files ORDER BY modified_at DESC";

        let mut stmt = conn.prepare(query)?;
        let paths_iter =
            stmt.query_map(params![], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;

        let paths = paths_iter.collect::<rusqlite::Result<Vec<_>>>()?;

        Ok(paths)
    }

    pub fn get_page(&self, page_num: u64) -> Result<Vec<FileMetadata>, StateError> {
        let (page_size, offset) = {
            let settings = self.settings.lock()?;
            let page_size = settings.page_size;
            let offset = page_num.saturating_sub(1) * page_size;
            (page_size, offset)
        };

        let conn = self.pool.get()?;
        let query = "SELECT path, hash, media_type, mime_type, size, extension, width, height, duration, created_at, modified_at FROM files ORDER BY modified_at DESC LIMIT ?1 OFFSET ?2";

        let mut stmt = conn.prepare(&query)?;
        let files_iter = stmt.query_map(params![page_size, offset], row_to_file_metadata)?;

        let files = files_iter.collect::<rusqlite::Result<Vec<_>>>()?;

        Ok(files)
    }
}
