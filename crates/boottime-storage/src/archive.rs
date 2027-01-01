//! Transactional telemetry batch ingestion, lossless versioned History Archive export,
//! dry-run import planning, and conflict-aware atomic import.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use boottime_core::{
    BootRecord, ChangeBaseline, SlowdownItem, StartupAttribution, StartupInventory,
};
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::error::StorageError;
use crate::store::{
    delete_attribution_on_conn, get_attribution_on_conn, get_boot_on_conn,
    get_change_baseline_on_conn, get_slowdowns_on_conn, insert_startup_snapshot_on_conn,
    record_change_baseline_on_conn, replace_slowdowns_on_conn, stats_on_conn,
    upsert_attribution_on_conn, upsert_boot_on_conn, HistoryStats, HistoryStore,
};

/// Latest portable [`HistoryArchive`] schema version emitted by [`HistoryStore::export_archive`].
pub const LATEST_ARCHIVE_FORMAT_VERSION: u32 = 1;

/// One finalized [`BootRecord`] bundled with its optional [`SlowdownItem`]s and Run-Key
/// [`StartupAttribution`] for single-transaction archival ingestion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootTelemetryEntry {
    pub boot: BootRecord,
    /// `Some(items)` atomically replaces stored slowdowns for `boot.boot_id`; `None` preserves
    /// previously archived slowdowns.
    pub slowdowns: Option<Vec<SlowdownItem>>,
    /// `Some(attr)` upserts startup attribution for `boot.boot_id`; `None` preserves any existing
    /// attribution row.
    pub attribution: Option<StartupAttribution>,
}

/// Summary returned by [`HistoryStore::ingest_telemetry_batch`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BatchIngestReport {
    pub boots_upserted: usize,
    pub slowdowns_written: usize,
    pub attributions_upserted: usize,
}

/// Versioned, portable History Archive of BootTime's local diagnostic history.
///
/// Excludes machine-local runtime state (`app_preferences`). Version 1 is a strict superset of
/// unversioned exports produced by BootTime `<= v3.8.0` (`format_version == 0`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryArchive {
    /// Archive schema version (`1` for current exports; `0` when parsed from unversioned
    /// `<= v3.8.0` exports).
    #[serde(default)]
    pub format_version: u32,
    pub exported_at_utc: DateTime<Utc>,
    #[serde(default)]
    pub stats: HistoryStats,
    #[serde(default)]
    pub boots: Vec<BootRecord>,
    #[serde(default)]
    pub slowdowns_by_boot: BTreeMap<String, Vec<SlowdownItem>>,
    /// Present (`Some`) in `format_version >= 1` archives; absent (`None`) in legacy v0 exports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attributions_by_boot: Option<BTreeMap<String, StartupAttribution>>,
    #[serde(default)]
    pub baselines: Vec<ChangeBaseline>,
    /// Full chronological list of archived Startup Item snapshots (`format_version >= 1`).
    #[serde(default)]
    pub startup_snapshots: Vec<StartupInventory>,
    /// Convenience mirror of the newest snapshot kept for backward compatibility with v0 consumers.
    #[serde(default)]
    pub latest_startup_snapshot: Option<StartupInventory>,
}

impl HistoryArchive {
    /// Parses and validates a JSON-encoded [`HistoryArchive`] (accepting v1 and legacy v0).
    pub fn from_json_str(raw: &str) -> Result<Self, StorageError> {
        let archive: Self = serde_json::from_str(raw)?;
        archive.validate()?;
        Ok(archive)
    }

