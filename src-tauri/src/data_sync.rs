use ahash::{AHashMap, AHashSet};
use ffmpeg_sidecar::ffprobe::ffprobe_path;
use jwalk::WalkDir;
use lofty::prelude::AudioFile;
use lofty::probe::Probe;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rayon::prelude::*;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use rusqlite::{params, params_from_iter, Connection, Transaction};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::hash::Hasher;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::Command;
use std::str::FromStr;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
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
    Lofty(#[from] lofty::error::LoftyError),

    #[error(transparent)]
    Io(#[from] io::Error),

    #[error("{0}")]
    Other(String),
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Serialize, EnumString, AsRefStr)]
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

#[derive(Serialize)]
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

#[derive(Serialize)]
pub struct FileMetadataWithTags {
    pub file_id: u64,
    #[serde(flatten)]
    pub file_metadata: FileMetadata,
    pub tags: Vec<String>,
}

#[derive(Serialize)]
pub struct FileMetadataExtended {
    #[serde(flatten)]
    pub file_metadata_with_tags: FileMetadataWithTags,
    pub favorited: bool,
    pub containers: Vec<String>,
}

struct DbFilePiece {
    modified_at: u64,
    size: u64,
}

struct ScannedFile {
    path: String,
    hash: String,
    mime_type: String,
    size: u64,
    created_at: u64,
    modified_at: u64,
}

struct HashContext {
    hasher: xxhash_rust::xxh3::Xxh3,
    buffer: Vec<u8>,
}

impl HashContext {
    fn new() -> Self {
        Self {
            hasher: xxhash_rust::xxh3::Xxh3::new(),
            buffer: vec![0u8; (HASH_HEAD_SIZE + HASH_TAIL_SIZE) as usize],
        }
    }
}

thread_local! {
    static HASH_CTX: RefCell<HashContext> = RefCell::new(HashContext::new());
}

static DATA_POOL: LazyLock<Arc<rayon::ThreadPool>> = LazyLock::new(|| {
    Arc::new(
        rayon::ThreadPoolBuilder::new()
            .num_threads((num_cpus::get_physical() * 4 / 5).max(1))
            .build()
            .expect("Failed to create thumbnail thread pool"),
    )
});

const DB_PATH: &str = "data/data.db";
const HASH_HEAD_SIZE: u64 = 1024 * 1024;
const HASH_TAIL_SIZE: u64 = 64 * 1024;

pub fn establish_pool(max_size: u32) -> Result<Pool<SqliteConnectionManager>, DataSyncError> {
    if let Some(parent) = Path::new(DB_PATH).parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let manager = SqliteConnectionManager::file(DB_PATH).with_init(|conn| {
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
                 PRAGMA synchronous = NORMAL;
                 PRAGMA temp_store = MEMORY;
                 PRAGMA cache_size = -64000;
                 PRAGMA foreign_keys = ON;",
        )
    });

    let pool = Pool::builder().max_size(max_size).build(manager)?;
    let conn = pool.get()?;

    conn.execute_batch(
        "BEGIN;
        CREATE TABLE IF NOT EXISTS files (
            id INTEGER PRIMARY KEY,
            path TEXT UNIQUE NOT NULL,
            hash TEXT NOT NULL,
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
            id INTEGER PRIMARY KEY,
            name TEXT UNIQUE NOT NULL
        );
        CREATE TABLE IF NOT EXISTS tags_relationships (
            child_id INTEGER NOT NULL,
            parent_id INTEGER NOT NULL,
            PRIMARY KEY (child_id, parent_id),
            FOREIGN KEY (child_id) REFERENCES tags (id) ON UPDATE CASCADE ON DELETE CASCADE,
            FOREIGN KEY (parent_id) REFERENCES tags (id) ON UPDATE CASCADE ON DELETE CASCADE,
            CHECK (child_id <> parent_id)
        );
        CREATE TABLE IF NOT EXISTS files_tags (
            file_id INTEGER NOT NULL,
            tag_id INTEGER NOT NULL,
            PRIMARY KEY (file_id, tag_id),
            FOREIGN KEY (file_id) REFERENCES files (id) ON UPDATE CASCADE ON DELETE CASCADE,
            FOREIGN KEY (tag_id) REFERENCES tags (id) ON UPDATE CASCADE ON DELETE CASCADE
        );
        CREATE TABLE IF NOT EXISTS containers (
            id INTEGER PRIMARY KEY,
            name TEXT UNIQUE NOT NULL
        );
        CREATE TABLE IF NOT EXISTS files_containers (
            file_id INTEGER NOT NULL,
            container_id INTEGER NOT NULL,
            PRIMARY KEY (file_id, container_id),
            FOREIGN KEY (file_id) REFERENCES files (id) ON UPDATE CASCADE ON DELETE CASCADE,
            FOREIGN KEY (container_id) REFERENCES containers (id) ON UPDATE CASCADE ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_file_hash ON files (hash);
        CREATE INDEX IF NOT EXISTS idx_file_modified_at ON files (modified_at);
        CREATE INDEX IF NOT EXISTS idx_file_size ON files (size);
        CREATE INDEX IF NOT EXISTS idx_files_tags_tag_id ON files_tags (tag_id);
        INSERT OR IGNORE INTO containers (id, name) VALUES (0, 'favorites');
        CREATE VIRTUAL TABLE IF NOT EXISTS files_fts USING fts5(
            path,
            content='files',
            content_rowid='id',
            tokenize='trigram'
        );
        CREATE TRIGGER IF NOT EXISTS files_ai AFTER INSERT ON files BEGIN
            INSERT INTO files_fts(rowid, path) VALUES (new.id, new.path);
        END;
        CREATE TRIGGER IF NOT EXISTS files_ad AFTER DELETE ON files BEGIN
            INSERT INTO files_fts(files_fts, rowid, path) VALUES ('delete', old.id, old.path);
        END;
        CREATE TRIGGER IF NOT EXISTS files_au AFTER UPDATE ON files BEGIN
            INSERT INTO files_fts(files_fts, rowid, path) VALUES ('delete', old.id, old.path);
            INSERT INTO files_fts(rowid, path) VALUES (new.id, new.path);
        END;

        COMMIT;",
    )?;

    Ok(pool)
}

