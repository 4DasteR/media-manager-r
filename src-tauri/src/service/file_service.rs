use crate::data_sync::{
    DataSyncError, FileMetadata, FileMetadataExtended, FileMetadataWithTags, MediaType,
};
use crate::service::{collect_query, placeholders};
use chrono::NaiveDate;
use rayon::iter::ParallelIterator;
use rayon::prelude::IntoParallelRefIterator;
use rusqlite::types::Value;
use rusqlite::{params_from_iter, Connection, Row};
use serde::Deserialize;
use std::path::Path;
use std::{fs, io};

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
#[serde(tag = "type", content = "value")]
pub enum FilterDate {
    Exact(i64),
    Year(i32),
    Month(i32, u32),
    YearRange(i32, i32),
    Range(i64, i64),
    Before(i64),
    After(i64),
}

impl FilterDate {
    fn to_sql(&self, params: &mut Vec<Value>) -> String {
        match self {
            FilterDate::Exact(timestamp) => {
                let day_start = *timestamp;
                let day_end = day_start + 86400;
                params.push(Value::from(day_start));
                params.push(Value::from(day_end));
                "modified_at >= ? AND modified_at < ?".to_string()
            }
            FilterDate::Year(year) => {
                let year_start = Self::year_to_timestamp(*year);
                let year_end = Self::year_to_timestamp(*year + 1);
                params.push(Value::from(year_start));
                params.push(Value::from(year_end));
                "modified_at >= ? AND modified_at < ?".to_string()
            }
            FilterDate::Month(year, month) => {
                let month_start = Self::month_to_timestamp(*year, *month);
                let month_end = if *month == 12 {
                    Self::year_to_timestamp(*year + 1)
                } else {
                    Self::month_to_timestamp(*year, *month + 1)
                };
                params.push(Value::from(month_start));
                params.push(Value::from(month_end));
                "modified_at >= ? AND modified_at < ?".to_string()
            }
            FilterDate::YearRange(start_year, end_year) => {
                let start = Self::year_to_timestamp(*start_year);
                let end = Self::year_to_timestamp(*end_year + 1);
                params.push(Value::from(start));
                params.push(Value::from(end));
                "modified_at >= ? AND modified_at < ?".to_string()
            }
            FilterDate::Range(start, end) => {
                params.push(Value::from(*start));
                params.push(Value::from(*end));
                "modified_at BETWEEN ? AND ?".to_string()
            }
            FilterDate::Before(timestamp) => {
                params.push(Value::from(*timestamp));
                "modified_at < ?".to_string()
            }
            FilterDate::After(timestamp) => {
                params.push(Value::from(*timestamp));
                "modified_at > ?".to_string()
            }
        }
    }

    fn year_to_timestamp(year: i32) -> i64 {
        NaiveDate::from_ymd_opt(year, 1, 1)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp()
    }

    fn month_to_timestamp(year: i32, month: u32) -> i64 {
        NaiveDate::from_ymd_opt(year, month, 1)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp()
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
    pub exclude_tags: Option<Vec<String>>,
    pub extensions: Option<Vec<String>>,
    pub durations: Option<Vec<FilterDuration>>,
    pub containers: Option<Vec<String>>,
    pub dates: Option<Vec<FilterDate>>,
}

impl FileFilter {
    pub fn is_active(&self) -> bool {
        let all_media = self.image && self.video && self.audio;
        !all_media
            || self.only_favorites
            || self.has_values(|f| &f.names)
            || self.has_values(|f| &f.tags)
            || self.has_values(|f| &f.exclude_tags)
            || self.has_values(|f| &f.extensions)
            || self.has_values(|f| &f.durations)
            || self.has_values(|f| &f.containers)
            || self.has_values(|f| &f.dates)
    }