    /// Serializes this archive as pretty-printed JSON.
    pub fn to_json_pretty(&self) -> Result<String, StorageError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Validates archive schema version and internal referential integrity.
    pub fn validate(&self) -> Result<(), StorageError> {
        if self.format_version > LATEST_ARCHIVE_FORMAT_VERSION {
            return Err(StorageError::UnsupportedArchiveVersion {
                found: self.format_version,
                max_supported: LATEST_ARCHIVE_FORMAT_VERSION,
            });
        }

        let mut boot_ids = HashSet::with_capacity(self.boots.len());
        for boot in &self.boots {
            if boot.boot_id.trim().is_empty() {
                return Err(StorageError::InvalidArchive(
                    "boot record has empty boot_id".to_string(),
                ));
            }
            if !boot_ids.insert(boot.boot_id.as_str()) {
                return Err(StorageError::InvalidArchive(format!(
                    "duplicate boot_id `{}` in archive",
                    boot.boot_id
                )));
            }
        }

        for boot_id in self.slowdowns_by_boot.keys() {
            if !boot_ids.contains(boot_id.as_str()) {
                return Err(StorageError::InvalidArchive(format!(
                    "orphan slowdown entry references missing boot_id `{boot_id}`"
                )));
            }
        }

        if let Some(attributions) = &self.attributions_by_boot {
            for boot_id in attributions.keys() {
                if !boot_ids.contains(boot_id.as_str()) {
                    return Err(StorageError::InvalidArchive(format!(
                        "orphan attribution entry references missing boot_id `{boot_id}`"
                    )));
                }
            }
        }

        let mut baseline_ids = HashSet::with_capacity(self.baselines.len());
        for baseline in &self.baselines {
            if baseline.id.trim().is_empty() {
                return Err(StorageError::InvalidArchive(
                    "change baseline has empty id".to_string(),
                ));
            }
            if !baseline_ids.insert(baseline.id.as_str()) {
                return Err(StorageError::InvalidArchive(format!(
                    "duplicate change baseline id `{}` in archive",
                    baseline.id
                )));
            }
        }

        let mut seen_snapshots: BTreeMap<SnapshotConflictKey, &StartupInventory> = BTreeMap::new();
        for snap in self
            .startup_snapshots
            .iter()
            .chain(self.latest_startup_snapshot.iter())
        {
            let key = SnapshotConflictKey::from_inventory(snap);
            if let Some(prev) = seen_snapshots.get(&key) {
                if *prev != snap {
                    return Err(StorageError::InvalidArchive(format!(
                        "conflicting duplicate startup snapshot at {} (include_advanced={})",
                        key.scanned_at_utc, key.include_advanced
                    )));
                }
            } else {
                seen_snapshots.insert(key, snap);
            }
        }

        Ok(())
    }

    /// Returns deduplicated snapshots from `startup_snapshots` plus any legacy
    /// `latest_startup_snapshot` not already present.
    pub fn effective_snapshots(&self) -> Vec<&StartupInventory> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for snap in self
            .startup_snapshots
            .iter()
            .chain(self.latest_startup_snapshot.iter())
        {
            let key = SnapshotConflictKey::from_inventory(snap);
            if seen.insert(key) {
                out.push(snap);
            }
        }
        out
    }
}

/// Strategy selected when imported records collide with differing local records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    /// Keep existing local records on conflict and only insert new non-conflicting records.
    KeepLocal,
    /// Overwrite conflicting local records with the imported archive's records.
    OverwriteWithImported,
}

/// Natural deduplication key for an archived Startup Item snapshot.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SnapshotConflictKey {
    pub scanned_at_utc: DateTime<Utc>,
    pub include_advanced: bool,
}

impl SnapshotConflictKey {
    pub fn from_inventory(inventory: &StartupInventory) -> Self {
        Self {
            scanned_at_utc: inventory.scanned_at_utc,
            include_advanced: inventory.include_advanced,
        }
    }
}

/// Read-only dry-run summary produced by [`HistoryStore::plan_import`] before writing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportPlan {
    pub archive_format_version: u32,
    pub new_boots: usize,
    pub identical_boots: usize,
    pub conflicting_boot_ids: Vec<String>,
    pub new_baselines: usize,
    pub identical_baselines: usize,
    pub conflicting_baseline_ids: Vec<String>,
    pub new_snapshots: usize,
    pub identical_snapshots: usize,
    pub conflicting_snapshots: Vec<SnapshotConflictKey>,
}

