use std::io;
use std::sync::PoisonError;

pub mod data_sync;
pub mod thumbnail_sync;
pub mod volume_sync;

/// Type representing all possible error variations in `sync` module.
#[derive(thiserror::Error, Debug)]
pub enum DataSyncError {
    #[error(transparent)]
    Connection(#[from] r2d2::Error),

    #[error(transparent)]
    Query(#[from] rusqlite::Error),

    #[error(transparent)]
    Image(#[from] image::ImageError),

    #[error(transparent)]
    SerdeJson(#[from] serde_json::Error),

    #[error(transparent)]
    Lofty(#[from] lofty::error::LoftyError),

    #[error(transparent)]
    Io(#[from] io::Error),

    #[error("{0}")]
    Poison(String),

    #[error("{0}")]
    Other(String),
}

impl<T> From<PoisonError<T>> for DataSyncError {
    fn from(err: PoisonError<T>) -> Self {
        DataSyncError::Poison(err.to_string())
    }
}

impl From<String> for DataSyncError {
    fn from(err: String) -> Self {
        DataSyncError::Other(err)
    }
}

/// Type combining volume_id and relative_path into named tuple
#[derive(Hash, Eq, PartialEq)]
pub struct ResolvedPath(i64, String);
