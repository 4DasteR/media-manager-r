use crate::service::{collect_paged_search, collect_query, fetch_count, SearchClause};
use rusqlite::{params, Connection, Row, ToSql};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::io::BufRead;
use std::{fs, io};

/// Type representing all possible error variations in `sevice::tag_service` module.
#[derive(thiserror::Error, Debug)]
pub enum TagError {
    #[error(transparent)]
    Query(#[from] rusqlite::Error),

    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Representation of the tag in the database.
#[derive(Serialize)]
pub struct Tag {
    pub tag_id: u64,
    pub name: String,
}

/// Groups all business logic related to tags.
pub struct TagService;

impl TagService {
    const TAG_SEED: &'static str = "seed/tags.txt";

    fn map_row(row: &Row) -> rusqlite::Result<Tag> {
        Ok(Tag {
            tag_id: row.get(0)?,
            name: row.get(1)?,
        })
    }

    pub fn seed(conn: &mut Connection) -> Result<(), TagError> {
        let file = fs::File::open(Self::TAG_SEED)?;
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
            let mut insert_tag =
                tx.prepare_cached("INSERT OR IGNORE INTO tags (name) VALUES (?)")?;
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

    pub fn insert(conn: &Connection, tag: String) -> Result<(), TagError> {
        conn.execute("INSERT OR IGNORE INTO tags (name) VALUES (?)", [tag])?;
        Ok(())
    }

    pub fn delete(conn: &Connection, tag: String) -> Result<(), TagError> {
        conn.execute("DELETE FROM tags WHERE name = ?", [tag])?;
        Ok(())
    }

    pub fn add_to_file(conn: &Connection, file_id: u64, tag_id: u64) -> Result<(), TagError> {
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

    pub fn add_many_to_file_by_name(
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

    pub fn remove_from_file(conn: &Connection, file_id: u64, tag_id: u64) -> Result<(), TagError> {
        conn.execute(
            "DELETE FROM files_tags WHERE file_id = ? AND tag_id = ?",
            [file_id, tag_id],
        )?;
        Ok(())
    }

    pub fn get_like_limit(
        conn: &Connection,
        like: &str,
        limit: Option<u64>,
    ) -> Result<Vec<Tag>, rusqlite::Error> {
        let query_limit = limit.and_then(|n| i64::try_from(n).ok()).unwrap_or(-1);

        collect_query(
            conn,
            "SELECT id, name FROM tags WHERE name LIKE '%' || ? || '%' ORDER BY name ASC LIMIT ?",
            params![like, query_limit],
            Self::map_row,
        )
    }

    pub fn get_with_count_paged(
        conn: &Connection,
        page_num: u64,
        page_size: u64,
        search: Option<&str>,
    ) -> Result<HashMap<String, u64>, rusqlite::Error> {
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

        let rows = collect_paged_search(conn, &query, search.0, page_size, offset)?;

        Ok(rows.into_iter().collect())
    }

    pub fn get_total_count(
        conn: &Connection,
        search: Option<&str>,
    ) -> Result<u64, rusqlite::Error> {
        let search = SearchClause::new(search);
        let query = format!("SELECT COUNT(*) FROM tags {}", search.as_sql_str());

        fetch_count(conn, &query, search.0)
    }
}
