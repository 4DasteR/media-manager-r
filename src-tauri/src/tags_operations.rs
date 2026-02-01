use rusqlite::{params, Connection};

#[derive(thiserror::Error, Debug)]
pub enum TagError {
    #[error(transparent)]
    Query(#[from] rusqlite::Error),

    #[error("{0}")]
    Other(String),
}

pub fn insert_tags_into_db(conn: &mut Connection, tags: &[String]) -> Result<(), TagError> {
    let tx = conn.transaction()?;

    {
        let mut stmt = tx.prepare_cached("INSERT OR IGNORE INTO tags (name) VALUES (?)")?;

        for tag in tags {
            stmt.execute(params![tag])?;
        }
    }

    tx.commit()?;
    Ok(())
}

/*pub fn insert_tag_into_db(conn: &mut Connection, tag: String) -> Result<(), TagError>{
    insert_tags_into_db(conn, &vec![tag])
}*/

pub fn delete_tag_from_db(conn: &mut Connection, tag: String) -> Result<(), TagError> {
    let mut stmt = conn.prepare("DELETE FROM tags WHERE name = ?")?;
    stmt.execute(params![tag])?;
    Ok(())
}
