use crate::config_loader::Settings;
use crate::data_sync::{FileMetadata, FileMetadataWithTags, MediaType};
use crate::file_watcher::FileWatcherManager;
use crate::tags_operations::Tag;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, ToSql};
use serde::Deserialize;
use std::collections::HashMap;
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
        StateError::Poison(err.to_string())
    }
}

pub type DbPool = r2d2::Pool<SqliteConnectionManager>;

pub struct AppState {
    pub settings: Arc<RwLock<Settings>>,
    pub file_watcher: Mutex<FileWatcherManager>,
    pub pool: DbPool,
}

#[derive(Deserialize)]
pub enum SortOption {
    Newest,
    Oldest,
    Largest,
    Smallest,
    Name,
}

impl SortOption {
    fn as_sql_str(&self) -> &'static str {
        match self {
            Self::Newest => "modified_at DESC",
            Self::Oldest => "modified_at ASC",
            Self::Largest => "size DESC",
            Self::Smallest => "size ASC",
            Self::Name => "path ASC",
        }
    }
}

#[derive(Deserialize)]
pub struct FileFilter {
    pub image: bool,
    pub video: bool,
    pub audio: bool,
    pub names: Option<Vec<String>>,
    pub tags: Option<Vec<String>>,
    pub extensions: Option<Vec<String>>,
}

impl FileFilter {
    pub fn is_active(&self) -> bool {
        let all_media = self.image && self.video && self.audio;
        !all_media
            || self.names.as_ref().is_some_and(|n| !n.is_empty())
            || self.tags.as_ref().is_some_and(|t| !t.is_empty())
            || self.extensions.as_ref().is_some_and(|e| !e.is_empty())
    }

    pub fn to_sql(&self) -> (String, Vec<Value>) {
        let mut conditions = Vec::with_capacity(5);
        let mut params = Vec::with_capacity(10);

        self.push_media_type_filter(&mut conditions, &mut params);
        self.push_extension_filter(&mut conditions, &mut params);
        self.push_name_filter(&mut conditions, &mut params);
        self.push_tag_filter(&mut conditions, &mut params);

        if conditions.is_empty() {
            (String::new(), params)
        } else {
            (format!("WHERE {}", conditions.join(" AND ")), params)
        }
    }

    fn push_media_type_filter(&self, conditions: &mut Vec<String>, params: &mut Vec<Value>) {
        let types: Vec<&str> = [
            (self.image, "image"),
            (self.video, "video"),
            (self.audio, "audio"),
        ]
        .into_iter()
        .filter(|(enabled, _)| *enabled)
        .map(|(_, name)| name)
        .collect();

        if types.is_empty() || types.len() == 3 {
            return;
        }

        let placeholders = vec!["?"; types.len()].join(", ");
        conditions.push(format!("media_type IN ({})", placeholders));

        params.extend(types.into_iter().map(|t| t.to_string().into()));
    }

    fn push_extension_filter(&self, conditions: &mut Vec<String>, params: &mut Vec<Value>) {
        let Some(extensions) = &self.extensions else {
            return;
        };
        if extensions.is_empty() {
            return;
        }

        let placeholders = vec!["?"; extensions.len()].join(", ");
        conditions.push(format!("extension IN ({})", placeholders));

        params.extend(extensions.iter().cloned().map(Value::from));
    }

    fn push_name_filter(&self, conditions: &mut Vec<String>, params: &mut Vec<Value>) {
        let Some(names) = &self.names else { return };
        if names.is_empty() {
            return;
        }

        let clauses = vec!["path LIKE '%' || ? || '%'"; names.len()].join(" OR ");
        conditions.push(format!("({})", clauses));

        params.extend(names.iter().cloned().map(Value::from));
    }

    fn push_tag_filter(&self, conditions: &mut Vec<String>, params: &mut Vec<Value>) {
        let Some(tags) = &self.tags else { return };
        if tags.is_empty() {
            return;
        }

        for tag in tags {
            let match_clause = Self::tag_match_clause(tag, params);

            conditions.push(format!(
                "EXISTS (
                    SELECT 1
                    FROM files_tags ft
                    INNER JOIN tags t ON ft.tag_id = t.id
                    WHERE ft.file_id = f.id AND {}
                )",
                match_clause
            ));
        }
    }

    fn tag_match_clause(tag: &str, params: &mut Vec<Value>) -> &'static str {
        let starts = tag.starts_with('*');
        let ends = tag.ends_with('*');
        let trimmed = tag.trim_matches('*');

        if trimmed.is_empty() {
            params.push(tag.to_string().into());
            return "t.name = ?";
        }

        params.push(trimmed.to_string().into());

        match (starts, ends) {
            (true, true) => "t.name LIKE '%' || ? || '%'",
            (true, false) => "t.name LIKE '%' || ?",
            (false, true) => "t.name LIKE ? || '%'",
            (false, false) => "t.name = ?",
        }
    }
}

