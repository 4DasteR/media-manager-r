use crate::service::{collect_query, placeholders};
use crate::sync::data_sync::{
    walk_dir, FileMetadata, FileMetadataExtended, FileMetadataWithTags, MediaType,
};
use crate::sync::volume_sync::get_volume_id_for_path_db;
use crate::sync::DataSyncError;
use chrono::NaiveDate;
use rayon::iter::ParallelIterator;
use rayon::prelude::IntoParallelRefIterator;
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, Row};
use serde::Deserialize;
use std::path::Path;
use std::{fs, io};

/// Type representing sorting options for querying files from the database.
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
            Self::Newest => "f.modified_at DESC",
            Self::Oldest => "f.modified_at ASC",
            Self::Largest => "f.size DESC",
            Self::Smallest => "f.size ASC",
            Self::Name => "f.path COLLATE NOCASE ASC",
        }
    }
}

/// Type representing filtering rules for the duration of the files.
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
    /// Parses enum value into proper snippet of query with placeholder values
    /// and appends filtering value to provided `params` vector.
    fn to_sql(&self, params: &mut Vec<Value>) -> String {
        match self {
            Self::Exact(n) => {
                params.push(Value::from(*n));
                "f.duration = ?".to_string()
            }
            Self::Range(min, max) => {
                params.push(Value::from(*min));
                params.push(Value::from(*max));
                "f.duration BETWEEN ? AND ?".to_string()
            }
            Self::GreaterThan(n) => {
                params.push(Value::from(*n));
                "f.duration > ?".to_string()
            }
            Self::GreaterThanEq(n) => {
                params.push(Value::from(*n));
                "f.duration >= ?".to_string()
            }
            Self::LessThan(n) => {
                params.push(Value::from(*n));
                "f.duration < ?".to_string()
            }
            Self::LessThanEq(n) => {
                params.push(Value::from(*n));
                "f.duration <= ?".to_string()
            }
        }
    }
}

/// Type representing filtering rules for the modification date of the files.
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
    YearBefore(i32),
    YearAfter(i32),
}

impl FilterDate {
    /// Parses enum value into proper snippet of query with placeholder values
    /// and appends filtering value to provided `params` vector.
    fn to_sql(&self, params: &mut Vec<Value>) -> String {
        match self {
            Self::Exact(timestamp) => {
                let day_start = *timestamp;
                let day_end = day_start + 86400;
                params.push(Value::from(day_start));
                params.push(Value::from(day_end));
                "f.modified_at >= ? AND f.modified_at < ?".to_string()
            }
            Self::Year(year) => {
                let year_start = Self::year_to_timestamp(*year);
                let year_end = Self::year_to_timestamp(*year + 1);
                params.push(Value::from(year_start));
                params.push(Value::from(year_end));
                "f.modified_at >= ? AND f.modified_at < ?".to_string()
            }
            Self::Month(year, month) => {
                let month_start = Self::month_to_timestamp(*year, *month);
                let month_end = if *month == 12 {
                    Self::year_to_timestamp(*year + 1)
                } else {
                    Self::month_to_timestamp(*year, *month + 1)
                };
                params.push(Value::from(month_start));
                params.push(Value::from(month_end));
                "f.modified_at >= ? AND f.modified_at < ?".to_string()
            }
            Self::YearRange(start_year, end_year) => {
                let start = Self::year_to_timestamp(*start_year);
                let end = Self::year_to_timestamp(*end_year + 1);
                params.push(Value::from(start));
                params.push(Value::from(end));
                "f.modified_at >= ? AND f.modified_at < ?".to_string()
            }
            Self::Range(start, end) => {
                params.push(Value::from(*start));
                params.push(Value::from(*end));
                "f.modified_at BETWEEN ? AND ?".to_string()
            }
            Self::Before(timestamp) => {
                params.push(Value::from(*timestamp));
                "f.modified_at < ?".to_string()
            }
            Self::After(timestamp) => {
                params.push(Value::from(*timestamp));
                "f.modified_at > ?".to_string()
            }
            Self::YearBefore(year) => {
                let year_timestamp = Self::year_to_timestamp(*year);
                params.push(Value::from(year_timestamp));
                "f.modified_at < ?".to_string()
            }
            Self::YearAfter(year) => {
                let year_after_timestamp = Self::year_to_timestamp(*year + 1);
                params.push(Value::from(year_after_timestamp));
                "f.modified_at >= ?".to_string()
            }
        }
    }

