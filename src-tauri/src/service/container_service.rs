use crate::service::{collect_paged_search, collect_query, fetch_count, SearchClause};
use rusqlite::{params, Connection, Row};
use serde::Serialize;
use std::collections::HashMap;

/// Type representing all possible error variations in `sevice::container_service` module.
#[derive(thiserror::Error, Debug)]
pub enum ContainerError {
    #[error(transparent)]
    Query(#[from] rusqlite::Error),
}

/// Representation of the container in the database.
#[derive(Serialize, Debug)]
pub struct Container {
    pub container_id: u64,
    pub name: String,
}

/// Groups all business logic related to containers.
pub struct ContainerService;

impl ContainerService {
    fn map_row(row: &Row) -> rusqlite::Result<Container> {
        Ok(Container {
            container_id: row.get(0)?,
            name: row.get(1)?,
        })
    }

    pub fn insert(conn: &Connection, container: String) -> Result<(), ContainerError> {
        conn.execute(
            "INSERT OR IGNORE INTO containers (name) VALUES (?)",
            [container],
        )?;
        Ok(())
    }

    pub fn delete(conn: &Connection, container: String) -> Result<(), ContainerError> {
        conn.execute("DELETE FROM containers WHERE name = ?", [container])?;
        Ok(())
    }

    pub fn add_to_file(
        conn: &Connection,
        file_id: u64,
        container_id: u64,
    ) -> Result<(), ContainerError> {
        conn.execute(
            "INSERT OR IGNORE INTO files_containers (file_id, container_id) VALUES (?,?)",
            [file_id, container_id],
        )?;
        Ok(())
    }

    pub fn remove_from_file(
        conn: &Connection,
        file_id: u64,
        container_id: u64,
    ) -> Result<(), ContainerError> {
        conn.execute(
            "DELETE FROM files_containers WHERE file_id = ? AND container_id = ?",
            [file_id, container_id],
        )?;
        Ok(())
    }

    pub fn get_like_limit(
        conn: &Connection,
        like: &str,
        limit: Option<u64>,
    ) -> Result<Vec<Container>, rusqlite::Error> {
        let query_limit = limit.and_then(|n| i64::try_from(n).ok()).unwrap_or(-1);

        collect_query(
            conn,
            "SELECT id, name FROM containers WHERE name LIKE '%' || ? || '%' ORDER BY name ASC LIMIT ?",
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
            "SELECT c.name, COUNT(fc.container_id)
             FROM containers c
             LEFT JOIN files_containers fc ON fc.container_id = c.id
             {}
             GROUP BY c.id
             ORDER BY c.name COLLATE NOCASE ASC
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
        let query = format!("SELECT COUNT(*) FROM containers {}", search.as_sql_str());

        fetch_count(conn, &query, search.0)
    }
}
