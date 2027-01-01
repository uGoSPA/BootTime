//! WAL-mode SQLite history, snapshot, and change-baseline persistence for BootTime.

pub mod archive;
pub mod error;
pub mod log;
pub mod path;
pub mod schema;
pub mod store;

pub use archive::{
    BatchIngestReport, BootTelemetryEntry, ConflictPolicy, HistoryArchive, ImportPlan,
    ImportReport, SnapshotConflictKey, LATEST_ARCHIVE_FORMAT_VERSION,
};
pub use boottime_core;
pub use error::StorageError;
pub use log::{append_log, append_log_to, read_combined_logs, MAX_LOG_BYTES};
pub use path::{default_db_path, default_log_path, default_notification_icon_path};
pub use schema::LATEST_SCHEMA_VERSION;
pub use store::{HistoryStats, HistoryStore};
