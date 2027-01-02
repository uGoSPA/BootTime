use std::path::Path;
use std::time::Duration;

use boottime_core::{
    AclStatus, BootRecord, BootType, ChangeBaseline, SlowdownItem, StartupAttribution,
    StartupInventory,
};
use chrono::{DateTime, SecondsFormat, Utc};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::error::StorageError;
use crate::schema::apply_migrations;

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Summary statistics for the persisted archival history database.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct HistoryStats {
    pub boot_count: u64,
    pub oldest_boot_utc: Option<DateTime<Utc>>,
    pub newest_boot_utc: Option<DateTime<Utc>>,
    pub snapshot_count: u64,
    pub baseline_count: u64,
}

/// On-demand WAL-mode SQLite archival store for BootTime telemetry and baselines.
pub struct HistoryStore {
    pub(crate) conn: Connection,
}

impl HistoryStore {
    /// Opens (or creates) a persistent WAL-mode SQLite database at `path`,
    /// creating missing parent directories and applying schema migrations.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }

        let conn = Connection::open(path)?;
        conn.busy_timeout(BUSY_TIMEOUT)?;
        conn.query_row("PRAGMA journal_mode = WAL", [], |row| {
            row.get::<_, String>(0)
        })?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;

        apply_migrations(&conn)?;
        Ok(Self { conn })
    }

    /// Opens an isolated in-memory SQLite database with foreign keys enabled
    /// and the full schema initialized.
    pub fn open_in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()?;
        conn.busy_timeout(BUSY_TIMEOUT)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;

        apply_migrations(&conn)?;
        Ok(Self { conn })
    }

    /// Inserts or updates a boot record by `boot_id` without cascading deletes
    /// to existing slowdowns or attribution rows.
    pub fn upsert_boot(&self, record: &BootRecord) -> Result<(), StorageError> {
        upsert_boot_on_conn(&self.conn, record, true)
    }

    /// Lists up to `limit` boot records ordered newest-first by `boot_start_utc`.
    pub fn list_boots(&self, limit: usize) -> Result<Vec<BootRecord>, StorageError> {
        if limit == 0 {
            return Ok(Vec::new());
        }

        let mut stmt = self.conn.prepare(
            r#"
            SELECT payload_json
            FROM boots
            ORDER BY boot_start_utc DESC, boot_id DESC
            LIMIT ?1
            "#,
        )?;
        let rows = stmt.query_map(params![usize_to_limit(limit)], |row| {
            row.get::<_, String>(0)
        })?;

        let mut boots = Vec::new();
        for row in rows {
            let json = row?;
            boots.push(serde_json::from_str(&json)?);
        }
        Ok(boots)
    }

    /// Fetches a single boot record by its deterministic `boot_id`.
    pub fn get_boot(&self, boot_id: &str) -> Result<Option<BootRecord>, StorageError> {
        get_boot_on_conn(&self.conn, boot_id)
    }

    /// Atomically replaces all slowdown items associated with `boot_id`.
    ///
    /// Requires `boot_id` to exist in `boots` (enforced via foreign key constraint).
    pub fn upsert_slowdowns(
        &self,
        boot_id: &str,
        items: &[SlowdownItem],
    ) -> Result<(), StorageError> {
        let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
        replace_slowdowns_on_conn(&tx, boot_id, items)?;
        tx.commit()?;
        Ok(())
    }

    /// Returns all slowdown items for `boot_id` ordered by `degradation_ms` DESC.
    pub fn get_slowdowns(&self, boot_id: &str) -> Result<Vec<SlowdownItem>, StorageError> {
        get_slowdowns_on_conn(&self.conn, boot_id)
    }

    /// Inserts or updates the Run-key startup attribution for `boot_id`.
    ///
    /// Requires `boot_id` to exist in `boots` (enforced via foreign key constraint).
    pub fn upsert_attribution(
        &self,
        boot_id: &str,
        attribution: &StartupAttribution,
    ) -> Result<(), StorageError> {
        upsert_attribution_on_conn(&self.conn, boot_id, attribution)
    }

    /// Fetches the persisted startup attribution for `boot_id`, if present.
    pub fn get_attribution(
        &self,
        boot_id: &str,
    ) -> Result<Option<StartupAttribution>, StorageError> {
        get_attribution_on_conn(&self.conn, boot_id)
    }

    /// Persists a startup inventory snapshot and returns its assigned row ID.
    pub fn save_startup_snapshot(&self, inventory: &StartupInventory) -> Result<i64, StorageError> {
        insert_startup_snapshot_on_conn(&self.conn, inventory)
    }

    /// Returns the most recently scanned startup inventory snapshot, if any.
    pub fn latest_startup_snapshot(&self) -> Result<Option<StartupInventory>, StorageError> {
        let json: Option<String> = self
            .conn
            .query_row(
                r#"
                SELECT payload_json
                FROM startup_snapshots
                ORDER BY scanned_at_utc DESC, id DESC
                LIMIT 1
                "#,
                [],
                |row| row.get(0),
            )
            .optional()?;

        json.map(|raw| serde_json::from_str(&raw).map_err(StorageError::from))
            .transpose()
    }

    /// Returns the most recent startup snapshot scanned at or before `timestamp_utc`.
    pub fn startup_snapshot_before(
        &self,
        timestamp_utc: DateTime<Utc>,
    ) -> Result<Option<StartupInventory>, StorageError> {
        let ts = format_utc(timestamp_utc);
        let json: Option<String> = self
            .conn
            .query_row(
                r#"
                SELECT payload_json
                FROM startup_snapshots
                WHERE scanned_at_utc <= ?1
                ORDER BY scanned_at_utc DESC, id DESC
                LIMIT 1
                "#,
                params![ts],
                |row| row.get(0),
            )
            .optional()?;

        json.map(|raw| serde_json::from_str(&raw).map_err(StorageError::from))
            .transpose()
    }

    /// Returns the earliest startup snapshot scanned strictly after `timestamp_utc`.
    pub fn startup_snapshot_after(
        &self,
        timestamp_utc: DateTime<Utc>,
    ) -> Result<Option<StartupInventory>, StorageError> {
        let ts = format_utc(timestamp_utc);
        let json: Option<String> = self
            .conn
            .query_row(
                r#"
                SELECT payload_json
                FROM startup_snapshots
                WHERE scanned_at_utc > ?1
                ORDER BY scanned_at_utc ASC, id ASC
                LIMIT 1
                "#,
                params![ts],
                |row| row.get(0),
            )
            .optional()?;

        json.map(|raw| serde_json::from_str(&raw).map_err(StorageError::from))
            .transpose()
    }

    /// Records or updates a change baseline by `id`.
    pub fn record_change_baseline(&self, baseline: &ChangeBaseline) -> Result<(), StorageError> {
        record_change_baseline_on_conn(&self.conn, baseline)
    }

    /// Lists up to `limit` change baselines ordered newest-first by `changed_at_utc`.
    pub fn list_change_baselines(&self, limit: usize) -> Result<Vec<ChangeBaseline>, StorageError> {
        if limit == 0 {
            return Ok(Vec::new());
        }

        let mut stmt = self.conn.prepare(
            r#"
            SELECT payload_json
            FROM change_baselines
            ORDER BY changed_at_utc DESC, id DESC
            LIMIT ?1
            "#,
        )?;
        let rows = stmt.query_map(params![usize_to_limit(limit)], |row| {
            row.get::<_, String>(0)
        })?;

        let mut baselines = Vec::new();
        for row in rows {
            let json = row?;
            baselines.push(serde_json::from_str(&json)?);
        }
        Ok(baselines)
    }

    /// Fetches a single change baseline by `id`, if present.
    pub fn get_change_baseline(&self, id: &str) -> Result<Option<ChangeBaseline>, StorageError> {
        get_change_baseline_on_conn(&self.conn, id)
    }

    /// Returns row counts and boot timestamp bounds for the stored history.
    pub fn stats(&self) -> Result<HistoryStats, StorageError> {
        stats_on_conn(&self.conn)
    }

    /// Reads a raw string preference value by key.
    pub fn get_preference(&self, key: &str) -> Result<Option<String>, StorageError> {
        self.conn
            .query_row(
                "SELECT value FROM app_preferences WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(StorageError::from)
    }

    /// Inserts or updates a raw string preference value by key.
    pub fn set_preference(&self, key: &str, value: &str) -> Result<(), StorageError> {
        let updated_at_utc = format_utc(Utc::now());
        self.conn.execute(
            r#"
            INSERT INTO app_preferences (key, value, updated_at_utc)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(key) DO UPDATE SET
                value = excluded.value,
                updated_at_utc = excluded.updated_at_utc
            "#,
            params![key, value, updated_at_utc],
        )?;
        Ok(())
    }

    /// Whether post-boot duration briefing notifications are enabled (defaults to `true`).
    pub fn get_post_boot_notify_enabled(&self) -> Result<bool, StorageError> {
        Ok(match self.get_preference(PREF_POST_BOOT_NOTIFY_ENABLED)? {
            Some(v) => !matches!(v.trim().to_ascii_lowercase().as_str(), "false" | "0" | "no"),
            None => true,
        })
    }

    /// Persists the post-boot duration briefing notification preference.
    pub fn set_post_boot_notify_enabled(&self, enabled: bool) -> Result<(), StorageError> {
        self.set_preference(
            PREF_POST_BOOT_NOTIFY_ENABLED,
            if enabled { "true" } else { "false" },
        )
    }

    /// Whether optional Hibernate Resume briefing notifications (via Windows Task Scheduler) are
    /// enabled (opt-in; defaults to `false`).
    pub fn get_hibernate_notify_enabled(&self) -> Result<bool, StorageError> {
        Ok(match self.get_preference(PREF_HIBERNATE_NOTIFY_ENABLED)? {
            Some(v) => matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes"),
            None => false,
        })
    }

    /// Persists the optional Hibernate Resume briefing notification preference.
    pub fn set_hibernate_notify_enabled(&self, enabled: bool) -> Result<(), StorageError> {
        self.set_preference(
            PREF_HIBERNATE_NOTIFY_ENABLED,
            if enabled { "true" } else { "false" },
        )
    }

    /// Reads the user's preferred UI/notification language tag (e.g., `en-US` or `zh-CN`).
    pub fn get_preferred_language(&self) -> Result<Option<String>, StorageError> {
        self.get_preference(PREF_PREFERRED_LANGUAGE)
    }

    /// Persists the user's preferred UI/notification language tag.
    pub fn set_preferred_language(&self, lang: &str) -> Result<(), StorageError> {
        self.set_preference(PREF_PREFERRED_LANGUAGE, lang.trim())
    }

    /// Reads the last `boot_id` for which a post-boot notification was dispatched.
    pub fn get_last_notified_boot_id(&self) -> Result<Option<String>, StorageError> {
        self.get_preference(PREF_LAST_NOTIFIED_BOOT_ID)
    }

    /// Persists the last `boot_id` for which a post-boot notification was dispatched.
    pub fn set_last_notified_boot_id(&self, boot_id: &str) -> Result<(), StorageError> {
        self.set_preference(PREF_LAST_NOTIFIED_BOOT_ID, boot_id)
    }

    /// Reads the UTC timestamp of the most recent `--post-boot` worker run.
    pub fn get_last_post_boot_run_utc(&self) -> Result<Option<DateTime<Utc>>, StorageError> {
        self.get_preference(PREF_LAST_POST_BOOT_RUN_UTC)?
            .as_deref()
            .map(parse_utc)
            .transpose()
    }

    /// Persists the UTC timestamp of the most recent `--post-boot` worker run.
    pub fn set_last_post_boot_run_utc(&self, ts: DateTime<Utc>) -> Result<(), StorageError> {
        self.set_preference(PREF_LAST_POST_BOOT_RUN_UTC, &format_utc(ts))
    }

    /// Whether BootTime automatically checks GitHub Releases on launch (defaults to `true`).
    pub fn get_auto_check_updates(&self) -> Result<bool, StorageError> {
        Ok(match self.get_preference(PREF_AUTO_CHECK_UPDATES)? {
            Some(v) => !matches!(v.trim().to_ascii_lowercase().as_str(), "false" | "0" | "no"),
            None => true,
        })
    }

    /// Persists whether BootTime automatically checks GitHub Releases on launch.
    pub fn set_auto_check_updates(&self, enabled: bool) -> Result<(), StorageError> {
        self.set_preference(
            PREF_AUTO_CHECK_UPDATES,
            if enabled { "true" } else { "false" },
        )
    }

    /// Whether update checks include GitHub pre-release / beta builds (defaults to `false`).
    pub fn get_include_prereleases(&self) -> Result<bool, StorageError> {
        Ok(match self.get_preference(PREF_INCLUDE_PRERELEASES)? {
            Some(v) => matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes"),
            None => false,
        })
    }

    /// Persists whether update checks include GitHub pre-release / beta builds.
    pub fn set_include_prereleases(&self, enabled: bool) -> Result<(), StorageError> {
        self.set_preference(
            PREF_INCLUDE_PRERELEASES,
            if enabled { "true" } else { "false" },
        )
    }

    /// Returns the version string muted by "Don't remind me for this version", if any.
    pub fn get_skipped_update_version(&self) -> Result<Option<String>, StorageError> {
        Ok(self
            .get_preference(PREF_SKIPPED_UPDATE_VERSION)?
            .map(|v| boottime_core::normalize_version(&v))
            .filter(|v| !v.is_empty()))
    }

    /// Sets or clears the muted update version preference.
    pub fn set_skipped_update_version(&self, version: Option<&str>) -> Result<(), StorageError> {
        match version
            .map(boottime_core::normalize_version)
            .filter(|v| !v.is_empty())
        {
            Some(norm) => self.set_preference(PREF_SKIPPED_UPDATE_VERSION, &norm),
            None => {
                self.conn.execute(
                    "DELETE FROM app_preferences WHERE key = ?1",
                    params![PREF_SKIPPED_UPDATE_VERSION],
                )?;
                Ok(())
            }
        }
    }

    /// Reads the UTC timestamp of the most recent update check, if any.
    pub fn get_last_update_check_utc(&self) -> Result<Option<DateTime<Utc>>, StorageError> {
        self.get_preference(PREF_LAST_UPDATE_CHECK_UTC)?
            .as_deref()
            .map(parse_utc)
            .transpose()
    }

    /// Persists the UTC timestamp of the most recent update check.
    pub fn set_last_update_check_utc(&self, ts: DateTime<Utc>) -> Result<(), StorageError> {
        self.set_preference(PREF_LAST_UPDATE_CHECK_UTC, &format_utc(ts))
    }

    /// Whether BootTime requests UAC Administrator elevation on interactive launch (defaults to `false`).
    pub fn get_always_run_as_admin(&self) -> Result<bool, StorageError> {
        Ok(match self.get_preference(PREF_ALWAYS_RUN_AS_ADMIN)? {
            Some(v) => matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true"),
            None => false,
        })
    }

    /// Persists whether BootTime should request UAC Administrator elevation on interactive launch.
    pub fn set_always_run_as_admin(&self, enabled: bool) -> Result<(), StorageError> {
        self.set_preference(PREF_ALWAYS_RUN_AS_ADMIN, if enabled { "1" } else { "0" })
    }

    /// Whether the one-time silent WPN notification handler registration handshake has completed (defaults to `false`).
    pub fn get_wpn_handler_primed(&self) -> Result<bool, StorageError> {
        Ok(match self.get_preference(PREF_WPN_HANDLER_PRIMED)? {
            Some(v) => matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true"),
            None => false,
        })
    }

    /// Persists whether the one-time silent WPN notification handler registration handshake has completed.
    pub fn set_wpn_handler_primed(&self, primed: bool) -> Result<(), StorageError> {
        self.set_preference(PREF_WPN_HANDLER_PRIMED, if primed { "1" } else { "0" })
    }

    /// Reads the last full startup inventory cached for instant startup rendering (does not touch
    /// `startup_snapshots` archival history rows). Returns `Ok(None)` if absent or unparseable.
    pub fn get_cached_startup_inventory(&self) -> Result<Option<StartupInventory>, StorageError> {
        Ok(self
            .get_preference(PREF_CACHED_STARTUP_INVENTORY_JSON)?
            .and_then(|raw| serde_json::from_str::<StartupInventory>(&raw).ok()))
    }

    /// Persists the latest full startup inventory for instant startup rendering.
    pub fn set_cached_startup_inventory(
        &self,
        inventory: &StartupInventory,
    ) -> Result<(), StorageError> {
        let json = serde_json::to_string(inventory)?;
        self.set_preference(PREF_CACHED_STARTUP_INVENTORY_JSON, &json)
    }

    /// Reads the last observed Event Log ACL status cached for instant startup rendering.
    pub fn get_cached_acl_status(&self) -> Result<Option<AclStatus>, StorageError> {
        Ok(self
            .get_preference(PREF_CACHED_ACL_STATUS_JSON)?
            .and_then(|raw| serde_json::from_str::<AclStatus>(&raw).ok()))
    }

    /// Persists the latest observed Event Log ACL status for instant startup rendering.
    pub fn set_cached_acl_status(&self, status: &AclStatus) -> Result<(), StorageError> {
        let json = serde_json::to_string(status)?;
        self.set_preference(PREF_CACHED_ACL_STATUS_JSON, &json)
    }
}

