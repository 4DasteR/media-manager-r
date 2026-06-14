use crate::config_loader::Settings;
use crate::data_sync::{FileMetadata, FileMetadataExtended, FileMetadataWithTags, MediaType};
use crate::file_watcher::FileWatcherManager;
use crate::tags_operations::Tag;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter};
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
        Self::Poison(err.to_string())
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
            Self::Name => "path COLLATE NOCASE ASC",
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum FilterDuration {
    Exact(i64),
    Range(i64, i64),
    GreaterThan(i64),
    GreaterThanEq(i64),
    LessThan(i64),
    LessThanEq(i64),
}

impl FilterDuration {
    fn to_sql(&self, params: &mut Vec<Value>) -> String {
        match self {
            FilterDuration::Exact(n) => {
                params.push(Value::from(*n));
                "duration = ?".to_string()
            }
            FilterDuration::Range(min, max) => {
                params.push(Value::from(*min));
                params.push(Value::from(*max));
                "duration BETWEEN ? AND ?".to_string()
            }
            FilterDuration::GreaterThan(n) => {
                params.push(Value::from(*n));
                "duration > ?".to_string()
            }
            FilterDuration::GreaterThanEq(n) => {
                params.push(Value::from(*n));
                "duration >= ?".to_string()
            }
            FilterDuration::LessThan(n) => {
                params.push(Value::from(*n));
                "duration < ?".to_string()
            }
            FilterDuration::LessThanEq(n) => {
                params.push(Value::from(*n));
                "duration <= ?".to_string()
            }
        }
    }
}

#[derive(Deserialize)]
pub struct FileFilter {
    pub image: bool,
    pub video: bool,
    pub audio: bool,
    pub only_favorites: bool,
    pub names: Option<Vec<String>>,
    pub tags: Option<Vec<String>>,
    pub extensions: Option<Vec<String>>,
    pub durations: Option<Vec<FilterDuration>>,
}

impl FileFilter {
    pub fn is_active(&self) -> bool {
        let all_media = self.image && self.video && self.audio;
        !all_media
            || self.only_favorites
            || self.has_values(|f| &f.names)
            || self.has_values(|f| &f.tags)
            || self.has_values(|f| &f.extensions)
            || self.has_values(|f| &f.durations)
    }

    pub fn to_sql(&self) -> (String, Vec<Value>) {
        let mut conditions = Vec::new();
        let mut params = Vec::new();

        self.push_media_type_filter(&mut conditions, &mut params);
        self.push_extension_filter(&mut conditions, &mut params);
        self.push_name_filter(&mut conditions, &mut params);
        self.push_tag_filter(&mut conditions, &mut params);
        self.push_favorites_filter(&mut conditions);
        self.push_duration_filter(&mut conditions, &mut params);

        let clause = if conditions.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", conditions.join(" AND "))
        };