    /// Converts year and month into UTC timestamp value.
    ///
    /// # Arguments
    /// * `year` - year value.
    /// * `month` - month value.
    ///
    /// # Returns
    /// Returns UTC timestamp corresponding to provided year and month.
    ///
    /// # Panics
    /// Panics if passed year and month cannot be parsed into proper date.
    ///
    fn month_to_timestamp(year: i32, month: u32) -> i64 {
        NaiveDate::from_ymd_opt(year, month, 1)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp()
    }

    /// Converts year into UTC timestamp value with month set to January.
    ///
    /// # Arguments
    /// * `year` - year value.
    ///
    /// # Returns
    /// Returns UTC timestamp corresponding to provided year.
    ///
    /// # Panics
    /// Panics if passed year cannot be parsed into proper date.
    ///
    fn year_to_timestamp(year: i32) -> i64 {
        Self::month_to_timestamp(year, 1)
    }
}

/// Type representing filtering rules for the resolution, width, height, and aspect ratio of the files.
#[derive(Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum FilterResolution {
    Exact(i64, i64, bool),
    Tolerance(i64, i64, f64, bool),
    Width(i64),
    Height(i64),
    WidthTolerance(i64, f64),
    HeightTolerance(i64, f64),
    WidthGreater(i64),
    WidthGreaterEq(i64),
    WidthLess(i64),
    WidthLessEq(i64),
    HeightGreater(i64),
    HeightGreaterEq(i64),
    HeightLess(i64),
    HeightLessEq(i64),
    AspectRatio(f64, f64),
}

impl FilterResolution {
    /// Parses enum value into proper snippet of query with placeholder values
    /// and appends filtering value to provided `params` vector.
    fn to_sql(&self, params: &mut Vec<Value>) -> String {
        match self {
            Self::Exact(w, h, both_orientations) => {
                if *both_orientations {
                    params.push(Value::from(*w));
                    params.push(Value::from(*h));
                    params.push(Value::from(*h));
                    params.push(Value::from(*w));
                    "((f.width = ? AND f.height = ?) OR (f.width = ? AND f.height = ?))".to_string()
                } else {
                    params.push(Value::from(*w));
                    params.push(Value::from(*h));
                    "(f.width = ? AND f.height = ?)".to_string()
                }
            }
            Self::Tolerance(w, h, p, both_orientations) => {
                let w_diff = (*w as f64 * (p / 100.0)).round() as i64;
                let h_diff = (*h as f64 * (p / 100.0)).round() as i64;

                if *both_orientations {
                    params.push(Value::from(*w - w_diff));
                    params.push(Value::from(*w + w_diff));
                    params.push(Value::from(*h - h_diff));
                    params.push(Value::from(*h + h_diff));
                    params.push(Value::from(*h - h_diff));
                    params.push(Value::from(*h + h_diff));
                    params.push(Value::from(*w - w_diff));
                    params.push(Value::from(*w + w_diff));
                    "((f.width BETWEEN ? AND ? AND f.height BETWEEN ? AND ?) OR (f.width BETWEEN ? AND ? AND f.height BETWEEN ? AND ?))".to_string()
                } else {
                    params.push(Value::from(*w - w_diff));
                    params.push(Value::from(*w + w_diff));
                    params.push(Value::from(*h - h_diff));
                    params.push(Value::from(*h + h_diff));
                    "(f.width BETWEEN ? AND ? AND f.height BETWEEN ? AND ?)".to_string()
                }
            }
            Self::Width(w) => {
                params.push(Value::from(*w));
                "f.width = ?".to_string()
            }
            Self::Height(h) => {
                params.push(Value::from(*h));
                "f.height = ?".to_string()
            }
            Self::WidthTolerance(w, p) => {
                let diff = (*w as f64 * (p / 100.0)).round() as i64;
                params.push(Value::from(*w - diff));
                params.push(Value::from(*w + diff));
                "f.width BETWEEN ? AND ?".to_string()
            }
            Self::HeightTolerance(h, p) => {
                let diff = (*h as f64 * (p / 100.0)).round() as i64;
                params.push(Value::from(*h - diff));
                params.push(Value::from(*h + diff));
                "f.height BETWEEN ? AND ?".to_string()
            }
            Self::WidthGreater(w) => {
                params.push(Value::from(*w));
                "f.width > ?".to_string()
            }
            Self::WidthGreaterEq(w) => {
                params.push(Value::from(*w));
                "f.width >= ?".to_string()
            }
            Self::WidthLess(w) => {
                params.push(Value::from(*w));
                "f.width < ?".to_string()
            }
            Self::WidthLessEq(w) => {
                params.push(Value::from(*w));
                "f.width <= ?".to_string()
            }
            Self::HeightGreater(h) => {
                params.push(Value::from(*h));
                "f.height > ?".to_string()
            }
            Self::HeightGreaterEq(h) => {
                params.push(Value::from(*h));
                "f.height >= ?".to_string()
            }
            Self::HeightLess(h) => {
                params.push(Value::from(*h));
                "f.height < ?".to_string()
            }
            Self::HeightLessEq(h) => {
                params.push(Value::from(*h));
                "f.height <= ?".to_string()
            }
            Self::AspectRatio(ratio, p) => {
                let min_ratio = ratio * (1.0 - (p / 100.0));
                let max_ratio = ratio * (1.0 + (p / 100.0));
                params.push(Value::from(min_ratio));
                params.push(Value::from(max_ratio));
                "CAST(f.width AS REAL) / f.height BETWEEN ? AND ?".to_string()
            }
        }
    }
}

