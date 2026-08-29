use serde::{Serialize, Serializer};
use std::error::Error;
use std::io;
use std::sync::PoisonError;

/// Type representing all possible error variations in the application scope.
#[derive(thiserror::Error, Debug)]
pub enum ApplicationError {
    #[error(transparent)]
    DataSync(crate::sync::DataSyncError),

    #[error(transparent)]
    Thumbnail(crate::thumbnail_gen::ThumbnailError),

    #[error(transparent)]
    Config(crate::config_loader::ConfigError),

    #[error(transparent)]
    Tag(crate::tag_service::TagError),

    #[error(transparent)]
    Container(crate::service::container_service::ContainerError),

    #[error(transparent)]
    Collection(crate::service::collection_service::CollectionError),

    #[error("Database query error")]
    Query(#[from] rusqlite::Error),

    #[error(transparent)]
    Io(io::Error),

    #[error("{0}")]
    Poison(String),

    #[error(transparent)]
    Tauri(tauri::Error),

    #[error(transparent)]
    TokioJoin(tokio::task::JoinError),

    #[error(transparent)]
    SerdeJson(serde_json::Error),

    #[error("{0}")]
    Other(String),
}

impl From<crate::sync::DataSyncError> for ApplicationError {
    fn from(err: crate::sync::DataSyncError) -> Self {
        ApplicationError::DataSync(err)
    }
}

impl From<crate::thumbnail_gen::ThumbnailError> for ApplicationError {
    fn from(err: crate::thumbnail_gen::ThumbnailError) -> Self {
        ApplicationError::Thumbnail(err)
    }
}

impl From<crate::config_loader::ConfigError> for ApplicationError {
    fn from(err: crate::config_loader::ConfigError) -> Self {
        ApplicationError::Config(err)
    }
}

impl From<crate::tag_service::TagError> for ApplicationError {
    fn from(err: crate::tag_service::TagError) -> Self {
        ApplicationError::Tag(err)
    }
}

impl From<crate::service::container_service::ContainerError> for ApplicationError {
    fn from(err: crate::service::container_service::ContainerError) -> Self {
        ApplicationError::Container(err)
    }
}

impl From<crate::service::collection_service::CollectionError> for ApplicationError {
    fn from(err: crate::service::collection_service::CollectionError) -> Self {
        ApplicationError::Collection(err)
    }
}

impl From<io::Error> for ApplicationError {
    fn from(err: io::Error) -> Self {
        ApplicationError::Io(err)
    }
}

impl From<tauri::Error> for ApplicationError {
    fn from(err: tauri::Error) -> Self {
        ApplicationError::Tauri(err)
    }
}

impl From<tokio::task::JoinError> for ApplicationError {
    fn from(err: tokio::task::JoinError) -> Self {
        ApplicationError::TokioJoin(err)
    }
}

impl From<serde_json::Error> for ApplicationError {
    fn from(err: serde_json::Error) -> Self {
        ApplicationError::SerdeJson(err)
    }
}

impl<T> From<PoisonError<T>> for ApplicationError {
    fn from(err: PoisonError<T>) -> Self {
        ApplicationError::Poison(err.to_string())
    }
}

impl From<r2d2::Error> for ApplicationError {
    fn from(value: r2d2::Error) -> Self {
        ApplicationError::Other(value.to_string())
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

/// Serialized `ApplicationError` data format sent over IPC.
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
            Self::DataSync(e) => ErrorResponse {
                error_type: "DataSync".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            Self::Thumbnail(e) => ErrorResponse {
                error_type: "Thumbnail".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            Self::Config(e) => ErrorResponse {
                error_type: "Config".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            Self::Tag(e) => ErrorResponse {
                error_type: "Tag".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            Self::Container(e) => ErrorResponse {
                error_type: "Container".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            Self::Collection(e) => ErrorResponse {
                error_type: "Dynamic Collection".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            Self::Query(e) => ErrorResponse {
                error_type: "Query".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            Self::Io(e) => ErrorResponse {
                error_type: "IO".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            Self::Poison(msg) => ErrorResponse {
                error_type: "Poison".to_string(),
                message: msg.clone(),
                source: None,
            },
            Self::Tauri(e) => ErrorResponse {
                error_type: "Tauri".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            Self::TokioJoin(e) => ErrorResponse {
                error_type: "Tokio Join".to_string(),
                message: e.to_string(),
                source: None,
            },
            Self::SerdeJson(e) => ErrorResponse {
                error_type: "SerdeJson".to_string(),
                message: e.to_string(),
                source: e.source().map(|s| s.to_string()),
            },
            Self::Other(msg) => ErrorResponse {
                error_type: "Other".to_string(),
                message: msg.clone(),
                source: None,
            },
        };

        error_response.serialize(serializer)
    }
}