impl ImportPlan {
    pub fn total_new(&self) -> usize {
        self.new_boots + self.new_baselines + self.new_snapshots
    }

    pub fn total_identical(&self) -> usize {
        self.identical_boots + self.identical_baselines + self.identical_snapshots
    }

    pub fn total_conflicts(&self) -> usize {
        self.conflicting_boot_ids.len()
            + self.conflicting_baseline_ids.len()
            + self.conflicting_snapshots.len()
    }

    pub fn has_conflicts(&self) -> bool {
        self.total_conflicts() > 0
    }
}

/// Summary of records written or skipped by [`HistoryStore::apply_import`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReport {
    pub policy: ConflictPolicy,
    pub boots_inserted: usize,
    pub boots_overwritten: usize,
    pub boots_skipped: usize,
    pub baselines_inserted: usize,
    pub baselines_overwritten: usize,
    pub baselines_skipped: usize,
    pub snapshots_inserted: usize,
    pub snapshots_overwritten: usize,
    pub snapshots_skipped: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecordDisposition {
    New,
    Identical,
    Conflict,
}

struct LocalSnapshotBucket {
    row_ids: Vec<i64>,
    newest: StartupInventory,
}

impl HistoryStore {
    /// Atomically persists a batch of Boot Records, Slowdown Items, and Run-Key startup
    /// attributions inside a single SQLite `IMMEDIATE` transaction.
    ///
    /// Preserves previously resolved `BootType` and `BootDegradationInfo` metadata on live re-sync.
    pub fn ingest_telemetry_batch(
        &self,
        entries: &[BootTelemetryEntry],
    ) -> Result<BatchIngestReport, StorageError> {
        let mut report = BatchIngestReport::default();
        if entries.is_empty() {
            return Ok(report);
        }

        let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
        for entry in entries {
            upsert_boot_on_conn(&tx, &entry.boot, true)?;
            report.boots_upserted += 1;

            if let Some(slowdowns) = &entry.slowdowns {
                replace_slowdowns_on_conn(&tx, &entry.boot.boot_id, slowdowns)?;
                report.slowdowns_written += slowdowns.len();
            }

            if let Some(attribution) = &entry.attribution {
                upsert_attribution_on_conn(&tx, &entry.boot.boot_id, attribution)?;
                report.attributions_upserted += 1;
            }
        }
        tx.commit()?;
        Ok(report)
    }

    /// Exports the entire local diagnostic history as a lossless versioned [`HistoryArchive`]
    /// from a single consistent SQLite read snapshot (excluding machine-local `app_preferences`).
    pub fn export_archive(&self) -> Result<HistoryArchive, StorageError> {
        let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Deferred)?;
        let stats = stats_on_conn(&tx)?;
        let boots = list_all_boots_on_conn(&tx)?;
        let slowdowns_by_boot = list_all_slowdowns_by_boot_on_conn(&tx)?;
        let attributions_by_boot = list_all_attributions_by_boot_on_conn(&tx)?;
        let baselines = list_all_baselines_on_conn(&tx)?;
        let startup_snapshots = list_all_startup_snapshots_on_conn(&tx)?;
        tx.finish()?;

