use rusqlite::{Connection, ToSql};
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

pub fn insert_tag_into_db(conn: &Connection, tag: String) -> Result<(), TagError> {
    conn.execute("INSERT OR IGNORE INTO tags (name) VALUES (?)", [tag])?;
    Ok(())
}

pub fn delete_tag_from_db(conn: &Connection, tag: String) -> Result<(), TagError> {
    conn.execute("DELETE FROM tags WHERE name = ?", [tag])?;
    Ok(())
}

pub fn add_tag_to_file(conn: &Connection, file_id: u64, tag_id: u64) -> Result<(), TagError> {
    let sql = "
        WITH RECURSIVE ancestors AS (
            SELECT ?1 AS tag_id
            UNION
            SELECT tr.parent_id
            FROM tags_relationships tr
            INNER JOIN ancestors a ON tr.child_id = a.tag_id
        )
        INSERT OR IGNORE INTO files_tags (file_id, tag_id)
        SELECT ?2, tag_id FROM ancestors";

    conn.execute(sql, [tag_id, file_id])?;
    Ok(())
}

pub fn add_tags_to_file_by_name(
    conn: &Connection,
    file_id: u64,
    tag_names: &[String],
) -> Result<(), TagError> {
    if tag_names.is_empty() {
        return Ok(());
    }

    let sql = format!(
        "INSERT OR IGNORE INTO files_tags (file_id, tag_id) SELECT ?1, id FROM tags WHERE name IN ({})", 
        vec!["?"; tag_names.len()].join(", ")
    );

    let mut params: Vec<&dyn ToSql> = Vec::with_capacity(tag_names.len() + 1);
    params.push(&file_id);
    for tag_name in tag_names {
        params.push(tag_name)
    }

    conn.execute(&sql, &params[..])?;
    Ok(())
}

pub fn remove_tag_from_file(conn: &Connection, file_id: u64, tag_id: u64) -> Result<(), TagError> {
    conn.execute(
        "DELETE FROM files_tags WHERE file_id = ? AND tag_id = ?",
        [file_id, tag_id],
    )?;
    Ok(())
}