/// Representation of filtering logic for querying the database.
#[derive(Deserialize)]
pub struct FileFilter {
    pub image: bool,
    pub video: bool,
    pub audio: bool,
    pub only_favorites: bool,
    pub only_duplicates: bool,
    pub names: Option<Vec<String>>,
    pub tags: Option<Vec<String>>,
    pub exclude_tags: Option<Vec<String>>,
    pub extensions: Option<Vec<String>>,
    pub durations: Option<Vec<FilterDuration>>,
    pub containers: Option<Vec<String>>,
    pub dates: Option<Vec<FilterDate>>,
    pub resolutions: Option<Vec<FilterResolution>>,
}

impl FileFilter {
    /// True if any default filter value was changed, otherwise false.
    pub fn is_active(&self) -> bool {
        let all_media = self.image && self.video && self.audio;
        !all_media
            || self.only_favorites
            || self.only_duplicates
            || self.has_values(|f| &f.names)
            || self.has_values(|f| &f.tags)
            || self.has_values(|f| &f.exclude_tags)
            || self.has_values(|f| &f.extensions)
            || self.has_values(|f| &f.durations)
            || self.has_values(|f| &f.containers)
            || self.has_values(|f| &f.dates)
            || self.has_values(|f| &f.resolutions)
    }

    /// Parses filter into a tuple of query filtering snippets with their parameters as values.
    pub fn to_sql(&self) -> (String, Vec<Value>) {
        let mut conditions = Vec::new();
        let mut params = Vec::new();

        self.push_media_type_filter(&mut conditions, &mut params);
        self.push_extension_filter(&mut conditions, &mut params);
        self.push_name_filter(&mut conditions, &mut params);
        self.push_tag_filter(&mut conditions, &mut params);
        self.push_exclude_tag_filter(&mut conditions, &mut params);
        self.push_favorites_filter(&mut conditions);
        self.push_duplicates_filter(&mut conditions);
        self.push_duration_filter(&mut conditions, &mut params);
        self.push_container_filter(&mut conditions, &mut params);
        self.push_date_filter(&mut conditions, &mut params);
        self.push_resolution_filter(&mut conditions, &mut params);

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
        conditions.push(format!("f.media_type IN ({placeholders})"));
        params.extend(types.into_iter().map(|t| Value::from(t.to_string())));
    }

    fn push_duplicates_filter(&self, conditions: &mut Vec<String>) {
        if self.only_duplicates {
            conditions.push(
                "f.hash IN (SELECT hash FROM files GROUP BY hash HAVING COUNT(hash) > 1)"
                    .to_string(),
            );
        }
    }

    fn push_extension_filter(&self, conditions: &mut Vec<String>, params: &mut Vec<Value>) {
        let Some(extensions) = self.extensions.as_ref().filter(|v| !v.is_empty()) else {
            return;
        };

        let placeholders = placeholders(extensions.len());
        conditions.push(format!("f.extension IN ({placeholders})"));
        params.extend(extensions.iter().cloned().map(Value::from));
    }