        let latest_startup_snapshot = startup_snapshots.first().cloned();
        Ok(HistoryArchive {
            format_version: LATEST_ARCHIVE_FORMAT_VERSION,
            exported_at_utc: Utc::now(),
            stats,
            boots,
            slowdowns_by_boot,
            attributions_by_boot: Some(attributions_by_boot),
            baselines,
            startup_snapshots,
            latest_startup_snapshot,
        })
    }

    /// Validates `archive` and computes a read-only dry-run [`ImportPlan`] comparing it against
    /// existing local records without modifying the database.
    pub fn plan_import(&self, archive: &HistoryArchive) -> Result<ImportPlan, StorageError> {
        archive.validate()?;

        let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Deferred)?;
        let local_snapshots = load_local_snapshots_by_key(&tx)?;

        let mut plan = ImportPlan {
            archive_format_version: archive.format_version,
            new_boots: 0,
            identical_boots: 0,
            conflicting_boot_ids: Vec::new(),
            new_baselines: 0,
            identical_baselines: 0,
            conflicting_baseline_ids: Vec::new(),
            new_snapshots: 0,
            identical_snapshots: 0,
            conflicting_snapshots: Vec::new(),
        };

        for boot in &archive.boots {
            match classify_boot(&tx, boot, archive)? {
                RecordDisposition::New => plan.new_boots += 1,
                RecordDisposition::Identical => plan.identical_boots += 1,
                RecordDisposition::Conflict => {
                    plan.conflicting_boot_ids.push(boot.boot_id.clone());
                }
            }
        }

        for baseline in &archive.baselines {
            match classify_baseline(&tx, baseline)? {
                RecordDisposition::New => plan.new_baselines += 1,
                RecordDisposition::Identical => plan.identical_baselines += 1,
                RecordDisposition::Conflict => {
                    plan.conflicting_baseline_ids.push(baseline.id.clone());
                }
            }
        }

        for snap in archive.effective_snapshots() {
            let key = SnapshotConflictKey::from_inventory(snap);
            match classify_snapshot(local_snapshots.get(&key), snap) {
                RecordDisposition::New => plan.new_snapshots += 1,
                RecordDisposition::Identical => plan.identical_snapshots += 1,
                RecordDisposition::Conflict => plan.conflicting_snapshots.push(key),
            }
        }

        tx.finish()?;
        Ok(plan)
    }

    /// Validates and atomically imports `archive` inside a single SQLite `IMMEDIATE` transaction
    /// using `policy` whenever an imported record collides with a differing local record.
    pub fn apply_import(
        &self,
        archive: &HistoryArchive,
        policy: ConflictPolicy,
    ) -> Result<ImportReport, StorageError> {
        archive.validate()?;

        let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
        let local_snapshots = load_local_snapshots_by_key(&tx)?;

        let mut report = ImportReport {
            policy,
            boots_inserted: 0,
            boots_overwritten: 0,
            boots_skipped: 0,
            baselines_inserted: 0,
            baselines_overwritten: 0,
            baselines_skipped: 0,
            snapshots_inserted: 0,
            snapshots_overwritten: 0,
            snapshots_skipped: 0,
        };

        for boot in &archive.boots {
            let imported_slowdowns = archive
                .slowdowns_by_boot
                .get(&boot.boot_id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);

            match classify_boot(&tx, boot, archive)? {
                RecordDisposition::New => {
                    upsert_boot_on_conn(&tx, boot, false)?;
                    if !imported_slowdowns.is_empty() {
                        replace_slowdowns_on_conn(&tx, &boot.boot_id, imported_slowdowns)?;
                    }
                    if let Some(attr_map) = &archive.attributions_by_boot {
                        if let Some(attr) = attr_map.get(&boot.boot_id) {
                            upsert_attribution_on_conn(&tx, &boot.boot_id, attr)?;
                        }
                    }
                    report.boots_inserted += 1;
                }
                RecordDisposition::Identical => {
                    report.boots_skipped += 1;
                }
                RecordDisposition::Conflict => match policy {
                    ConflictPolicy::KeepLocal => {
                        report.boots_skipped += 1;
                    }
                    ConflictPolicy::OverwriteWithImported => {
                        upsert_boot_on_conn(&tx, boot, false)?;
                        replace_slowdowns_on_conn(&tx, &boot.boot_id, imported_slowdowns)?;
                        if let Some(attr_map) = &archive.attributions_by_boot {
                            match attr_map.get(&boot.boot_id) {
                                Some(attr) => {
                                    upsert_attribution_on_conn(&tx, &boot.boot_id, attr)?;
                                }
                                None => {
                                    delete_attribution_on_conn(&tx, &boot.boot_id)?;
                                }
                            }
                        }
                        report.boots_overwritten += 1;
                    }
                },
            }
        }

        for baseline in &archive.baselines {
            match classify_baseline(&tx, baseline)? {
                RecordDisposition::New => {
                    record_change_baseline_on_conn(&tx, baseline)?;
                    report.baselines_inserted += 1;
                }
                RecordDisposition::Identical => {
                    report.baselines_skipped += 1;
                }
                RecordDisposition::Conflict => match policy {
                    ConflictPolicy::KeepLocal => {
                        report.baselines_skipped += 1;
                    }
                    ConflictPolicy::OverwriteWithImported => {
                        record_change_baseline_on_conn(&tx, baseline)?;
                        report.baselines_overwritten += 1;
                    }
                },
            }
        }

        for snap in archive.effective_snapshots() {
            let key = SnapshotConflictKey::from_inventory(snap);
            let existing = local_snapshots.get(&key);
            match classify_snapshot(existing, snap) {
                RecordDisposition::New => {
                    insert_startup_snapshot_on_conn(&tx, snap)?;
                    report.snapshots_inserted += 1;
                }
                RecordDisposition::Identical => {
                    report.snapshots_skipped += 1;
                }
                RecordDisposition::Conflict => match policy {
                    ConflictPolicy::KeepLocal => {
                        report.snapshots_skipped += 1;
                    }
                    ConflictPolicy::OverwriteWithImported => {
                        if let Some(bucket) = existing {
                            for row_id in &bucket.row_ids {
                                tx.execute(
                                    "DELETE FROM startup_snapshots WHERE id = ?1",
                                    params![row_id],
                                )?;
                            }
                        }
                        insert_startup_snapshot_on_conn(&tx, snap)?;
                        report.snapshots_overwritten += 1;
                    }
                },
            }
        }

        tx.commit()?;
        Ok(report)
    }
}

