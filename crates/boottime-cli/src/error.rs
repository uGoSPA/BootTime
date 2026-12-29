use thiserror::Error;

/// Errors returned by the BootTime CLI and stdio MCP server.
#[derive(Debug, Error)]
pub enum CliError {
    #[error("{0}")]
    Core(#[from] boottime_core::CoreError),

    #[error("storage error: {0}")]
    Storage(#[from] boottime_storage::StorageError),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("invalid arguments: {0}")]
    Usage(String),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("operation refused: {0}")]
    Refused(String),
}
