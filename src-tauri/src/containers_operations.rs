use rusqlite::Connection;
use serde::Serialize;

#[derive(thiserror::Error, Debug)]
pub enum ContainerError {
    #[error(transparent)]
    Query(#[from] rusqlite::Error),
}

#[derive(Serialize, Debug)]
pub struct Container {
    pub container_id: u64,
    pub name: String,
}

pub fn insert_container_into_db(
    conn: &Connection,
    container: String,
) -> Result<(), ContainerError> {
    conn.execute(
        "INSERT OR IGNORE INTO containers (name) VALUES (?)",
        [container],
    )?;
    Ok(())
}

pub fn delete_container_from_db(
    conn: &Connection,
    container: String,
) -> Result<(), ContainerError> {
    conn.execute("DELETE FROM containers WHERE name = ?", [container])?;
    Ok(())
}

pub fn add_container_to_file(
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

pub fn remove_container_from_file(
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