fn classify_boot(
    conn: &Connection,
    imported_boot: &BootRecord,
    archive: &HistoryArchive,
) -> Result<RecordDisposition, StorageError> {
    let Some(local_boot) = get_boot_on_conn(conn, &imported_boot.boot_id)? else {
        return Ok(RecordDisposition::New);
    };

    if local_boot != *imported_boot {
        return Ok(RecordDisposition::Conflict);
    }

    let local_slowdowns = sorted_slowdowns(&get_slowdowns_on_conn(conn, &imported_boot.boot_id)?);
    let imported_slowdowns = archive
        .slowdowns_by_boot
        .get(&imported_boot.boot_id)
        .map(|items| sorted_slowdowns(items))
        .unwrap_or_default();
    if local_slowdowns != imported_slowdowns {
        return Ok(RecordDisposition::Conflict);
    }

    if let Some(attr_map) = &archive.attributions_by_boot {
        let local_attr = get_attribution_on_conn(conn, &imported_boot.boot_id)?;
        let imported_attr = attr_map.get(&imported_boot.boot_id);
        if local_attr.as_ref() != imported_attr {
            return Ok(RecordDisposition::Conflict);
        }
    }

    Ok(RecordDisposition::Identical)
}

fn classify_baseline(
    conn: &Connection,
    imported_baseline: &ChangeBaseline,
) -> Result<RecordDisposition, StorageError> {
    match get_change_baseline_on_conn(conn, &imported_baseline.id)? {
        None => Ok(RecordDisposition::New),
        Some(local) if local == *imported_baseline => Ok(RecordDisposition::Identical),
        Some(_) => Ok(RecordDisposition::Conflict),
    }
}

fn classify_snapshot(
    existing: Option<&LocalSnapshotBucket>,
    imported: &StartupInventory,
) -> RecordDisposition {
    match existing {
        None => RecordDisposition::New,
        Some(bucket) if bucket.newest == *imported => RecordDisposition::Identical,
        Some(_) => RecordDisposition::Conflict,
    }
}

