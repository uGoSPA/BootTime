use thiserror::Error;

/// Errors produced by BootTime's SQLite archival store.
#[derive(Debug, Error)]
pub enum StorageError {
    #[error("storage I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("JSON serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("invalid stored timestamp `{0}`")]
    InvalidTimestamp(String),

    #[error("unsupported database schema version {found} (max supported: {max_supported})")]
    UnsupportedSchemaVersion { found: i64, max_supported: i64 },

    #[error("unsupported history archive version {found} (max supported: {max_supported})")]
    UnsupportedArchiveVersion { found: u32, max_supported: u32 },

    #[error("invalid history archive: {0}")]
    InvalidArchive(String),
}
