use rusqlite::{params, Connection};
use serde::Serialize;
use std::io::BufRead;
use std::{fs, io};

#[derive(thiserror::Error, Debug)]
pub enum TagError {
    #[error(transparent)]
    Query(#[from] rusqlite::Error),

    #[error(transparent)]
    Io(#[from] io::Error),

    #[error("{0}")]
    Other(String),
}

#[derive(Debug, Serialize)]
pub struct Tag {
    pub tag_id: u64,
    pub name: String,
}

const TAG_SEED: &str = "seed/tags.txt";

pub fn seed(conn: &mut Connection) -> Result<(), TagError> {
    let file = fs::File::open(TAG_SEED)?;
    let reader = io::BufReader::new(file);

    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare("INSERT OR IGNORE INTO tags (name) VALUES (?)")?;
        for line in reader.lines() {
            let line = line?;
            let name = line.trim();
            if !name.is_empty() {
                stmt.execute(params![name])?;
            }
        }
    }
    tx.commit()?;

    Ok(())
}

pub fn insert_tag_into_db(conn: &mut Connection, tag: String) -> Result<(), TagError> {
    let mut stmt = conn.prepare("INSERT OR IGNORE INTO tags (name) VALUES (?)")?;
    stmt.execute(params![tag])?;
    Ok(())
}

pub fn delete_tag_from_db(conn: &mut Connection, tag: String) -> Result<(), TagError> {
    let mut stmt = conn.prepare("DELETE FROM tags WHERE name = ?")?;
    stmt.execute(params![tag])?;
    Ok(())
}

pub fn add_tag_to_file(conn: &mut Connection, file_id: u64, tag_id: u64) -> Result<(), TagError> {
    let mut stmt = conn.prepare("INSERT OR IGNORE INTO files_tags VALUES (?, ?)")?;
    stmt.execute(params![file_id, tag_id])?;
    Ok(())
}

pub fn remove_tag_from_file(
    conn: &mut Connection,
    file_id: u64,
    tag_id: u64,
) -> Result<(), TagError> {
    let mut stmt = conn.prepare("DELETE FROM files_tags WHERE file_id = ? AND tag_id = ?")?;
    stmt.execute(params![file_id, tag_id])?;
    Ok(())
}
