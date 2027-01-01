use boottime_app::AppError;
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

    #[error("{0}")]
    Internal(String),
}

impl From<AppError> for CliError {
    fn from(err: AppError) -> Self {
        match err {
            AppError::Core(e) => Self::Core(e),
            AppError::Storage(e) => Self::Storage(e),
            AppError::Io(e) => Self::Io(e),
            AppError::Serialization(e) => Self::Json(e),
            AppError::NotFound(m) => Self::NotFound(m),
            AppError::Refused(m) => Self::Refused(m),
            AppError::Usage(m) => Self::Usage(m),
            AppError::Internal(m) => Self::Internal(m),
        }
    }
}