impl AppState {
    const FILE_WITH_TAGS_SELECT: &'static str = "
        SELECT
                f.id, path, hash, media_type, mime_type, size,
                extension, width, height, duration, created_at, modified_at,
                GROUP_CONCAT(name, '\x1F') as tag_names
            FROM files f
            LEFT JOIN files_tags ft ON f.id = ft.file_id
            LEFT JOIN tags t ON ft.tag_id = t.id
    ";

    fn map_file_row(row: &rusqlite::Row) -> rusqlite::Result<FileMetadataWithTags> {
        let tag_names: Option<String> = row.get(12)?;
        let tags = tag_names
            .map(|names| names.split('\x1F').map(String::from).collect())
            .unwrap_or_default();

        Ok(FileMetadataWithTags {
            file_id: row.get(0)?,
            file_metadata: FileMetadata {
                path: row.get(1)?,
                hash: row.get(2)?,
                media_type: row.get(3)?,
                mime_type: row.get(4)?,
                size: row.get(5)?,
                extension: row.get(6)?,
                width: row.get(7)?,
                height: row.get(8)?,
                duration: row.get(9)?,
                created_at: row.get(10)?,
                modified_at: row.get(11)?,
            },
            tags,
        })
    }

    fn map_tag_row(row: &rusqlite::Row) -> rusqlite::Result<Tag> {
        Ok(Tag {
            tag_id: row.get(0)?,
            name: row.get(1)?,
        })
    }

    pub fn get_all_paths_hashes_and_types(
        &self,
    ) -> Result<Vec<(String, String, MediaType)>, StateError> {
        let conn = self.pool.get()?;
        let query = "SELECT path, hash, media_type FROM files";

        let mut stmt = conn.prepare_cached(query)?;
        let paths_iter =
            stmt.query_map(params![], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;

        let paths = paths_iter.collect::<rusqlite::Result<_>>()?;

        Ok(paths)
    }

    pub fn get_page(
        &self,
        page_num: u64,
        page_size: u64,
        sort_option: SortOption,
        file_filter: FileFilter,
    ) -> Result<Vec<FileMetadataWithTags>, StateError> {
        let offset = page_num.saturating_sub(1) * page_size;
        let conn = self.pool.get()?;

        let (where_clause, mut filter_params) = file_filter.to_sql();

        let query = format!(
            "{} {} GROUP BY f.id ORDER BY {} LIMIT ? OFFSET ?",
            Self::FILE_WITH_TAGS_SELECT,
            where_clause,
            sort_option.as_sql_str()
        );

        filter_params.push((page_size as i64).into());
        filter_params.push((offset as i64).into());

        let mut stmt = conn.prepare_cached(&query)?;

        let files_iter = stmt.query_map(params_from_iter(&filter_params), Self::map_file_row)?;

        let files = files_iter.collect::<rusqlite::Result<_>>()?;
        Ok(files)
    }

    pub fn get_file(&self, file_id: u64) -> Result<FileMetadataWithTags, StateError> {
        let conn = self.pool.get()?;

        let query = format!(
            "{} WHERE f.id = ? GROUP BY f.id",
            Self::FILE_WITH_TAGS_SELECT
        );

        let mut stmt = conn.prepare_cached(&query)?;
        let file = stmt.query_row(params![file_id], Self::map_file_row)?;
        Ok(file)
    }

    pub fn get_files_total_count(
        &self,
        file_filter: FileFilter,
    ) -> Result<(u64, bool), StateError> {
        let conn = self.pool.get()?;
        let (where_clause, filter_params) = &file_filter.to_sql();
        let query = format!("SELECT COUNT(*) FROM files f {}", where_clause);

        let mut stmt = conn.prepare_cached(&query)?;
        let count: u64 = stmt.query_row(params_from_iter(filter_params), |row| row.get(0))?;

        Ok((count, file_filter.is_active()))
    }

    pub fn get_tags(&self) -> Result<Vec<Tag>, StateError> {
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare_cached("SELECT id, name FROM tags ORDER BY name ASC")?;
        let tags_iter = stmt.query_map([], Self::map_tag_row)?;

        let tags = tags_iter.collect::<rusqlite::Result<_>>()?;
        Ok(tags)
    }

    pub fn get_tags_like_limit(&self, like: &str, limit: u64) -> Result<Vec<Tag>, StateError> {
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare_cached(
            "SELECT id, name FROM tags WHERE name LIKE '%' || ? || '%' ORDER BY name ASC LIMIT ? ",
        )?;
        let tags_iter = stmt.query_map(params![like, limit], Self::map_tag_row)?;

        let tags = tags_iter.collect::<rusqlite::Result<_>>()?;
        Ok(tags)
    }

    pub fn get_tags_with_count(&self) -> Result<HashMap<String, u64>, StateError> {
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare_cached(
            "SELECT name, COUNT(tag_id)
                FROM tags
                LEFT JOIN files_tags ON tag_id = id
                GROUP BY name
                ORDER BY name ASC LIMIT 100",
        )?;
        let tags_iter = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;

        let tags = tags_iter.collect::<rusqlite::Result<_>>()?;
        Ok(tags)
    }
}
