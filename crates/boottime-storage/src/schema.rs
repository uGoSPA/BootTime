use chrono::Utc;
use rusqlite::{params, Connection, Transaction, TransactionBehavior};

use crate::error::StorageError;

/// Latest schema version supported by this build of `boottime-storage`.
pub const LATEST_SCHEMA_VERSION: i64 = 2;

const MIGRATION_V1: &str = r#"
CREATE TABLE IF NOT EXISTS boots (
    boot_id TEXT PRIMARY KEY,
    boot_start_utc TEXT NOT NULL,
    recorded_at_utc TEXT NOT NULL,
    start_known INTEGER NOT NULL,
    boot_type TEXT NOT NULL,
    is_degraded INTEGER NOT NULL,
    main_path_ms INTEGER NOT NULL,
    total_ms INTEGER NOT NULL,
    payload_json TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_boots_start_utc
    ON boots(boot_start_utc DESC, boot_id DESC);

CREATE TABLE IF NOT EXISTS slowdowns (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    boot_id TEXT NOT NULL,
    event_id INTEGER NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    degradation_ms INTEGER NOT NULL,
    total_ms INTEGER NOT NULL,
    payload_json TEXT NOT NULL,
    FOREIGN KEY (boot_id) REFERENCES boots(boot_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_slowdowns_boot_degradation
    ON slowdowns(boot_id, degradation_ms DESC, total_ms DESC, id ASC);

CREATE TABLE IF NOT EXISTS attributions (
    boot_id TEXT PRIMARY KEY,
    payload_json TEXT NOT NULL,
    FOREIGN KEY (boot_id) REFERENCES boots(boot_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS startup_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    scanned_at_utc TEXT NOT NULL,
    include_advanced INTEGER NOT NULL,
    item_count INTEGER NOT NULL,
    payload_json TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_startup_snapshots_scanned_at
    ON startup_snapshots(scanned_at_utc DESC, id DESC);

CREATE TABLE IF NOT EXISTS change_baselines (
    id TEXT PRIMARY KEY,
    changed_at_utc TEXT NOT NULL,
    startup_item_id TEXT NOT NULL,
    startup_item_name TEXT NOT NULL,
    source_kind TEXT NOT NULL,
    previous_state TEXT NOT NULL,
    new_state TEXT NOT NULL,
    note TEXT,
    payload_json TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_change_baselines_changed_at
    ON change_baselines(changed_at_utc DESC, id DESC);
"#;

const MIGRATION_V2: &str = r#"
CREATE TABLE IF NOT EXISTS app_preferences (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at_utc TEXT NOT NULL
);
"#;

const MIGRATIONS: &[(i64, &str)] = &[(1, MIGRATION_V1), (2, MIGRATION_V2)];

/// Runs idempotent forward schema migrations tracked via the `schema_version` table.
pub(crate) fn apply_migrations(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS schema_version (
            version INTEGER PRIMARY KEY,
            applied_at_utc TEXT NOT NULL
        );
        "#,
    )?;

    let current_version: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_version",
        [],
        |row| row.get(0),
    )?;

    if current_version > LATEST_SCHEMA_VERSION {
        return Err(StorageError::UnsupportedSchemaVersion {
            found: current_version,
            max_supported: LATEST_SCHEMA_VERSION,
        });
    }

    for &(version, sql) in MIGRATIONS {
        if version <= current_version {
            continue;
        }
        let tx = Transaction::new_unchecked(conn, TransactionBehavior::Immediate)?;
        tx.execute_batch(sql)?;
        let applied_at = crate::store::format_utc(Utc::now());
        tx.execute(
            "INSERT INTO schema_version (version, applied_at_utc) VALUES (?1, ?2)",
            params![version, applied_at],
        )?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }

    Ok(())
}