        (clause, params)
    }

    fn has_values<T, F: Fn(&Self) -> &Option<Vec<T>>>(&self, field: F) -> bool {
        field(self).as_ref().is_some_and(|v| !v.is_empty())
    }

    fn push_media_type_filter(&self, conditions: &mut Vec<String>, params: &mut Vec<Value>) {
        let types: Vec<&str> = [
            (self.image, "image"),
            (self.video, "video"),
            (self.audio, "audio"),
        ]
        .into_iter()
        .filter_map(|(enabled, name)| enabled.then_some(name))
        .collect();

        if types.is_empty() || types.len() == 3 {
            return;
        }

        let placeholders = placeholders(types.len());
        conditions.push(format!("media_type IN ({placeholders})"));
        params.extend(types.into_iter().map(|t| Value::from(t.to_string())));
    }

    fn push_extension_filter(&self, conditions: &mut Vec<String>, params: &mut Vec<Value>) {
        let Some(extensions) = self.extensions.as_ref().filter(|v| !v.is_empty()) else {
            return;
        };

        let placeholders = placeholders(extensions.len());
        conditions.push(format!("extension IN ({placeholders})"));
        params.extend(extensions.iter().cloned().map(Value::from));
    }

    fn push_name_filter(&self, conditions: &mut Vec<String>, params: &mut Vec<Value>) {
        let Some(names) = self.names.as_ref().filter(|n| !n.is_empty()) else {
            return;
        };

        let clauses: Vec<_> = names
            .iter()
            .map(|name| {
                params.push(Value::from(name.clone()));
                "path LIKE '%' || ? || '%'".to_string()
            })
            .collect();

        conditions.push(format!("({})", clauses.join(" OR ")));
    }

    fn push_tag_filter(&self, conditions: &mut Vec<String>, params: &mut Vec<Value>) {
        let Some(tags) = self.tags.as_ref().filter(|t| !t.is_empty()) else {
            return;
        };

        for tag in tags {
            let match_clause = Self::tag_match_clause(tag, params);
            conditions.push(format!(
                "EXISTS (
                    SELECT 1
                    FROM files_tags ft
                    INNER JOIN tags t ON ft.tag_id = t.id
                    WHERE ft.file_id = f.id AND {match_clause}
                )"
            ));
        }
    }

    fn push_favorites_filter(&self, conditions: &mut Vec<String>) {
        if !self.only_favorites {
            return;
        }

        conditions.push(
            "EXISTS (
                SELECT 1
                FROM files_containers fc
                WHERE fc.file_id = f.id AND fc.container_id = 0
            )"
            .to_string(),
        );
    }

    fn push_duration_filter(&self, conditions: &mut Vec<String>, params: &mut Vec<Value>) {
        let Some(durations) = self.durations.as_ref().filter(|d| !d.is_empty()) else {
            return;
        };

        let clauses: Vec<_> = durations.iter().map(|d| d.to_sql(params)).collect();

        conditions.push(format!(
            "duration IS NOT NULL AND ({})",
            clauses.join(" OR ")
        ));
    }

    fn tag_match_clause(tag: &str, params: &mut Vec<Value>) -> &'static str {
        let trimmed = tag.trim_matches('*');

        if trimmed.is_empty() {
            params.push(Value::from(tag.to_string()));
            return "t.name = ?";
        }

        let sanitized = trimmed.replace('%', "\\%").replace('_', "\\_");
        params.push(Value::from(sanitized.to_string()));

        match (tag.starts_with('*'), tag.ends_with('*')) {
            (true, true) => "t.name LIKE '%' || ? || '%' ESCAPE '\\'",
            (true, false) => "t.name LIKE '%' || ? ESCAPE '\\'",
            (false, true) => "t.name LIKE ? || '%' ESCAPE '\\'",
            (false, false) => "t.name = ?",
        }
    }
}

fn placeholders(n: usize) -> String {
    vec!["?"; n].join(", ")
}

struct SearchClause<'a>(Option<&'a str>);

impl<'a> SearchClause<'a> {
    fn new(search: Option<&'a str>) -> Self {
        Self(search.filter(|s| !s.is_empty()))
    }

    fn as_sql_str(&self) -> &'static str {
        if self.0.is_some() {
            "WHERE name LIKE '%' || ? || '%'"
        } else {
            ""
        }
    }
}

