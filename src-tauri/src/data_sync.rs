use crate::app_state::DbPool;
use crate::thumbnail_gen::sha256;
use crate::util::get_cpus;
use ffmpeg_sidecar::ffprobe::ffprobe_path;
use jwalk::WalkDir;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rayon::prelude::*;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use rusqlite::{params, params_from_iter, Connection, Transaction};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, io};
use strum::{AsRefStr, EnumString};

#[derive(thiserror::Error, Debug)]
pub enum DataSyncError {
    #[error(transparent)]
    Connection(#[from] r2d2::Error),

    #[error(transparent)]
    Query(#[from] rusqlite::Error),

    #[error(transparent)]
    Image(#[from] image::ImageError),

    #[error(transparent)]
    SerdeJson(#[from] serde_json::Error),

    #[error(transparent)]
    Io(#[from] io::Error),

    #[error("{0}")]
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, EnumString, AsRefStr)]
#[strum(serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum MediaType {
    Video,   //0
    Audio,   //1
    Image,   //2
    Unknown, //3
}

impl FromSql for MediaType {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let s = value.as_str()?;
        MediaType::from_str(s).map_err(|e| FromSqlError::Other(Box::new(e)))
    }
}

impl ToSql for MediaType {
    fn to_sql(&self) -> Result<ToSqlOutput<'_>, rusqlite::Error> {
        Ok(ToSqlOutput::from(self.as_ref()))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct FileMetadata {
    pub path: String,
    pub hash: String,
    pub media_type: MediaType,
    pub mime_type: String,
    pub size: u64,
    pub extension: String,
    pub width: Option<u64>,
    pub height: Option<u64>,
    pub duration: Option<u64>,
    pub created_at: u64,
    pub modified_at: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileMetadataWithTags {
    pub file_id: u64,
    #[serde(flatten)]
    pub file_metadata: FileMetadata,
    pub tags: Vec<String>,
}

#[derive(Debug)]
struct DbFilePiece {
    modified_at: u64,
    size: u64,
}

const DB_PATH: &'static str = "data/data.db";

pub fn establish_pool(max_size: u32) -> Result<DbPool, DataSyncError> {
    fs::create_dir_all(Path::new(DB_PATH).parent().unwrap())?;

    let manager = SqliteConnectionManager::file(DB_PATH);
    let pool = Pool::builder().max_size(max_size).build(manager)?;

    let conn = pool.get()?;

    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;

    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS files (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            path TEXT UNIQUE NOT NULL,
            hash TEXT UNIQUE NOT NULL,
            media_type TEXT NOT NULL,
            mime_type TEXT NOT NULL,
            size INTEGER NOT NULL,
            extension TEXT NOT NULL,
            width INTEGER,
            height INTEGER,
            duration INTEGER,
            created_at INTEGER NOT NULL,
            modified_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS tags (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT UNIQUE NOT NULL
        );
        CREATE TABLE IF NOT EXISTS files_tags (
            file_id INTEGER NOT NULL,
            tag_id INTEGER NOT NULL,
            PRIMARY KEY (file_id, tag_id),
            FOREIGN KEY (file_id) REFERENCES files (id) ON UPDATE CASCADE ON DELETE CASCADE,
            FOREIGN KEY (tag_id) REFERENCES tags (id) ON UPDATE CASCADE ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_file_modified_at ON files (modified_at);
        CREATE INDEX IF NOT EXISTS idx_file_size ON files (size);
        ",
    )?;

    Ok(pool)
}

fn load_metadata_from_db(conn: &Connection) -> Result<HashMap<String, DbFilePiece>, DataSyncError> {
    let mut stmt = conn.prepare("SELECT path, modified_at, size FROM files")?;
    let db_files = stmt
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                DbFilePiece {
                    modified_at: row.get(1)?,
                    size: row.get(2)?,
                },
            ))
        })?
        .filter_map(|r| r.ok())
        .collect();

    Ok(db_files)
}

pub fn sync_database_with_filesystem(
    conn: &mut Connection,
    dirs: &[String],
) -> Result<(), DataSyncError> {
    let db_files_map = load_metadata_from_db(conn)?;
    let db_paths: HashSet<String> = db_files_map.keys().cloned().collect();

    let mut to_insert = Vec::new();
    let mut to_update = Vec::new();

    let all_files: HashSet<String> = dirs
        .par_iter()
        .flat_map(|dir| read_dir(dir))
        .filter(|path| is_multimedia_file(path))
        .collect();

    for path in &all_files {
        match db_files_map.get(path) {
            None => to_insert.push(path.clone()),
            Some(db_file) => {
                if let Ok(metadata) = fs::metadata(path) {
                    let modified = get_timestamp_in_secs(metadata.modified());
                    if db_file.size != metadata.len() || db_file.modified_at != modified {
                        to_update.push(path.clone());
                    }
                }
            }
        }
    }

    let to_delete: Vec<String> = db_paths.difference(&all_files).cloned().collect();

    let tx = conn.transaction()?;

    if !to_insert.is_empty() {
        let new_metadata = into_file_metadata(&to_insert).unwrap_or_default();
        if !new_metadata.is_empty() {
            insert_to_db(&tx, &new_metadata)?;
        }
    }

    if !to_update.is_empty() {
        let changed_metadata = into_file_metadata(&to_update).unwrap_or_default();
        if !changed_metadata.is_empty() {
            update_in_db(&tx, &changed_metadata)?;
        }
    }

    if !to_delete.is_empty() {
        delete_from_db(&tx, &to_delete)?;
    }

    tx.commit()?;
    Ok(())
}

fn into_file_metadata(dirs: &[String]) -> Result<Vec<FileMetadata>, DataSyncError> {
    dirs.par_iter().map(|path| get_metadata(path)).collect()
}

fn insert_to_db(tx: &Transaction, files: &[FileMetadata]) -> Result<(), DataSyncError> {
    let mut stmt = tx.prepare_cached(
        "INSERT INTO files
        (path, hash, media_type, mime_type, size, extension, width, height, duration, created_at, modified_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"
    )?;

    for file in files {
        stmt.execute(params![
            file.path,
            file.hash,
            file.media_type,
            file.mime_type,
            file.size,
            file.extension,
            file.width,
            file.height,
            file.duration,
            file.created_at,
            file.modified_at,
        ])?;
    }
    Ok(())
}

fn update_in_db(tx: &Transaction, files: &[FileMetadata]) -> Result<(), DataSyncError> {
    let mut stmt = tx.prepare_cached(
        "UPDATE files SET
         hash = ?, media_type = ?, mime_type = ?, size = ?, extension = ?, width = ?,
         height = ?, duration = ?, created_at = ?, modified_at = ?
         WHERE path = ?",
    )?;
    for file in files {
        let hash = sha256(format!("{}{}", file.path, file.modified_at).as_str());
        stmt.execute(params![
            hash,
            file.media_type,
            file.mime_type,
            file.size,
            file.extension,
            file.width,
            file.height,
            file.duration,
            file.created_at,
            file.modified_at,
            file.path,
        ])?;
    }
    Ok(())
}

fn delete_from_db(tx: &Transaction, paths: &[String]) -> Result<(), DataSyncError> {
    for chunk in paths.chunks(500) {
        let placeholders = chunk.par_iter().map(|_| "?").collect::<Vec<_>>().join(", ");
        let stmt = format!("DELETE FROM files WHERE path IN ({})", placeholders);

        let params = params_from_iter(chunk.iter());
        tx.execute(&stmt, params)?;
    }
    Ok(())
}

#[derive(Deserialize, Debug)]
struct FfprobeOutput {
    streams: Vec<FfprobeStream>,
    format: FfprobeFormat,
}
#[derive(Deserialize, Debug)]
struct FfprobeStream {
    codec_type: Option<String>,
    width: Option<i64>,
    height: Option<i64>,
}
#[derive(Deserialize, Debug)]
struct FfprobeFormat {
    duration: Option<String>,
}

fn get_metadata(path: &str) -> Result<FileMetadata, DataSyncError> {
    let metadata = fs::metadata(path)?;
    let kind = match infer::get_from_path(path) {
        Ok(Some(k)) => k,
        _ => {
            return Err(DataSyncError::Other(format!(
                "File type not identified for {}",
                path
            )))
        }
    };
    let mime_type = kind.mime_type().to_string();
    let media_type = match mime_type.split('/').next().unwrap_or("unknown") {
        "image" => MediaType::Image,
        "video" => MediaType::Video,
        "audio" => MediaType::Audio,
        _ => MediaType::Unknown,
    };

    let (width, height, duration) = match media_type {
        MediaType::Image => extract_image_metadata(path)?,
        MediaType::Video | MediaType::Audio => extract_av_metadata(path, &media_type)?,
        MediaType::Unknown => (None, None, None),
    };

    let extension = Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_lowercase();

    let created_at = get_timestamp_in_secs(metadata.created());
    let modified_at = get_timestamp_in_secs(metadata.modified());

    Ok(FileMetadata {
        path: path.to_string(),
        hash: sha256(format!("{}{}", path, modified_at).as_str()),
        media_type,
        mime_type,
        size: metadata.len(),
        extension,
        width,
        height,
        duration,
        created_at,
        modified_at,
    })
}

fn extract_image_metadata(
    path: &str,
) -> Result<(Option<u64>, Option<u64>, Option<u64>), DataSyncError> {
    let (width, height) = image::image_dimensions(path)?;
    Ok((Some(width as u64), Some(height as u64), None))
}

fn extract_av_metadata(
    path: &str,
    media_type: &MediaType,
) -> Result<(Option<u64>, Option<u64>, Option<u64>), DataSyncError> {
    match media_type {
        MediaType::Video | MediaType::Audio => {}
        _ => return Err(DataSyncError::Other("".to_string())),
    }

    let output = Command::new(ffprobe_path())
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .output()?;

    if !output.status.success() {
        return Err(DataSyncError::Other(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }

    let ffprobe_metadata: FfprobeOutput = serde_json::from_slice(&output.stdout)?;

    let duration = ffprobe_metadata
        .format
        .duration
        .and_then(|d| d.parse::<f64>().ok())
        .map(|d| d.round() as u64);

    let (width, height) = match media_type {
        MediaType::Video => extract_video_dimensions(&ffprobe_metadata.streams),
        _ => (None, None),
    };

    Ok((width, height, duration))
}

fn extract_video_dimensions(streams: &[FfprobeStream]) -> (Option<u64>, Option<u64>) {
    streams
        .iter()
        .find(|s| s.codec_type.as_deref() == Some("video"))
        .map(|video_stream| {
            (
                video_stream.width.map(|w| w as u64),
                video_stream.height.map(|h| h as u64),
            )
        })
        .unwrap_or((None, None))
}

pub fn get_thumbnails(thumbnails_dir: &str) -> HashSet<String> {
    read_dir(thumbnails_dir)
        .par_iter()
        .filter_map(|entry| {
            let path = Path::new(entry);

            if path.is_file() && path.extension().map_or(false, |ext| ext == "webp") {
                path.file_stem()
                    .and_then(|stem| stem.to_str())
                    .map(|s| s.to_string())
            } else {
                None
            }
        })
        .collect()
}

fn get_timestamp_in_secs(time: Result<SystemTime, io::Error>) -> u64 {
    time.ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn read_dir(path: &str) -> Vec<String> {
    WalkDir::new(path)
        .parallelism(jwalk::Parallelism::RayonNewPool(get_cpus()))
        .skip_hidden(true)
        .into_iter()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| entry.path().to_string_lossy().into_owned())
        .collect()
}

fn is_multimedia_file(path: &str) -> bool {
    if let Ok(Some(kind)) = infer::get_from_path(path) {
        return kind.mime_type().starts_with("image/")
            || kind.mime_type().starts_with("video/")
            || kind.mime_type().starts_with("audio/");
    }
    false
}

pub fn move_files(from_path: &str, to_path: &str) -> Result<bool, DataSyncError> {
    let from_dir = Path::new(from_path);
    let to_dir = Path::new(to_path);

    if !from_dir.exists() || !from_dir.is_dir() {
        return Err(DataSyncError::Other(
            "From path either doesn't exist or is not a directory!".to_string(),
        ));
    }

    fs::create_dir_all(&to_dir)?;

    let source_content = read_dir(from_path);

    if source_content.is_empty() {
        return Err(DataSyncError::Other(format!(
            "Cannot move from {}, because it is empty!",
            from_path
        )));
    }

    let results = source_content
        .par_iter()
        .map(|file| {
            let source_path = Path::new(file);
            let relative_source_path = source_path.strip_prefix(from_path).unwrap_or(source_path);
            let destination_path = to_dir.join(relative_source_path);

            match fs::rename(&source_path, &destination_path) {
                Ok(_) => true,
                Err(e) => match e.kind() {
                    io::ErrorKind::CrossesDevices => {
                        match fs::copy(&source_path, &destination_path) {
                            Ok(_) => match fs::remove_file(&source_path) {
                                Ok(_) => true,
                                Err(_) => {
                                    let _ = fs::remove_file(&destination_path);
                                    false
                                }
                            },
                            Err(_) => false,
                        }
                    }
                    _ => false,
                },
            }
        })
        .collect::<Vec<bool>>();

    Ok(results.iter().all(|&result| result))
}
