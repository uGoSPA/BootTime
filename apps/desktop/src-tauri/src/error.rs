use serde::{Serialize, Serializer};
use thiserror::Error;

/// Error type returned by BootTime desktop IPC command handlers.
///
/// Serializes as a human-readable string so Tauri v2 rejects the frontend promise
/// with a directly displayable message.
#[derive(Debug, Error)]
pub enum CommandError {
    #[error("{0}")]
    Core(#[from] boottime_core::CoreError),

    #[error("{0}")]
    Storage(#[from] boottime_storage::StorageError),

    #[error("JSON serialization failed: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("operation refused: {0}")]
    Refused(String),

    #[error("invalid arguments: {0}")]
    Usage(String),

    #[error("{0}")]
    Internal(String),
}

impl Serialize for CommandError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}
