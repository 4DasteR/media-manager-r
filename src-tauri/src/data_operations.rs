use crate::data_sync::DataSyncError;
use rayon::iter::ParallelIterator;
use rayon::prelude::IntoParallelRefIterator;
use rusqlite::Connection;
use std::path::Path;
use std::{fs, io};

pub fn update_file_path_in_db(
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

pub fn delete_file_in_db(conn: &Connection, path: &str) -> Result<(), DataSyncError> {
    conn.execute("DELETE FROM files WHERE path = ?", [path])?;
    Ok(())
}

pub fn update_file_favorite(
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

    let source_content = crate::data_sync::read_dir(from_path);

    if source_content.is_empty() {
        return Err(DataSyncError::Other(format!(
            "Source directory '{}' is empty!",
            from_path
        )));
    }

    let errors: Vec<String> = source_content
        .par_iter()
        .filter_map(|file| match move_file(file, from_dir, to_dir) {
            Ok(_) => None,
            Err(e) => Some(format!("{}: {}", file, e)),
        })
        .collect();

    cleanup_empty_dirs(from_dir);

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
                cleanup_empty_dirs(&path);
                let _ = fs::remove_dir(&path);
            }
        }
    }
}