const PREF_POST_BOOT_NOTIFY_ENABLED: &str = "post_boot_notify_enabled";
const PREF_HIBERNATE_NOTIFY_ENABLED: &str = "hibernate_notify_enabled";
const PREF_PREFERRED_LANGUAGE: &str = "preferred_language";
const PREF_LAST_NOTIFIED_BOOT_ID: &str = "last_notified_boot_id";
const PREF_LAST_POST_BOOT_RUN_UTC: &str = "last_post_boot_run_utc";
const PREF_AUTO_CHECK_UPDATES: &str = "auto_check_updates";
const PREF_INCLUDE_PRERELEASES: &str = "include_prereleases";
const PREF_SKIPPED_UPDATE_VERSION: &str = "skipped_update_version";
const PREF_LAST_UPDATE_CHECK_UTC: &str = "last_update_check_utc";
const PREF_ALWAYS_RUN_AS_ADMIN: &str = "always_run_as_admin";
const PREF_WPN_HANDLER_PRIMED: &str = "wpn_handler_primed";
const PREF_CACHED_STARTUP_INVENTORY_JSON: &str = "cached_startup_inventory_json";
const PREF_CACHED_ACL_STATUS_JSON: &str = "cached_acl_status_json";

/// Formats UTC timestamps at fixed nanosecond width so SQLite lexicographic ordering
/// matches chronological ordering exactly.
pub(crate) fn format_utc(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Nanos, true)
}

