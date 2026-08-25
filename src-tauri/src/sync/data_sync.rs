use crate::app_state::AppState;
use crate::sync::volume_sync::sync_volumes;
use crate::sync::DataSyncError;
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
use std::collections::HashSet;
use std::fs::File;
use std::hash::Hasher;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::str::FromStr;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, io};
use strum::{AsRefStr, EnumString};
use tauri::Manager;

/// Type representing multimedia variation.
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

/// Representation of the file with relevant metadata.
#[derive(Serialize)]
pub struct FileMetadata {
    pub volume_id: i64,
    pub path: String, // Relative inside the volume, absolute when read from database and sent via IPC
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

/// Extension of `FileMetadata` with database id and tags vector.
#[derive(Serialize)]
pub struct FileMetadataWithTags {
    pub file_id: u64,
    #[serde(flatten)]
    pub file_metadata: FileMetadata,
    pub tags: Vec<String>,
}

/// Extension of `FileMetadataWithTags` with favorite flag and containers vector.
#[derive(Serialize)]
pub struct FileMetadataExtended {
    #[serde(flatten)]
    pub file_metadata_with_tags: FileMetadataWithTags,
    pub favorited: bool,
    pub containers: Vec<String>,
}

/// Snippet of the file in the database.
struct DbFilePiece {
    id: i64,
    modified_at: u64,
    size: u64,
}

/// File metadata after scanning process with id of corresponding volume in the database.
struct ScannedFile {
    absolute_path: PathBuf,
    volume_id: i64,
    relative_path: String,
    hash: String,
    mime_type: String,
    size: u64,
    created_at: u64,
    modified_at: u64,
}

/// Representation of Xxh3 hasher and its buffer.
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
    /// Reusable hashing context with the buffer.
    static HASH_CTX: RefCell<HashContext> = RefCell::new(HashContext::new());
}

/// Thread pool for data operations.
static DATA_POOL: LazyLock<Arc<rayon::ThreadPool>> = LazyLock::new(|| {
    Arc::new(
        rayon::ThreadPoolBuilder::new()
            .num_threads((num_cpus::get_physical() * 4 / 5).max(1))
            .build()
            .expect("Failed to create thumbnail thread pool"),
    )
});

const HASH_HEAD_SIZE: u64 = 1024 * 1024;
const HASH_TAIL_SIZE: u64 = 64 * 1024;

