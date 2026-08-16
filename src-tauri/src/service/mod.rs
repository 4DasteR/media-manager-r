pub mod collection_service;
pub mod container_service;
pub mod file_service;
pub mod tag_service;

use rusqlite::{params, Connection, Row};

/// Generic helper function used to query database with row mapping function
/// that collects into vector.
///
/// # Arguments
/// * `conn` - reference to the sqlite connection.
/// * `query` - query to the database.
/// * `params` - parameters for the query.
/// * `map_fn` - function used to map acquired row data for the output.
///
/// # Returns
/// Returns vector of querried data mapped by given function.
///
/// # Errors
/// If database operation or mapping fails, returns `Err`.
///
pub(in crate::service) fn collect_query<T, P, F>(
    conn: &Connection,
    query: &str,
    params: P,
    map_fn: F,
) -> Result<Vec<T>, rusqlite::Error>
where
    P: rusqlite::Params,
    F: FnMut(&Row) -> rusqlite::Result<T>,
{
    let mut stmt = conn.prepare_cached(query)?;
    let rows = stmt
        .query_map(params, map_fn)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Helper function for creating string of placeholder values for database query.
pub(in crate::service) fn placeholders(n: usize) -> String {
    vec!["?"; n].join(", ")
}

/// Reusable struct representing path search clause for the query.
pub(in crate::service) struct SearchClause<'a>(pub Option<&'a str>);

impl<'a> SearchClause<'a> {
    pub fn new(search: Option<&'a str>) -> Self {
        Self(search.filter(|s| !s.is_empty()))
    }

    pub fn as_sql_str(&self) -> &'static str {
        if self.0.is_some() {
            "WHERE name LIKE '%' || ? || '%'"
        } else {
            ""
        }
    }
}

/// Maps row to the tuple where first element is text and second element is an integer.
fn map_row_to_string_number(row: &Row) -> rusqlite::Result<(String, u64)> {
    Ok((row.get(0)?, row.get(1)?))
}

pub(in crate::service) fn collect_paged_search(
    conn: &Connection,
    query: &str,
    search: Option<&str>,
    limit: u64,
    offset: u64,
) -> Result<Vec<(String, u64)>, rusqlite::Error> {
    match search {
        Some(s) => collect_query(
            conn,
            query,
            params![s, limit, offset],
            map_row_to_string_number,
        ),
        None => collect_query(
            conn,
            query,
            params![limit, offset],
            map_row_to_string_number,
        ),
    }
}

pub(in crate::service) fn fetch_count(
    conn: &Connection,
    query: &str,
    search: Option<&str>,
) -> Result<u64, rusqlite::Error> {
    let mut stmt = conn.prepare_cached(query)?;
    match search {
        Some(s) => stmt.query_row([s], |row| row.get(0)),
        None => stmt.query_row([], |row| row.get(0)),
    }
}