    pub fn to_sql(&self) -> (String, Vec<Value>) {
        let mut conditions = Vec::new();
        let mut params = Vec::new();

        self.push_media_type_filter(&mut conditions, &mut params);
        self.push_extension_filter(&mut conditions, &mut params);
        self.push_name_filter(&mut conditions, &mut params);
        self.push_tag_filter(&mut conditions, &mut params);
        self.push_exclude_tag_filter(&mut conditions, &mut params);
        self.push_favorites_filter(&mut conditions);
        self.push_duration_filter(&mut conditions, &mut params);
        self.push_container_filter(&mut conditions, &mut params);
        self.push_date_filter(&mut conditions, &mut params);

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
                if name.chars().count() < 3 {
                    params.push(Value::from(name.clone()));
                    "path LIKE '%' || ? || '%'".to_string()
                } else {
                    let clean_name = name.replace('"', "");
                    let match_query = format!("\"{}\"", clean_name);
                    params.push(Value::from(match_query));
                    "f.id IN (SELECT rowid FROM files_fts WHERE path MATCH ?)".to_string()
                }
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

    fn push_exclude_tag_filter(&self, conditions: &mut Vec<String>, params: &mut Vec<Value>) {
        let Some(exclude_tags) = self.exclude_tags.as_ref().filter(|t| !t.is_empty()) else {
            return;
        };

        for tag in exclude_tags {
            let match_clause = Self::tag_match_clause(tag, params);
            conditions.push(format!(
                "NOT EXISTS (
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

    fn push_container_filter(&self, conditions: &mut Vec<String>, params: &mut Vec<Value>) {
        let Some(containers) = self.containers.as_ref().filter(|c| !c.is_empty()) else {
            return;
        };

        for container in containers {
            params.push(Value::from(container.clone()));
            conditions.push(
                "EXISTS (
                    SELECT 1
                    FROM files_containers fc
                    INNER JOIN containers c ON fc.container_id = c.id
                    WHERE fc.file_id = f.id AND c.name = ?
                )"
                .to_string(),
            );
        }
    }

    fn push_date_filter(&self, conditions: &mut Vec<String>, params: &mut Vec<Value>) {
        let Some(dates) = self.dates.as_ref().filter(|d| !d.is_empty()) else {
            return;
        };

        let clauses: Vec<_> = dates.iter().map(|d| d.to_sql(params)).collect();

        conditions.push(format!("({})", clauses.join(" OR ")));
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

pub struct FileService;

impl FileService {
    fn map_file_row(row: &Row) -> rusqlite::Result<FileMetadataWithTags> {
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

    pub fn get_all_paths_hashes_and_types(
        conn: &Connection,
    ) -> Result<Vec<(String, String, MediaType)>, rusqlite::Error> {
        collect_query(
            conn,
            "SELECT path, hash, media_type FROM files",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
    }

    pub fn get_page(
        conn: &Connection,
        page_num: u64,
        page_size: u64,
        sort_option: SortOption,
        file_filter: FileFilter,
    ) -> Result<Vec<FileMetadataWithTags>, rusqlite::Error> {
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

        collect_query(conn, &query, params_from_iter(&params), Self::map_file_row)
    }

    pub fn get_file(
        conn: &Connection,
        file_id: u64,
    ) -> Result<FileMetadataExtended, rusqlite::Error> {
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
        conn: &Connection,
        file_filter: FileFilter,
    ) -> Result<(u64, bool), rusqlite::Error> {
        let (where_clause, filter_params) = file_filter.to_sql();
        let query = format!("SELECT COUNT(*) FROM files f {where_clause}");

        let mut stmt = conn.prepare_cached(&query)?;
        let count: u64 = stmt.query_row(params_from_iter(&filter_params), |row| row.get(0))?;

        Ok((count, file_filter.is_active()))
    }

    pub fn update_path(
        conn: &Connection,
        old_path: &str,
        new_path: &str,
    ) -> Result<(), DataSyncError> {
        conn.execute(
            "UPDATE files SET path = ? WHERE path = ?",
            [new_path, old_path],
        )?;
        Ok(())
    }

    pub fn delete(conn: &Connection, path: &str) -> Result<(), DataSyncError> {
        conn.execute("DELETE FROM files WHERE path = ?", [path])?;
        Ok(())
    }

    pub fn update_favorite(
        conn: &Connection,
        file_id: u64,
        is_favorited: bool,
    ) -> Result<(), DataSyncError> {
        let sql = if is_favorited {
            "INSERT OR IGNORE INTO files_containers VALUES (?, 0)"
        } else {
            "DELETE FROM files_containers WHERE file_id = ? AND container_id = 0"
        };

        conn.execute(sql, [file_id])?;

        Ok(())
    }

    pub fn move_files(from_path: &str, to_path: &str) -> Result<(), DataSyncError> {
        let from_dir = Path::new(from_path);
        let to_dir = Path::new(to_path);

        if !from_dir.exists() {
            return Err(DataSyncError::Other(format!(
                "Source path '{}' doesn't exist!",
                from_path
            )));
        }

        if !from_dir.is_dir() {
            return Err(DataSyncError::Other(format!(
                "Source path '{}' is not a directory!",
                from_path
            )));
        }

        let source_content = crate::data_sync::walk_dir(from_path);

        if source_content.is_empty() {
            return Err(DataSyncError::Other(format!(
                "Source directory '{}' is empty!",
                from_path
            )));
        }

        let errors: Vec<String> = source_content
            .par_iter()
            .filter_map(|file| match Self::move_file(file, from_dir, to_dir) {
                Ok(_) => None,
                Err(e) => Some(format!("{}: {}", file, e)),
            })
            .collect();

        Self::cleanup_empty_dirs(from_dir);

        if errors.is_empty() {
            Ok(())
        } else {
            Err(DataSyncError::Other(format!(
                "Failed to move {} file(s):\n{}",
                errors.len(),
                errors.join("\n")
            )))
        }
    }

    fn move_file(file: &str, from_dir: &Path, to_dir: &Path) -> Result<(), DataSyncError> {
        let source_path = Path::new(file);
        let relative_path = source_path
            .strip_prefix(from_dir)
            .map_err(|e| DataSyncError::Other(e.to_string()))?;
        let destination_path = to_dir.join(relative_path);

        if let Some(parent) = destination_path.parent() {
            fs::create_dir_all(parent)?;
        }

        match fs::rename(source_path, &destination_path) {
            Ok(_) => Ok(()),
            Err(e) => {
                if e.kind() == io::ErrorKind::CrossesDevices {
                    fs::copy(source_path, destination_path)?;
                    fs::remove_file(source_path)?;
                    Ok(())
                } else {
                    Err(DataSyncError::Io(e))
                }
            }
        }
    }

    pub fn rename_or_move_file(old_path: &str, new_path: &str) -> Result<(), io::Error> {
        let source = Path::new(old_path);
        let dest = Path::new(new_path);

        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }

        match fs::rename(source, dest) {
            Ok(_) => Ok(()),
            Err(e) => {
                if e.kind() == io::ErrorKind::CrossesDevices {
                    fs::copy(source, dest)?;
                    fs::remove_file(source)?;
                    Ok(())
                } else {
                    Err(e)
                }
            }
        }
    }

    fn cleanup_empty_dirs(dir: &Path) {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.is_dir() {
                    Self::cleanup_empty_dirs(&path);
                    let _ = fs::remove_dir(&path);
                }
            }
        }
    }
}
