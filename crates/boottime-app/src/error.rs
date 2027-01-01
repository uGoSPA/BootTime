use thiserror::Error;

/// Unified application error shared across GUI, CLI, MCP, and post-boot adapters.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    Core(#[from] boottime_core::CoreError),

    #[error("{0}")]
    Storage(#[from] boottime_storage::StorageError),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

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