    fn push_name_filter(&self, conditions: &mut Vec<String>, params: &mut Vec<Value>) {
        let Some(names) = self.names.as_ref().filter(|n| !n.is_empty()) else {
            return;
        };

        for name in names {
            let normalized_name = name.replace('\\', "/");

            if normalized_name.chars().count() < 3 {
                params.push(Value::from(normalized_name));
                conditions.push("f.path LIKE '%' || ? || '%'".to_string());
            } else {
                let clean_name = normalized_name.replace('"', "");
                let match_query = format!("\"{}\"", clean_name);
                params.push(Value::from(match_query));
                conditions.push(
                    "f.id IN (SELECT rowid FROM files_fts WHERE absolute_path MATCH ?)".to_string(),
                );
            }
        }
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
            "f.duration IS NOT NULL AND ({})",
            clauses.join(" AND ")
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

        conditions.push(format!("({})", clauses.join(" AND ")));
    }

    fn push_resolution_filter(&self, conditions: &mut Vec<String>, params: &mut Vec<Value>) {
        let Some(resolutions) = self.resolutions.as_ref().filter(|r| !r.is_empty()) else {
            return;
        };

        let clauses: Vec<_> = resolutions.iter().map(|r| r.to_sql(params)).collect();

        conditions.push(format!(
            "f.width IS NOT NULL AND f.height IS NOT NULL AND f.height > 0 AND ({})",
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

/// Groups all business logic related to files, both in the database and filesystem.
pub struct FileService;

impl FileService {
    fn map_file_row(row: &Row) -> rusqlite::Result<FileMetadataWithTags> {
        let tags: Vec<String> = row
            .get::<_, Option<String>>(13)?
            .map(|names| names.split('\x1F').map(String::from).collect())
            .unwrap_or_default();

        Ok(FileMetadataWithTags {
            file_id: row.get(0)?,
            file_metadata: FileMetadata {
                volume_id: row.get(1)?,
                path: row.get(2)?,
                hash: row.get(3)?,
                media_type: row.get(4)?,
                mime_type: row.get(5)?,
                size: row.get(6)?,
                extension: row.get(7)?,
                width: row.get(8)?,
                height: row.get(9)?,
                duration: row.get(10)?,
                created_at: row.get(11)?,
                modified_at: row.get(12)?,
            },
            tags,
        })
    }

    pub fn get_all_paths_hashes_and_types(
        conn: &Connection,
    ) -> Result<Vec<(String, String, MediaType)>, rusqlite::Error> {
        collect_query(
            conn,
            "SELECT
                        rtrim(v.mount_point, '/\\') || '/' || f.path AS path,
                        hash,
                        media_type
                   FROM files f
                   JOIN volumes v ON f.volume_id = v.id",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
    }

    /// Returns paginated vector of files in the database with their tags.
    ///
    /// Automatically ensures `page_num` and `page_size` cannot be below zero.
    ///
    /// # Arguments
    /// * `conn` - reference to the sqlite connection.
    /// * `page_num` - page number.
    /// * `page_size` - page size.
    /// * `sort_option` - sorting rule for the query.
    /// * `file_filter` - filtering rules for the query.
    ///
    /// # Errors
    /// If database operations fail, returns `Err`.
    ///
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
                f.id, real_f.volume_id, f.path, f.hash, f.media_type, f.mime_type, f.size,
                f.extension, f.width, f.height, f.duration, f.created_at, f.modified_at,
                (SELECT GROUP_CONCAT(t.name, '\x1F')
                 FROM files_tags ft
                 JOIN tags t ON ft.tag_id = t.id
                 WHERE ft.file_id = f.id
                ) as tag_names
            FROM available_files f
            JOIN files real_f ON f.id = real_f.id
            {where_clause}
            ORDER BY {}
            LIMIT ? OFFSET ?",
            sort_option.as_sql_str(),
        );

        params.push(Value::from(page_size as i64));
        params.push(Value::from(offset as i64));

        collect_query(conn, &query, params_from_iter(&params), Self::map_file_row)
    }

    /// Returns file from the database with all of its metadata.
    ///
    /// # Arguments
    /// * `conn` - reference to the sqlite connection.
    /// * `file_id` - id of the file in the database.
    ///
    /// # Errors
    /// If database operations fail, returns `Err`.
    ///
    pub fn get_file(
        conn: &Connection,
        file_id: u64,
    ) -> Result<FileMetadataExtended, rusqlite::Error> {
        let query = "
            SELECT
                f.id, real_f.volume_id, f.path, f.hash, f.media_type, f.mime_type, f.size,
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
            FROM available_files f
            JOIN files real_f ON f.id = real_f.id
            WHERE f.id = ?
        ";

        let mut stmt = conn.prepare_cached(query)?;

        let result = stmt.query_row([file_id], |row| {
            let file_metadata_with_tags = Self::map_file_row(row)?;

            let mut containers: Vec<String> = row
                .get::<_, Option<String>>(14)?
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

    /// Returns count of total files returned by the query with filter logic.
    ///
    /// # Arguments
    /// * `conn` - reference to the sqlite connection.
    /// * `file_filter` - filtering rules for the query.
    ///
    /// # Returns
    /// Returns count of total files returned by the query with filter logic
    /// alongside boolean flag indicating whether filtering rules where applied.
    ///
    /// # Errors
    /// If database operations fail, returns `Err`.
    ///
    pub fn get_files_total_count(
        conn: &Connection,
        file_filter: FileFilter,
    ) -> Result<(u64, bool), rusqlite::Error> {
        let (where_clause, filter_params) = file_filter.to_sql();
        let query = format!("SELECT COUNT(*) FROM available_files f {where_clause}");

        let mut stmt = conn.prepare_cached(&query)?;
        let count: u64 = stmt.query_row(params_from_iter(&filter_params), |row| row.get(0))?;

        Ok((count, file_filter.is_active()))
    }

    pub fn update_path(
        conn: &Connection,
        old_absolute_path: &str,
        new_absolute_path: &str,
    ) -> Result<(), DataSyncError> {
        let file_id: i64 = conn
            .query_row(
                "SELECT id FROM available_files WHERE path = ?",
                [old_absolute_path],
                |row| row.get(0),
            )
            .map_err(|_| {
                DataSyncError::Other(format!("Old file not found in DB: {}", old_absolute_path))
            })?;

        let new_volume_id = get_volume_id_for_path_db(conn, new_absolute_path)?;

        let mount_point: String = conn
            .query_row(
                "SELECT mount_point FROM volumes WHERE id = ?",
                [new_volume_id],
                |row| row.get(0),
            )
            .map_err(|_| {
                DataSyncError::Other(format!("Volume not found in DB for id: {}", new_volume_id))
            })?;

        let relative_path = new_absolute_path[mount_point.len()..]
            .trim_start_matches(['/', '\\'])
            .to_string();

        conn.execute(
            "UPDATE files SET volume_id = ?, path = ? WHERE id = ?",
            params![new_volume_id, relative_path, file_id],
        )?;

        Ok(())
    }

    pub fn delete(conn: &Connection, absolute_path: &str) -> Result<(), DataSyncError> {
        conn.execute(
            "DELETE FROM files WHERE id IN (SELECT id FROM available_files WHERE path = ?)",
            [absolute_path],
        )?;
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

    pub fn move_files(from_dir: &Path, to_dir: &Path) -> Result<(), DataSyncError> {
        if !from_dir.exists() {
            return Err(DataSyncError::Other(format!(
                "Source path '{from_dir:?}' doesn't exist!"
            )));
        }

        if !to_dir.is_dir() {
            return Err(DataSyncError::Other(format!(
                "Source path '{to_dir:?}' is not a directory!"
            )));
        }

        let source_content = walk_dir(from_dir);

        if source_content.is_empty() {
            return Err(DataSyncError::Other(format!(
                "Source directory '{from_dir:?}' is empty!",
            )));
        }

        let errors: Vec<String> = source_content
            .par_iter()
            .filter_map(|file| match Self::move_file(file, from_dir, to_dir) {
                Ok(_) => None,
                Err(e) => Some(format!("{:?}: {}", file, e)),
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

    fn move_file(file: &Path, from_dir: &Path, to_dir: &Path) -> Result<(), DataSyncError> {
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
                    if let Err(copy_err) = fs::copy(source_path, &destination_path) {
                        let _ = fs::remove_file(destination_path);
                        return Err(DataSyncError::Io(copy_err));
                    }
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
                    if let Err(copy_err) = fs::copy(source, dest) {
                        let _ = fs::remove_file(dest);
                        return Err(copy_err);
                    }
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