fn parse_utc(raw: &str) -> Result<DateTime<Utc>, StorageError> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|_| StorageError::InvalidTimestamp(raw.to_string()))
}

fn enum_label<T: Serialize>(value: &T) -> Result<String, StorageError> {
    match serde_json::to_value(value)? {
        serde_json::Value::String(s) => Ok(s),
        other => Ok(other.to_string()),
    }
}

fn u64_to_i64(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn usize_to_limit(limit: usize) -> i64 {
    i64::try_from(limit).unwrap_or(i64::MAX)
}

pub(crate) fn upsert_boot_on_conn(
    conn: &Connection,
    record: &BootRecord,
    preserve_enrichment: bool,
) -> Result<(), StorageError> {
    let mut effective_buf: Option<BootRecord> = None;
    if preserve_enrichment {
        let needs_boot_type = record.boot_type == BootType::Unknown;
        let needs_degradation = record.is_degraded && record.degradation.is_none();
        if needs_boot_type || needs_degradation {
            if let Some(existing) = get_boot_on_conn(conn, &record.boot_id)? {
                let mut cloned = record.clone();
                let mut modified = false;
                if needs_boot_type && existing.boot_type != BootType::Unknown {
                    cloned.boot_type = existing.boot_type;
                    modified = true;
                }
                if needs_degradation && existing.degradation.is_some() {
                    cloned.degradation = existing.degradation;
                    modified = true;
                }
                if modified {
                    effective_buf = Some(cloned);
                }
            }
        }
    }
    let effective = effective_buf.as_ref().unwrap_or(record);
    let boot_start_utc = format_utc(effective.boot_start_utc);
    let recorded_at_utc = format_utc(effective.recorded_at_utc);
    let boot_type = enum_label(&effective.boot_type)?;
    let payload_json = serde_json::to_string(effective)?;

    conn.execute(
        r#"
        INSERT INTO boots (
            boot_id,
            boot_start_utc,
            recorded_at_utc,
            start_known,
            boot_type,
            is_degraded,
            main_path_ms,
            total_ms,
            payload_json
        )
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
        ON CONFLICT(boot_id) DO UPDATE SET
            boot_start_utc = excluded.boot_start_utc,
            recorded_at_utc = excluded.recorded_at_utc,
            start_known = excluded.start_known,
            boot_type = excluded.boot_type,
            is_degraded = excluded.is_degraded,
            main_path_ms = excluded.main_path_ms,
            total_ms = excluded.total_ms,
            payload_json = excluded.payload_json
        "#,
        params![
            effective.boot_id,
            boot_start_utc,
            recorded_at_utc,
            i64::from(effective.start_known),
            boot_type,
            i64::from(effective.is_degraded),
            u64_to_i64(effective.phases.main_path_ms),
            u64_to_i64(effective.phases.total_ms),
            payload_json,
        ],
    )?;

    Ok(())
}

pub(crate) fn get_boot_on_conn(
    conn: &Connection,
    boot_id: &str,
) -> Result<Option<BootRecord>, StorageError> {
    let json: Option<String> = conn
        .query_row(
            "SELECT payload_json FROM boots WHERE boot_id = ?1",
            params![boot_id],
            |row| row.get(0),
        )
        .optional()?;

    json.map(|raw| serde_json::from_str(&raw).map_err(StorageError::from))
        .transpose()
}

pub(crate) fn replace_slowdowns_on_conn(
    conn: &Connection,
    boot_id: &str,
    items: &[SlowdownItem],
) -> Result<(), StorageError> {
    conn.execute("DELETE FROM slowdowns WHERE boot_id = ?1", params![boot_id])?;

    let mut stmt = conn.prepare(
        r#"
        INSERT INTO slowdowns (
            boot_id,
            event_id,
            kind,
            name,
            degradation_ms,
            total_ms,
            payload_json
        )
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
        "#,
    )?;

    for item in items {
        let kind = enum_label(&item.kind)?;
        let payload_json = serde_json::to_string(item)?;
        stmt.execute(params![
            boot_id,
            i64::from(item.event_id),
            kind,
            item.name,
            u64_to_i64(item.degradation_ms),
            u64_to_i64(item.total_ms),
            payload_json,
        ])?;
    }

    Ok(())
}

pub(crate) fn get_slowdowns_on_conn(
    conn: &Connection,
    boot_id: &str,
) -> Result<Vec<SlowdownItem>, StorageError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT payload_json
        FROM slowdowns
        WHERE boot_id = ?1
        ORDER BY degradation_ms DESC, total_ms DESC, id ASC
        "#,
    )?;
    let rows = stmt.query_map(params![boot_id], |row| row.get::<_, String>(0))?;

    let mut items = Vec::new();
    for row in rows {
        let json = row?;
        items.push(serde_json::from_str(&json)?);
    }
    Ok(items)
}

