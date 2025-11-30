use crate::config_loader::Settings;
use crate::data_sync::{FileMetadata, FileMetadataWithTags, MediaType};
use crate::file_watcher::FileWatcherManager;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::params;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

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
    pub settings: Arc<Mutex<Settings>>,
    pub file_watcher: Mutex<FileWatcherManager>,
    pub pool: DbPool,
}

#[derive(Debug, Deserialize)]
pub enum SortOption {
    Newest,
    Oldest,
    Largest,
    Smallest,
    Name,
}

impl SortOption {
    fn as_sql_str(&self) -> &str {
        match self {
            Self::Newest => "modified_at DESC",
            Self::Oldest => "modified_at ASC",
            Self::Largest => "size DESC",
            Self::Smallest => "size ASC",
            Self::Name => "path ASC",
        }
    }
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

        let paths = paths_iter.collect::<rusqlite::Result<_>>()?;

        Ok(paths)
    }

    pub fn get_page(
        &self,
        page_num: u64,
        sort_option: SortOption,
    ) -> Result<Vec<FileMetadataWithTags>, StateError> {
        let (page_size, offset) = {
            let settings = self.settings.lock()?;
            let page_size = settings.page_size;
            let offset = page_num.saturating_sub(1) * page_size;
            (page_size, offset)
        };

        let conn = self.pool.get()?;

        let query = format!(
            "SELECT
                path, hash, media_type, mime_type, size,
                extension, width, height, duration, created_at, modified_at,
                GROUP_CONCAT(name) as tag_names
            FROM files f
            LEFT JOIN files_tags ft ON f.id = ft.file_id
            LEFT JOIN tags t ON ft.tag_id = t.id
            GROUP BY f.id
            ORDER BY {}
            LIMIT ?1 OFFSET ?2",
            sort_option.as_sql_str()
        );

        let mut stmt = conn.prepare(&query)?;
        let files_iter = stmt.query_map(params![page_size, offset], |row| {
            let tag_names: Option<String> = row.get(11)?;
            let tags = tag_names
                .map(|names| names.split(',').map(String::from).collect())
                .unwrap_or_default();

            Ok(FileMetadataWithTags {
                file_metadata: FileMetadata {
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
                },
                tags,
            })
        })?;

        let files = files_iter.collect::<rusqlite::Result<_>>()?;
        Ok(files)
    }

    pub fn get_tags(&self) -> Result<Vec<String>, StateError> {
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare("SELECT name FROM tags ORDER BY name ASC")?;
        let tags_iter = stmt.query_map([], |row| row.get(0))?;

        let tags = tags_iter.collect::<rusqlite::Result<_>>()?;
        Ok(tags)
    }

    pub fn get_tags_with_count(&self) -> Result<HashMap<String, u64>, StateError> {
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare(
            "SELECT name, COUNT(tag_id)
                FROM tags
                LEFT JOIN files_tags ON tag_id = id
                GROUP BY name
                ORDER BY name ASC",
        )?;
        let tags_iter = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;

        let tags = tags_iter.collect::<rusqlite::Result<_>>()?;
        Ok(tags)
    }
}