impl AppState {
    fn map_file_row(row: &rusqlite::Row) -> rusqlite::Result<FileMetadataWithTags> {
        let tags: Vec<String> = row
            .get::<_, Option<String>>(12)?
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

    fn map_row_to_string_number(row: &rusqlite::Row) -> rusqlite::Result<(String, u64)> {
        Ok((row.get(0)?, row.get(1)?))
    }

    fn collect_query<T, P, F>(
        &self,
        query: &str,
        params: P,
        map_fn: F,
    ) -> Result<Vec<T>, StateError>
    where
        P: rusqlite::Params,
        F: FnMut(&rusqlite::Row) -> rusqlite::Result<T>,
    {
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare_cached(query)?;
        let rows = stmt
            .query_map(params, map_fn)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn get_all_paths_hashes_and_types(
        &self,
    ) -> Result<Vec<(String, String, MediaType)>, StateError> {
        self.collect_query("SELECT path, hash, media_type FROM files", [], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
    }

    pub fn get_page(
        &self,
        page_num: u64,
        page_size: u64,
        sort_option: SortOption,
        file_filter: FileFilter,
    ) -> Result<Vec<FileMetadataWithTags>, StateError> {
        let offset = page_num.saturating_sub(1).saturating_mul(page_size);
        let (where_clause, mut params) = file_filter.to_sql();

        let query = format!(
            "SELECT
                f.id, f.path, f.hash, f.media_type, f.mime_type, f.size,
                f.extension, f.width, f.height, f.duration, f.created_at, f.modified_at,
                (SELECT GROUP_CONCAT(t.name, '\x1F')
                 FROM files_tags ft
                 JOIN tags t ON ft.tag_id = t.id
                 WHERE ft.file_id = f.id
                ) as tag_names
            FROM files f
            {where_clause}
            ORDER BY {}
            LIMIT ? OFFSET ?",
            sort_option.as_sql_str(),
        );

        params.push(Value::from(page_size as i64));
        params.push(Value::from(offset as i64));

        self.collect_query(&query, params_from_iter(&params), Self::map_file_row)
    }

    pub fn get_file(&self, file_id: u64) -> Result<FileMetadataExtended, StateError> {
        let conn = self.pool.get()?;

        let query = "
            SELECT
                f.id, f.path, f.hash, f.media_type, f.mime_type, f.size,
                f.extension, f.width, f.height, f.duration, f.created_at, f.modified_at,
                (SELECT GROUP_CONCAT(t.name, '\x1F')
                 FROM files_tags ft
                 INNER JOIN tags t ON ft.tag_id = t.id
                 WHERE ft.file_id = f.id
                ) as tag_names,
                (SELECT GROUP_CONCAT(c.name, '\x1F')
                 FROM files_containers fc
                 INNER JOIN containers c ON fc.container_id = c.id
                 WHERE fc.file_id = f.id
                ) as container_names
            FROM files f
            WHERE f.id = ?
        ";

        let mut stmt = conn.prepare_cached(query)?;

        let result = stmt.query_row([file_id], |row| {
            let file_metadata_with_tags = Self::map_file_row(row)?;

            let mut containers: Vec<String> = row
                .get::<_, Option<String>>(13)?
                .map(|s| s.split('\x1F').map(String::from).collect())
                .unwrap_or_default();

            let favorited = containers.iter().any(|c| c == "favorites");
            containers.retain(|c| c != "favorites");

            Ok(FileMetadataExtended {
                file_metadata_with_tags,
                favorited,
                containers,
            })
        })?;

        Ok(result)
    }

    pub fn get_files_total_count(
        &self,
        file_filter: FileFilter,
    ) -> Result<(u64, bool), StateError> {
        let conn = self.pool.get()?;
        let (where_clause, filter_params) = file_filter.to_sql();
        let query = format!("SELECT COUNT(*) FROM files f {where_clause}");

        let mut stmt = conn.prepare_cached(&query)?;
        let count: u64 = stmt.query_row(params_from_iter(&filter_params), |row| row.get(0))?;

        Ok((count, file_filter.is_active()))
    }

    pub fn get_tags_like_limit(
        &self,
        like: &str,
        limit: Option<u64>,
    ) -> Result<Vec<Tag>, StateError> {
        let query_limit = limit.and_then(|n| i64::try_from(n).ok()).unwrap_or(-1);

        self.collect_query(
            "SELECT id, name FROM tags WHERE name LIKE '%' || ? || '%' ORDER BY name ASC LIMIT ?",
            params![like, query_limit],
            Self::map_tag_row,
        )
    }

    pub fn get_tags_with_count_paged(
        &self,
        page_num: u64,
        page_size: u64,
        search: Option<&str>,
    ) -> Result<HashMap<String, u64>, StateError> {
        let offset = page_num.saturating_sub(1).saturating_mul(page_size);
        let search = SearchClause::new(search);

        let query = format!(
            "SELECT t.name, COUNT(ft.tag_id)
             FROM tags t
             LEFT JOIN files_tags ft ON ft.tag_id = t.id
             {}
             GROUP BY t.id
             ORDER BY t.name COLLATE NOCASE ASC
             LIMIT ? OFFSET ?",
            search.as_sql_str()
        );

        let rows: Vec<(String, u64)> = match search.0 {
            Some(s) => self.collect_query(
                &query,
                params![s, page_size, offset],
                Self::map_row_to_string_number,
            )?,
            None => {
                self.collect_query(&query, [page_size, offset], Self::map_row_to_string_number)?
            }
        };

        Ok(rows.into_iter().collect())
    }

    pub fn get_total_table_count(&self, table_name: &str, search: Option<&str>) -> Result<u64, StateError> {
        let conn = self.pool.get()?;
        let search = SearchClause::new(search);

        let query = format!("SELECT COUNT(*) FROM {table_name} {}", search.as_sql_str());
        let mut stmt = conn.prepare_cached(&query)?;
        let count: u64 = match search.0 {
            Some(s) => stmt.query_row([s], |row| row.get(0)),
            None => stmt.query_row([], |row| row.get(0)),
        }?;

        Ok(count)
    }
}