pub(crate) fn upsert_attribution_on_conn(
    conn: &Connection,
    boot_id: &str,
    attribution: &StartupAttribution,
) -> Result<(), StorageError> {
    let payload_json = serde_json::to_string(attribution)?;
    conn.execute(
        r#"
        INSERT INTO attributions (boot_id, payload_json)
        VALUES (?1, ?2)
        ON CONFLICT(boot_id) DO UPDATE SET
            payload_json = excluded.payload_json
        "#,
        params![boot_id, payload_json],
    )?;
    Ok(())
}

pub(crate) fn delete_attribution_on_conn(
    conn: &Connection,
    boot_id: &str,
) -> Result<(), StorageError> {
    conn.execute(
        "DELETE FROM attributions WHERE boot_id = ?1",
        params![boot_id],
    )?;
    Ok(())
}

pub(crate) fn get_attribution_on_conn(
    conn: &Connection,
    boot_id: &str,
) -> Result<Option<StartupAttribution>, StorageError> {
    let json: Option<String> = conn
        .query_row(
            "SELECT payload_json FROM attributions WHERE boot_id = ?1",
            params![boot_id],
            |row| row.get(0),
        )
        .optional()?;

    json.map(|raw| serde_json::from_str(&raw).map_err(StorageError::from))
        .transpose()
}

