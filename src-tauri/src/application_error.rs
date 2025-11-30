use serde::{Serialize, Serializer};
use std::error::Error;
use std::io;
use std::sync::PoisonError;

#[derive(thiserror::Error, Debug)]
pub enum ApplicationError {
    #[error(transparent)]
    DataSync(#[from] crate::data_sync::DataSyncError),

    #[error(transparent)]
    State(#[from] crate::app_state::StateError),

    #[error(transparent)]
    Thumbnail(#[from] crate::thumbnail_gen::ThumbnailError),

    #[error(transparent)]
    Config(#[from] crate::config_loader::ConfigError),

    #[error(transparent)]
    Tag(#[from] crate::tags_operations::TagError),

    #[error(transparent)]
    Io(#[from] io::Error),

    #[error("{0}")]
    Poison(String),

    #[error(transparent)]
    Tauri(#[from] tauri::Error),

    #[error("{0}")]
    Other(String),
}

impl<T> From<PoisonError<T>> for ApplicationError {
    fn from(err: PoisonError<T>) -> Self {
        ApplicationError::Poison(err.to_string())
    }
}

impl From<String> for ApplicationError {
    fn from(err: String) -> Self {
        ApplicationError::Other(err)
    }
}

impl From<&str> for ApplicationError {
    fn from(err: &str) -> Self {
        ApplicationError::Other(err.to_string())
    }
}

#[derive(Serialize)]
struct ErrorResponse {
    error_type: String,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
}

impl serde::Serialize for ApplicationError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let error_response = match self {
            ApplicationError::DataSync(e) => ErrorResponse {
                error_type: "DataSync".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            ApplicationError::State(e) => ErrorResponse {
                error_type: "State".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            ApplicationError::Thumbnail(e) => ErrorResponse {
                error_type: "Thumbnail".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            ApplicationError::Config(e) => ErrorResponse {
                error_type: "Config".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            ApplicationError::Tag(e) => ErrorResponse {
                error_type: "Tag".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            ApplicationError::Io(e) => ErrorResponse {
                error_type: "IO".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            ApplicationError::Poison(msg) => ErrorResponse {
                error_type: "Poison".to_string(),
                message: msg.clone(),
                source: None,
            },
            ApplicationError::Tauri(e) => ErrorResponse {
                error_type: "Tauri".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            ApplicationError::Other(msg) => ErrorResponse {
                error_type: "Other".to_string(),
                message: msg.clone(),
                source: None,
            },
        };

        error_response.serialize(serializer)
    }
}

// pub type UResult<T> = Result<T, UniversalError>;
