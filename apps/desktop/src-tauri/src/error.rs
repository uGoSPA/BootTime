use boottime_app::AppError;
use serde::{Serialize, Serializer};
use thiserror::Error;

/// Error type returned by BootTime desktop IPC command handlers.
///
/// Serializes as a human-readable string so Tauri v2 rejects the frontend promise
/// with a directly displayable message.
#[derive(Debug, Error)]
pub enum CommandError {
    #[error("{0}")]
    App(#[from] AppError),

    #[error("{0}")]
    Storage(#[from] boottime_storage::StorageError),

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