pub(crate) fn insert_startup_snapshot_on_conn(
    conn: &Connection,
    inventory: &StartupInventory,
) -> Result<i64, StorageError> {
    let scanned_at_utc = format_utc(inventory.scanned_at_utc);
    let payload_json = serde_json::to_string(inventory)?;
    let item_count = i64::try_from(inventory.items.len()).unwrap_or(i64::MAX);

    conn.execute(
        r#"
        INSERT INTO startup_snapshots (
            scanned_at_utc,
            include_advanced,
            item_count,
            payload_json
        )
        VALUES (?1, ?2, ?3, ?4)
        "#,
        params![
            scanned_at_utc,
            i64::from(inventory.include_advanced),
            item_count,
            payload_json,
        ],
    )?;

    Ok(conn.last_insert_rowid())
}

pub(crate) fn record_change_baseline_on_conn(
    conn: &Connection,
    baseline: &ChangeBaseline,
) -> Result<(), StorageError> {
    let changed_at_utc = format_utc(baseline.changed_at_utc);
    let source_kind = enum_label(&baseline.source_kind)?;
    let previous_state = enum_label(&baseline.previous_state)?;
    let new_state = enum_label(&baseline.new_state)?;
    let payload_json = serde_json::to_string(baseline)?;

    conn.execute(
        r#"
        INSERT INTO change_baselines (
            id,
            changed_at_utc,
            startup_item_id,
            startup_item_name,
            source_kind,
            previous_state,
            new_state,
            note,
            payload_json
        )
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
        ON CONFLICT(id) DO UPDATE SET
            changed_at_utc = excluded.changed_at_utc,
            startup_item_id = excluded.startup_item_id,
            startup_item_name = excluded.startup_item_name,
            source_kind = excluded.source_kind,
            previous_state = excluded.previous_state,
            new_state = excluded.new_state,
            note = excluded.note,
            payload_json = excluded.payload_json
        "#,
        params![
            baseline.id,
            changed_at_utc,
            baseline.startup_item_id,
            baseline.startup_item_name,
            source_kind,
            previous_state,
            new_state,
            baseline.note,
            payload_json,
        ],
    )?;

    Ok(())
}

