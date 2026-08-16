use crate::service::{collect_query, SearchClause};
use rusqlite::{params, Connection, Row};
use serde::Serialize;

/// Type representing all possible error variations in `sevice::collection_service` module.
#[derive(thiserror::Error, Debug)]
pub enum CollectionError {
    #[error(transparent)]
    Query(#[from] rusqlite::Error),
}

/// Representation of the dynamic collection in the database.
#[derive(Serialize, Debug)]
pub struct DynamicCollection {
    pub id: u64,
    pub name: String,
    pub filter_query: String,
}

/// Groups all business logic related to dynamic collections.
pub struct CollectionService;

impl CollectionService {
    fn map_row(row: &Row) -> rusqlite::Result<DynamicCollection> {
        Ok(DynamicCollection {
            id: row.get(0)?,
            name: row.get(1)?,
            filter_query: row.get(2)?,
        })
    }

    pub fn upsert(
        conn: &Connection,
        name: String,
        filter_query: String,
    ) -> Result<(), CollectionError> {
        conn.execute(
            r#"
            INSERT INTO dynamic_collections (name, filter_query)
            VALUES (?1, ?2)
            ON CONFLICT(name) DO UPDATE SET
                filter_query = excluded.filter_query
            "#,
            params![name, filter_query],
        )?;
        Ok(())
    }

    pub fn delete(conn: &Connection, name: String) -> Result<(), CollectionError> {
        conn.execute(
            "DELETE FROM dynamic_collections WHERE name = ?",
            params![name],
        )?;
        Ok(())
    }

    pub fn get_by_name(
        conn: &Connection,
        name: &str,
    ) -> Result<Option<DynamicCollection>, rusqlite::Error> {
        let mut stmt = conn.prepare_cached(
            "SELECT id, name, filter_query FROM dynamic_collections WHERE name = ?",
        )?;
        let mut rows = stmt.query(params![name])?;

        match rows.next()? {
            Some(row) => Self::map_row(row).map(Some),
            None => Ok(None),
        }
    }

    pub fn get(
        conn: &Connection,
        search: Option<&str>,
    ) -> Result<Vec<DynamicCollection>, rusqlite::Error> {
        let search_clause = SearchClause::new(search);

        let query = format!(
            "SELECT id, name, filter_query
             FROM dynamic_collections
             {}
             ORDER BY name COLLATE NOCASE ASC",
            search_clause.as_sql_str()
        );

        if let Some(s) = search_clause.0 {
            collect_query(conn, &query, params![s], Self::map_row)
        } else {
            collect_query(conn, &query, params![], Self::map_row)
        }
    }
}
