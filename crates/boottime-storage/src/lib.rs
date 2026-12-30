//! WAL-mode SQLite history, snapshot, and change-baseline persistence for BootTime.

pub mod error;
pub mod path;
pub mod schema;
pub mod store;

pub use boottime_core;
pub use error::StorageError;
pub use path::{default_db_path, default_notification_icon_path};
pub use schema::LATEST_SCHEMA_VERSION;
pub use store::{HistoryStats, HistoryStore};