/// Initializes database connection pool.
///
/// # Arguments
/// * `max_size` - maximum number of concurrent connections within the pool.
///
/// # Returns
/// Returns database pool with configured connection settings.
///
/// # Errors
/// If database file cannot be created or the schema generation fails returns `Err`.
///
pub fn establish_pool(
    database_path: &Path,
    max_size: u32,
) -> Result<Pool<SqliteConnectionManager>, DataSyncError> {
    if let Some(parent) = database_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let manager = SqliteConnectionManager::file(database_path).with_init(|conn| {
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
        CREATE TABLE IF NOT EXISTS volumes (
            id INTEGER PRIMARY KEY,
            uuid TEXT UNIQUE NOT NULL,
            label TEXT,
            mount_point TEXT NOT NULL,
            storage_type TEXT NOT NULL,
            available BOOLEAN DEFAULT 1
        );
        CREATE TABLE IF NOT EXISTS files (
            id INTEGER PRIMARY KEY,
            volume_id INTEGER NOT NULL,
            path TEXT NOT NULL,
            hash TEXT NOT NULL,
            media_type TEXT NOT NULL,
            mime_type TEXT NOT NULL,
            size INTEGER NOT NULL,
            extension TEXT NOT NULL,
            width INTEGER,
            height INTEGER,
            duration INTEGER,
            created_at INTEGER NOT NULL,
            modified_at INTEGER NOT NULL,
            FOREIGN KEY (volume_id) REFERENCES volumes (id) ON UPDATE CASCADE ON DELETE CASCADE,
            UNIQUE(volume_id, path)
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
        CREATE TABLE IF NOT EXISTS dynamic_collections (
            id INTEGER PRIMARY KEY,
            name TEXT UNIQUE NOT NULL,
            filter_query TEXT UNIQUE NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_file_hash ON files (hash);
        CREATE INDEX IF NOT EXISTS idx_file_modified_at ON files (modified_at);
        CREATE INDEX IF NOT EXISTS idx_file_size ON files (size);
        CREATE INDEX IF NOT EXISTS idx_files_tags_tag_id ON files_tags (tag_id);
        INSERT OR IGNORE INTO containers (id, name) VALUES (0, 'favorites');
        CREATE VIEW IF NOT EXISTS files_absolute_view AS
        SELECT
            f.id,
            rtrim(v.mount_point, '/\\') || '/' || f.path AS absolute_path
        FROM files f
        JOIN volumes v ON f.volume_id = v.id;
        CREATE VIRTUAL TABLE IF NOT EXISTS files_fts USING fts5(
            absolute_path,
            content='files_absolute_view',
            content_rowid='id',
            tokenize='trigram'
        );
        CREATE TRIGGER IF NOT EXISTS files_ai AFTER INSERT ON files BEGIN
            INSERT INTO files_fts(rowid, absolute_path)
            VALUES (
                new.id,
                (SELECT rtrim(mount_point, '/\\') || '/' || new.path FROM volumes WHERE id = new.volume_id)
            );
        END;
        CREATE TRIGGER IF NOT EXISTS files_ad AFTER DELETE ON files BEGIN
            INSERT INTO files_fts(files_fts, rowid, absolute_path)
            VALUES (
                'delete',
                old.id,
                (SELECT rtrim(mount_point, '/\\') || '/' || old.path FROM volumes WHERE id = old.volume_id)
            );
        END;
        CREATE TRIGGER IF NOT EXISTS files_au AFTER UPDATE OF path, volume_id ON files BEGIN
            INSERT INTO files_fts(files_fts, rowid, absolute_path)
            VALUES (
                'delete',
                old.id,
                (SELECT rtrim(mount_point, '/\\') || '/' || old.path FROM volumes WHERE id = old.volume_id)
            );
            INSERT INTO files_fts(rowid, absolute_path)
            VALUES (
                new.id,
                (SELECT rtrim(mount_point, '/\\') || '/' || new.path FROM volumes WHERE id = new.volume_id)
            );
        END;
        CREATE TRIGGER IF NOT EXISTS volumes_au AFTER UPDATE OF mount_point ON volumes BEGIN
            INSERT INTO files_fts(files_fts) VALUES ('rebuild');
        END;
        CREATE VIEW IF NOT EXISTS available_files AS
        SELECT
            f.id,
            rtrim(v.mount_point, '/\\') || '/' || f.path AS path,
            f.hash,
            f.media_type,
            f.mime_type,
            f.size,
            f.extension,
            f.width,
            f.height,
            f.duration,
            f.created_at,
            f.modified_at
        FROM files f
        JOIN volumes v ON f.volume_id = v.id
        WHERE v.available = 1;
        COMMIT;",
    )?;

    Ok(pool)
}

/// Loads parts of file metadata from the database.
///
/// # Arguments
/// * `conn` - reference to the sqlite connection.
///
/// # Returns
/// Returns `AHashMap` where key is a tuple of volume id and relative path with value being part of the corresponding file piece.
///
/// # Errors
/// If map value cannot be created, returns `Err`.
///
fn load_metadata_from_db(
    conn: &Connection,
) -> Result<AHashMap<(i64, String), DbFilePiece>, DataSyncError> {
    let mut stmt = conn.prepare(
        "SELECT f.id, f.volume_id, f.path, f.modified_at, f.size
         FROM files f
         JOIN volumes v ON f.volume_id = v.id
         WHERE v.available = 1",
    )?;

    let db_files = stmt
        .query_map([], |row| {
            Ok((
                (row.get(1)?, row.get(2)?),
                DbFilePiece {
                    id: row.get(0)?,
                    modified_at: row.get(3)?,
                    size: row.get(4)?,
                },
            ))
        })?
        .filter_map(|r| r.ok())
        .collect();

    Ok(db_files)
}

/// Synchronizes filesystem with the database.
///
/// # Arguments
/// * `app_handle` - reference to the application handle.
/// * `conn` - reference to the sqlite connection.
/// * `dirs` - iterable of directories to synchronize.
///
/// # Errors
/// Returns `Err` if:
/// * Volume synchronization fails.
/// * Settings cannot be updated to reflect volume changes.
/// * File watcher cannot be restarted after settings update.
/// * Database operations fail.
///
pub fn sync_database_with_filesystem(
    app_handle: &tauri::AppHandle,
    conn: &mut Connection,
    dirs: &[PathBuf],
) -> Result<(), DataSyncError> {
    let start = std::time::Instant::now();
    let volume_cache = sync_volumes(conn)?;
    let mut dirs_to_process = dirs.to_vec();

    // Update mounting point of volume within watched directories if changed
    if volume_cache.any_changes() {
        let updated_dirs: Vec<_> = dirs
            .iter()
            .map(|dir| volume_cache.replace_abs_path_mounting_point(dir.as_ref()))
            .collect();

        if dirs != updated_dirs {
            dirs_to_process = updated_dirs.clone();
            let state = app_handle.state::<AppState>();

            {
                let mut settings = state.settings.write()?;
                settings.directories = updated_dirs.clone();
                settings.save().map_err(|e| e.to_string())?;
            }

            state
                .file_watcher
                .lock()?
                .start(app_handle.clone(), updated_dirs)
                .map_err(|e| e.to_string())?;
        }
    }

    let db_files_map = load_metadata_from_db(conn)?;

    let mut scanned_files_set = AHashSet::new();
    let mut to_insert = Vec::new();
    let mut to_update = Vec::new();

    let scanned_files_new_or_updated = DATA_POOL.install(|| {
        dirs_to_process
            .iter()
            .flat_map(|dir| {
                WalkDir::new(dir)
                    .parallelism(jwalk::Parallelism::RayonExistingPool {
                        pool: DATA_POOL.clone(),
                        busy_timeout: None,
                    })
                    .skip_hidden(true)
                    .into_iter()
                    .filter_map(|entry| entry.ok())
                    .filter(|entry| entry.file_type().is_file())
                    .filter_map(|entry| {
                        let abs_path = entry.path();
                        let key = volume_cache.resolve_path(&abs_path)?;

                        // Track all scanned files via volume_id and relative path
                        scanned_files_set.insert(key.clone());

                        // Obtain metadata
                        let metadata = entry.metadata().ok()?;
                        let size = metadata.len();
                        let modified_at = get_timestamp_in_secs(metadata.modified());

                        // Skip unchanged files
                        if let Some(db_file) = db_files_map.get(&key) {
                            if db_file.size == size && db_file.modified_at == modified_at {
                                return None;
                            }
                        };

                        // Process and store only files to be upserted
                        let created_at = get_timestamp_in_secs(metadata.created());
                        scan_multimedia_file(&abs_path, key.0, key.1, size, created_at, modified_at)
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    });

    // Check for new and to be updated files
    scanned_files_new_or_updated.iter().for_each(|scanned| {
        let key = (scanned.volume_id, scanned.relative_path.clone());

        match db_files_map.get(&key) {
            None => to_insert.push(scanned),
            Some(db_file) => {
                if db_file.size != scanned.size || db_file.modified_at != scanned.modified_at {
                    to_update.push((db_file.id, scanned));
                }
            }
        }
    });

    // Check for files to be deleted
    let to_delete: Vec<i64> = db_files_map
        .into_iter()
        .filter(|(k, _)| !scanned_files_set.contains(k))
        .map(|(_, v)| v.id)
        .collect();

    let tx = conn.transaction()?;

    // Insert into the database
    if !to_insert.is_empty() {
        let new_metadata: Vec<FileMetadata> = DATA_POOL.install(|| {
            to_insert
                .par_iter()
                .filter_map(|scanned| get_metadata(scanned).ok())
                .collect()
        });

        if !new_metadata.is_empty() {
            insert_to_db(&tx, &new_metadata)?;
        }
    }

    // Update in the database
    if !to_update.is_empty() {
        let changed_metadata: Vec<(i64, FileMetadata)> = DATA_POOL.install(|| {
            to_update
                .par_iter()
                .filter_map(|(id, scanned)| get_metadata(scanned).ok().map(|meta| (*id, meta)))
                .collect()
        });

        if !changed_metadata.is_empty() {
            update_in_db(&tx, &changed_metadata)?;
        }
    }

    // Delete from the database
    if !to_delete.is_empty() {
        delete_from_db(&tx, &to_delete)?;
    }

    tx.commit()?;
    println!("{:?}", start.elapsed());
    Ok(())
}

fn insert_to_db(tx: &Transaction, files: &[FileMetadata]) -> Result<(), DataSyncError> {
    for chunk in files.chunks(250) {
        let values_placeholders =
            vec!["(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"; chunk.len()].join(",");

        let sql = format!(
            "INSERT INTO files
        (volume_id, path, hash, media_type, mime_type, size, extension, width, height, duration, created_at, modified_at)
        VALUES {values_placeholders}"
        );

        let mut params = Vec::with_capacity(chunk.len() * 12);
        for file in chunk {
            params.push(&file.volume_id as &dyn ToSql);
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

fn update_in_db(tx: &Transaction, files: &[(i64, FileMetadata)]) -> Result<(), DataSyncError> {
    let mut stmt = tx.prepare_cached(
        "UPDATE files SET
         hash = ?, media_type = ?, mime_type = ?, size = ?, extension = ?, width = ?,
         height = ?, duration = ?, created_at = ?, modified_at = ?
         WHERE id = ?",
    )?;
    for (id, file) in files {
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
            id,
        ])?;
    }
    Ok(())
}

fn delete_from_db(tx: &Transaction, ids: &[i64]) -> Result<(), DataSyncError> {
    for chunk in ids.chunks(500) {
        let sql = format!(
            "DELETE FROM files WHERE id IN ({})",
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

/// Multimedia properties of the file.
#[derive(Default)]
struct FileProperties {
    width: Option<u64>,
    height: Option<u64>,
    duration: Option<u64>,
}

/// Enriches `ScannedFile` into `FileMetadata`.
///
/// # Errors
/// If an extraction of the `FileProperties` of the file fail, returns `Err`.
///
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
        MediaType::Image => extract_image_metadata(&scanned.absolute_path)?,
        MediaType::Audio => extract_audio_metadata(&scanned.absolute_path)?,
        MediaType::Video => extract_video_metadata(&scanned.absolute_path)?,
        MediaType::Unknown => FileProperties::default(),
    };

    let extension = Path::new(&scanned.relative_path)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_lowercase();

    Ok(FileMetadata {
        volume_id: scanned.volume_id,
        path: scanned.relative_path.clone(),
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

/// Extracts width and height from the image file.
///
/// # Arguments
/// * `path` - absolute path to the file.
///
/// # Errors
/// If image dimensions cannot be read, returns `Err`.
///
fn extract_image_metadata(path: &Path) -> Result<FileProperties, DataSyncError> {
    let dim = imagesize::size(path).map_err(|e| e.to_string())?;
    Ok(FileProperties {
        width: Some(dim.width as u64),
        height: Some(dim.height as u64),
        duration: None,
    })
}

/// Extracts duration from the audio file.
///
/// # Arguments
/// * `path` - absolute path to the file.
///
/// # Errors
/// If audio duration cannot be read, returns `Err`.
///
fn extract_audio_metadata(path: &Path) -> Result<FileProperties, DataSyncError> {
    let tagged_file = Probe::open(path)?.read()?;
    let properties = tagged_file.properties();
    let duration = properties.duration().as_secs();

    Ok(FileProperties {
        width: None,
        height: None,
        duration: Some(duration),
    })
}

/// Extracts width, height and duration from the video file.
///
/// # Arguments
/// * `path` - absolute path to the file.
///
/// # Errors
/// If video dimensions and duration cannot be read, returns `Err`.
///
fn extract_video_metadata(path: &Path) -> Result<FileProperties, DataSyncError> {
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

/// Extracts width and height from the iterable of FFprobe streams of the video file.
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

/// Recursively walk directory and obtain a vector of all paths to files inside it.
///
/// Uses rayon parallelism and skips hidden files.
///
/// # Arguments
/// * `path` - absolute path to the directory.
///
pub fn walk_dir(path: &Path) -> Vec<PathBuf> {
    WalkDir::new(path)
        .parallelism(jwalk::Parallelism::RayonExistingPool {
            pool: DATA_POOL.clone(),
            busy_timeout: None,
        })
        .skip_hidden(true)
        .into_iter()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| entry.path())
        .collect()
}

/// Creates a `Hashset` with `ahash::RandomState` of all absolute paths of .webp files inside specified directory.
///
/// # Arguments
/// * `thumbnails_dir` - absolute path to the thumbnails' directory.
///
pub fn get_thumbnails_hashes(thumbnails_dir: &Path) -> HashSet<String, ahash::RandomState> {
    walk_dir(thumbnails_dir)
        .iter()
        .filter_map(|path| {
            if path.extension().is_some_and(|ext| ext == "webp") {
                path.file_stem()
                    .and_then(|stem| stem.to_str())
                    .map(|s| s.to_string())
            } else {
                None
            }
        })
        .collect()
}

/// Creates a UTC timestamp in seconds from the system time result.
fn get_timestamp_in_secs(time: Result<SystemTime, io::Error>) -> u64 {
    time.ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Performs general metadata extraction for specific file.
/// For optimization reasons additionally requires volume id from the database and relative path to the file.
///
/// # Arguments
/// * `absolute_path` - absolute path to the file.
/// * `volume_id` - database id of the volume on which the file is stored.
/// * `relative_path` - path to the file without the volume mounting point.
///
/// # Returns
/// Returns `Some(ScannedFile)` if extraction is successful, otherwise `None`.
///
fn scan_multimedia_file(
    absolute_path: &Path,
    volume_id: i64,
    relative_path: String,
    size: u64,
    created_at: u64,
    modified_at: u64,
) -> Option<ScannedFile> {
    let mut file = File::open(absolute_path).ok()?;
    let mut magic_buffer = [0u8; 256];
    let bytes_read = file.read(&mut magic_buffer).ok()?;
    let mime_type = infer::get(&magic_buffer[..bytes_read])?.mime_type();

    if mime_type.starts_with("image/")
        || mime_type.starts_with("video/")
        || mime_type.starts_with("audio/")
    {
        let hash = compute_content_hash(&mut file, size).ok()?;

        Some(ScannedFile {
            absolute_path: PathBuf::from(absolute_path),
            volume_id,
            relative_path,
            hash,
            mime_type: mime_type.to_string(),
            size,
            created_at,
            modified_at,
        })
    } else {
        None
    }
}

/// Computes 128 bit hash based on the size of the file, and head and tail segments of its content.
///
/// If file is smaller than sum of the head and tail, entire file content is hashed.
///
/// # Returns
/// Returns hash in hexadecimal format as a string.
///
/// # Errors
/// If file cannot be traveled or its content cannot be read, returns `Err`.
///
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