pub(crate) fn get_change_baseline_on_conn(
    conn: &Connection,
    id: &str,
) -> Result<Option<ChangeBaseline>, StorageError> {
    let json: Option<String> = conn
        .query_row(
            "SELECT payload_json FROM change_baselines WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()?;

    json.map(|raw| serde_json::from_str(&raw).map_err(StorageError::from))
        .transpose()
}

pub(crate) fn stats_on_conn(conn: &Connection) -> Result<HistoryStats, StorageError> {
    let (boot_count_i64, oldest_raw, newest_raw): (i64, Option<String>, Option<String>) = conn
        .query_row(
            "SELECT COUNT(*), MIN(boot_start_utc), MAX(boot_start_utc) FROM boots",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;

    let snapshot_count_i64: i64 =
        conn.query_row("SELECT COUNT(*) FROM startup_snapshots", [], |row| {
            row.get(0)
        })?;

    let baseline_count_i64: i64 =
        conn.query_row("SELECT COUNT(*) FROM change_baselines", [], |row| {
            row.get(0)
        })?;

    Ok(HistoryStats {
        boot_count: u64::try_from(boot_count_i64).unwrap_or(0),
        oldest_boot_utc: oldest_raw.as_deref().map(parse_utc).transpose()?,
        newest_boot_utc: newest_raw.as_deref().map(parse_utc).transpose()?,
        snapshot_count: u64::try_from(snapshot_count_i64).unwrap_or(0),
        baseline_count: u64::try_from(baseline_count_i64).unwrap_or(0),
    })
}