fn load_metadata_from_db(
    conn: &Connection,
) -> Result<AHashMap<String, DbFilePiece>, DataSyncError> {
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
    let db_paths: AHashSet<String> = db_files_map.keys().cloned().collect();

    let mut to_insert = Vec::new();
    let mut to_update = Vec::new();

    let all_paths: Vec<String> = dirs.par_iter().flat_map(|dir| walk_dir(dir)).collect();

    let scanned_files: HashMap<String, ScannedFile, ahash::RandomState> = all_paths
        .into_par_iter()
        .filter_map(scan_multimedia_file)
        .map(|scanned| (scanned.path.clone(), scanned))
        .collect();

    for (path, scanned) in &scanned_files {
        match db_files_map.get(path) {
            None => to_insert.push(scanned),
            Some(db_file) => {
                if db_file.size != scanned.size || db_file.modified_at != scanned.modified_at {
                    to_update.push(scanned);
                }
            }
        }
    }

    let to_delete: Vec<String> = db_paths
        .into_iter()
        .filter(|p| !scanned_files.contains_key(p))
        .collect();

    let tx = conn.transaction()?;

    if !to_insert.is_empty() {
        let new_metadata = into_file_metadata(&to_insert);
        if !new_metadata.is_empty() {
            insert_to_db(&tx, &new_metadata)?;
        }
    }

    if !to_update.is_empty() {
        let changed_metadata = into_file_metadata(&to_update);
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

fn into_file_metadata(scanned_files: &[&ScannedFile]) -> Vec<FileMetadata> {
    DATA_POOL.install(|| {
        scanned_files
            .par_iter()
            .filter_map(|scanned| get_metadata(scanned).ok())
            .collect()
    })
}

fn insert_to_db(tx: &Transaction, files: &[FileMetadata]) -> Result<(), DataSyncError> {
    for chunk in files.chunks(90) {
        let values_placeholders = vec!["(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"; chunk.len()].join(",");

        let sql = format!(
            "INSERT INTO files
            (path, hash, media_type, mime_type, size, extension, width, height, duration, created_at, modified_at)
            VALUES {values_placeholders}"
        );

        let mut params = Vec::with_capacity(chunk.len() * 11);
        for file in chunk {
            params.push(&file.path as &dyn ToSql);
            params.push(&file.hash as &dyn ToSql);
            params.push(&file.media_type as &dyn ToSql);
            params.push(&file.mime_type as &dyn ToSql);
            params.push(&file.size as &dyn ToSql);
            params.push(&file.extension as &dyn ToSql);
            params.push(&file.width as &dyn ToSql);
            params.push(&file.height as &dyn ToSql);
            params.push(&file.duration as &dyn ToSql);
            params.push(&file.created_at as &dyn ToSql);
            params.push(&file.modified_at as &dyn ToSql);
        }

        tx.execute(&sql, params.as_slice())?;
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
        stmt.execute(params![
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
            file.path,
        ])?;
    }
    Ok(())
}

fn delete_from_db(tx: &Transaction, paths: &[String]) -> Result<(), DataSyncError> {
    for chunk in paths.chunks(500) {
        let sql = format!(
            "DELETE FROM files WHERE path IN ({})",
            vec!["?"; chunk.len()].join(",")
        );

        tx.execute(&sql, params_from_iter(chunk))?;
    }
    Ok(())
}

#[derive(Deserialize)]
struct FfprobeOutput {
    streams: Vec<FfprobeStream>,
    format: FfprobeFormat,
}
#[derive(Deserialize)]
struct FfprobeStream {
    codec_type: Option<String>,
    width: Option<i64>,
    height: Option<i64>,
}
#[derive(Deserialize)]
struct FfprobeFormat {
    duration: Option<String>,
}

#[derive(Default)]
struct FileProperties {
    width: Option<u64>,
    height: Option<u64>,
    duration: Option<u64>,
}

fn get_metadata(scanned: &ScannedFile) -> Result<FileMetadata, DataSyncError> {
    let media_type = match scanned.mime_type.split('/').next().unwrap_or("") {
        "image" => MediaType::Image,
        "video" => MediaType::Video,
        "audio" => MediaType::Audio,
        _ => MediaType::Unknown,
    };

    let FileProperties {
        width,
        height,
        duration,
    } = match media_type {
        MediaType::Image => extract_image_metadata(&scanned.path)?,
        MediaType::Audio => extract_audio_metadata(&scanned.path)?,
        MediaType::Video => extract_video_metadata(&scanned.path)?,
        MediaType::Unknown => FileProperties::default(),
    };

    let extension = Path::new(&scanned.path)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_lowercase();

    Ok(FileMetadata {
        path: scanned.path.clone(),
        hash: scanned.hash.clone(),
        media_type,
        mime_type: scanned.mime_type.clone(),
        size: scanned.size,
        extension,
        width,
        height,
        duration,
        created_at: scanned.created_at,
        modified_at: scanned.modified_at,
    })
}

fn extract_image_metadata(path: &str) -> Result<FileProperties, DataSyncError> {
    let (width, height) = image::image_dimensions(path)?;
    Ok(FileProperties {
        width: Some(width as u64),
        height: Some(height as u64),
        duration: None,
    })
}

fn extract_audio_metadata(path: &str) -> Result<FileProperties, DataSyncError> {
    let tagged_file = Probe::open(path)?.read()?;
    let properties = tagged_file.properties();
    let duration = properties.duration().as_secs();

    Ok(FileProperties {
        width: None,
        height: None,
        duration: Some(duration),
    })
}

fn extract_video_metadata(path: &str) -> Result<FileProperties, DataSyncError> {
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

    let (width, height) = extract_video_dimensions(&ffprobe_metadata.streams);

    Ok(FileProperties {
        width,
        height,
        duration,
    })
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

pub fn get_thumbnails(thumbnails_dir: &str) -> HashSet<String, ahash::RandomState> {
    walk_dir(thumbnails_dir)
        .iter()
        .filter_map(|entry| {
            let path = Path::new(entry);

            if path.is_file() && path.extension().is_some_and(|ext| ext == "webp") {
                path.file_stem()
                    .and_then(|stem| stem.to_str())
                    .map(|s| s.to_string())
            } else {
                None
            }
        })
        .collect()
}

pub fn get_timestamp_in_secs(time: Result<SystemTime, io::Error>) -> u64 {
    time.ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn walk_dir(path: &str) -> Vec<String> {
    WalkDir::new(path)
        .parallelism(jwalk::Parallelism::RayonExistingPool {
            pool: DATA_POOL.clone(),
            busy_timeout: None,
        })
        .skip_hidden(true)
        .into_iter()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| entry.path().to_string_lossy().into_owned())
        .collect()
}

fn scan_multimedia_file(path: String) -> Option<ScannedFile> {
    let mut file = File::open(&path).ok()?;
    let mut magic_buffer = [0u8; 262];
    let bytes_read = file.read(&mut magic_buffer).ok()?;
    let mime_type = infer::get(&magic_buffer[..bytes_read])?.mime_type();

    if mime_type.starts_with("image/")
        || mime_type.starts_with("video/")
        || mime_type.starts_with("audio/")
    {
        let metadata = file.metadata().ok()?;
        let size = metadata.len();

        let hash = compute_content_hash(&mut file, size).ok()?;

        Some(ScannedFile {
            path,
            hash,
            mime_type: mime_type.to_string(),
            size: metadata.len(),
            created_at: get_timestamp_in_secs(metadata.created()),
            modified_at: get_timestamp_in_secs(metadata.modified()),
        })
    } else {
        None
    }
}

fn compute_content_hash(file: &mut File, file_size: u64) -> Result<String, io::Error> {
    HASH_CTX.with(|ctx| {
        let mut ctx = ctx.borrow_mut();
        let HashContext { hasher, buffer } = &mut *ctx;

        hasher.reset();
        hasher.write_u64(file_size);
        file.seek(SeekFrom::Start(0))?;

        if file_size <= HASH_HEAD_SIZE + HASH_TAIL_SIZE {
            file.read_exact(&mut buffer[..file_size as usize])?;
            hasher.write(&buffer[..file_size as usize]);
        } else {
            file.read_exact(&mut buffer[..HASH_HEAD_SIZE as usize])?;
            hasher.write(&buffer[..HASH_HEAD_SIZE as usize]);

            file.seek(SeekFrom::Start(file_size - HASH_TAIL_SIZE))?;
            file.read_exact(&mut buffer[..HASH_TAIL_SIZE as usize])?;
            hasher.write(&buffer[..HASH_TAIL_SIZE as usize]);
        }

        Ok(format!("{:032x}", hasher.digest128()))
    })
}
