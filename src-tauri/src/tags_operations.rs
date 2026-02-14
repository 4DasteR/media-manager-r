use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashSet;
use std::io::BufRead;
use std::{fs, io};

#[derive(thiserror::Error, Debug)]
pub enum TagError {
    #[error(transparent)]
    Query(#[from] rusqlite::Error),

    #[error(transparent)]
    Io(#[from] io::Error),
    /*#[error("{0}")]
    Other(String),*/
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

    let mut tag_names = HashSet::new();
    let mut relationships = Vec::new();

    for line in reader.lines() {
        let line = line?.trim().to_string();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }

        if let Some((child, parents)) = line.split_once('<') {
            let child = child.trim().to_string();
            tag_names.insert(child.clone());

            for parent in parents.split(';') {
                let parent = parent.trim().to_string();
                if !parent.is_empty() {
                    tag_names.insert(parent.clone());
                    relationships.push((child.clone(), parent));
                }
            }
        } else {
            tag_names.insert(line);
        }
    }

    let tx = conn.transaction()?;
    {
        let mut insert_tag = tx.prepare_cached("INSERT OR IGNORE INTO tags (name) VALUES (?)")?;
        for name in &tag_names {
            insert_tag.execute([name])?;
        }

        let mut insert_relationship = tx.prepare_cached(
            "INSERT OR IGNORE INTO tags_relationships (child_id, parent_id)
             VALUES (
                 (SELECT id FROM tags WHERE name = ?),
                 (SELECT id FROM tags WHERE name = ?)
             )",
        )?;
        for (child, parent) in &relationships {
            insert_relationship.execute([child, parent])?;
        }
    }
    tx.commit()?;

    Ok(())
}

pub fn insert_tag_into_db(conn: &mut Connection, tag: String) -> Result<(), TagError> {
    let mut stmt = conn.prepare("INSERT OR IGNORE INTO tags (name) VALUES (?)")?;
    stmt.execute([tag])?;
    Ok(())
}

pub fn delete_tag_from_db(conn: &mut Connection, tag: String) -> Result<(), TagError> {
    let mut stmt = conn.prepare("DELETE FROM tags WHERE name = ?")?;
    stmt.execute([tag])?;
    Ok(())
}

pub fn add_tag_to_file(conn: &mut Connection, file_id: u64, tag_id: u64) -> Result<(), TagError> {
    let mut stmt = conn.prepare("INSERT OR IGNORE INTO files_tags VALUES (?, ?)")?;
    stmt.execute([file_id, tag_id])?;
    Ok(())
}

pub fn remove_tag_from_file(
    conn: &mut Connection,
    file_id: u64,
    tag_id: u64,
) -> Result<(), TagError> {
    let mut stmt = conn.prepare("DELETE FROM files_tags WHERE file_id = ? AND tag_id = ?")?;
    stmt.execute([file_id, tag_id])?;
    Ok(())
}