fn sorted_slowdowns(items: &[SlowdownItem]) -> Vec<SlowdownItem> {
    let mut sorted = items.to_vec();
    sorted.sort_by(|a, b| {
        b.degradation_ms
            .cmp(&a.degradation_ms)
            .then_with(|| b.total_ms.cmp(&a.total_ms))
            .then_with(|| a.event_id.cmp(&b.event_id))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.display_name.cmp(&b.display_name))
            .then_with(|| a.boot_start_raw.cmp(&b.boot_start_raw))
    });
    sorted
}

fn list_all_boots_on_conn(conn: &Connection) -> Result<Vec<BootRecord>, StorageError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT payload_json
        FROM boots
        ORDER BY boot_start_utc DESC, boot_id DESC
        "#,
    )?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut boots = Vec::new();
    for row in rows {
        let json = row?;
        boots.push(serde_json::from_str(&json)?);
    }
    Ok(boots)
}

fn list_all_slowdowns_by_boot_on_conn(
    conn: &Connection,
) -> Result<BTreeMap<String, Vec<SlowdownItem>>, StorageError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT boot_id, payload_json
        FROM slowdowns
        ORDER BY boot_id ASC, degradation_ms DESC, total_ms DESC, id ASC
        "#,
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut map: BTreeMap<String, Vec<SlowdownItem>> = BTreeMap::new();
    for row in rows {
        let (boot_id, json) = row?;
        let item: SlowdownItem = serde_json::from_str(&json)?;
        map.entry(boot_id).or_default().push(item);
    }
    Ok(map)
}

fn list_all_attributions_by_boot_on_conn(
    conn: &Connection,
) -> Result<BTreeMap<String, StartupAttribution>, StorageError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT boot_id, payload_json
        FROM attributions
        ORDER BY boot_id ASC
        "#,
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut map = BTreeMap::new();
    for row in rows {
        let (boot_id, json) = row?;
        let attr: StartupAttribution = serde_json::from_str(&json)?;
        map.insert(boot_id, attr);
    }
    Ok(map)
}

fn list_all_baselines_on_conn(conn: &Connection) -> Result<Vec<ChangeBaseline>, StorageError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT payload_json
        FROM change_baselines
        ORDER BY changed_at_utc DESC, id DESC
        "#,
    )?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut baselines = Vec::new();
    for row in rows {
        let json = row?;
        baselines.push(serde_json::from_str(&json)?);
    }
    Ok(baselines)
}

fn list_all_startup_snapshots_on_conn(
    conn: &Connection,
) -> Result<Vec<StartupInventory>, StorageError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT payload_json
        FROM startup_snapshots
        ORDER BY scanned_at_utc DESC, id DESC
        "#,
    )?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut snapshots = Vec::new();
    for row in rows {
        let json = row?;
        snapshots.push(serde_json::from_str(&json)?);
    }
    Ok(snapshots)
}

fn load_local_snapshots_by_key(
    conn: &Connection,
) -> Result<BTreeMap<SnapshotConflictKey, LocalSnapshotBucket>, StorageError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT id, payload_json
        FROM startup_snapshots
        ORDER BY scanned_at_utc DESC, id DESC
        "#,
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    })?;

    let mut buckets: BTreeMap<SnapshotConflictKey, LocalSnapshotBucket> = BTreeMap::new();
    for row in rows {
        let (row_id, json) = row?;
        let inv: StartupInventory = serde_json::from_str(&json)?;
        let key = SnapshotConflictKey::from_inventory(&inv);
        match buckets.get_mut(&key) {
            Some(bucket) => bucket.row_ids.push(row_id),
            None => {
                buckets.insert(
                    key,
                    LocalSnapshotBucket {
                        row_ids: vec![row_id],
                        newest: inv,
                    },
                );
            }
        }
    }
    Ok(buckets)
}
