//! Unified application orchestration module for BootTime GUI, CLI, MCP, and post-boot runners.
//!
//! Composes [`boottime_core`] and [`boottime_storage`] behind [`BootTimeApp`], hiding SQLite
//! mutex lifetime management, parallel live dashboard collection, multi-boot Startup Item
//! correlation, monotonic Change Baseline recording, Boot Comparison, Slowdown Item ranking,
//! background settings, export, and update orchestration behind one deep interface.

pub mod background;
pub mod error;
pub mod export;
pub mod sync;
pub mod types;
pub mod update;

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use boottime_core::{
    build_phase_waterfall, compare_baseline_window, compare_boots as core_compare_boots,
    diff_startup_inventories, rank_slowdowns, AclManager, AclState, AclStatus, AppIntegrationHost,
    BootComparison, BootRecord, BootTelemetryHost, ChangeBaseline, ControlCapability, InMemoryHost,
    ReadStatus, ShellCoreSnapshot, SlowdownRankingEntry, StartupInventory, StartupInventoryHost,
    UpdateHost,
};
use boottime_storage::HistoryStore;
use chrono::{Duration, Utc};
use serde_json::json;

pub use background::{resolve_preferred_locale, should_auto_elevate};
pub use boottime_storage::{
    ConflictPolicy, HistoryArchive, ImportPlan, ImportReport, SnapshotConflictKey,
    LATEST_ARCHIVE_FORMAT_VERSION,
};
pub use error::AppError;
pub use export::{export_logs_to_dir, MAX_HISTORY_IMPORT_BYTES};
pub use sync::is_current_boot_pending;
pub use types::{
    AppPaths, BootDetailData, BootOverviewData, DashboardSnapshot, ExportHistoryResult,
    ExportLogResult, LoadProgress, McpConfig, PostRunConfig, PostRunMode, SyncPolicy, SyncReport,
    ToggleStartupResult, MCP_READ_ONLY_TOOLS,
};
pub use update::resolve_update_target;

use crate::sync::{
    compute_dashboard_ranking_from_store, correlate_inventory_with_recent_boots,
    fetch_telemetry_bundle, persist_telemetry_bundle, TelemetryBundle,
    DEFAULT_STARTUP_CORRELATION_BOOTS,
};

const DEFAULT_OVERVIEW_SYNC_BOOTS: usize = 10;
const DEFAULT_LIST_BOOTS_LIMIT: usize = 20;
const DEFAULT_COMPARE_SYNC_BOOTS: usize = 100;
const DEFAULT_SLOWDOWN_LIMIT_BOOTS: usize = 10;
const DEFAULT_SLOWDOWN_TOP: usize = 15;
const DEFAULT_HISTORY_LIMIT: usize = 50;
const DEFAULT_DASHBOARD_BOOTS_LIMIT: usize = 50;
const DEFAULT_DASHBOARD_BASELINES_LIMIT: usize = 50;
const MAX_LIMIT: usize = 1000;
const MAX_TOP: usize = 200;
const MAX_WINDOW: usize = 100;

/// Combined host seam satisfied by both `WindowsHost` (production) and `InMemoryHost` (tests).
pub trait BootTimeHost:
    BootTelemetryHost + StartupInventoryHost + AclManager + AppIntegrationHost + UpdateHost + Sync
{
}

impl<T> BootTimeHost for T where
    T: BootTelemetryHost
        + StartupInventoryHost
        + AclManager
        + AppIntegrationHost
        + UpdateHost
        + Sync
{
}

/// Deep application module unifying BootTime's GUI, CLI, MCP, and post-boot orchestration.
pub struct BootTimeApp<H: BootTimeHost> {
    pub(crate) host: H,
    pub(crate) store: Mutex<HistoryStore>,
    pub(crate) paths: AppPaths,
}

impl<H: BootTimeHost> BootTimeApp<H> {
    /// Creates a new application instance owning the host adapter and local SQLite archive.
    pub fn new(host: H, store: HistoryStore, paths: AppPaths) -> Self {
        Self {
            host,
            store: Mutex::new(store),
            paths,
        }
    }

    pub fn host(&self) -> &H {
        &self.host
    }

    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    pub(crate) fn lock_store(&self) -> Result<MutexGuard<'_, HistoryStore>, AppError> {
        self.store
            .lock()
            .map_err(|_| AppError::Internal("history store lock poisoned".to_string()))
    }

    /// Incrementally archives recent Boot Records, Slowdown Items, and Shell-Core attribution
    /// into SQLite without holding the database lock during OS telemetry reads.
    pub fn sync_telemetry(&self, max_boots: usize) -> Result<SyncReport, AppError> {
        let bundle = fetch_telemetry_bundle(&self.host, max_boots);
        let store = self.lock_store()?;
        persist_telemetry_bundle(bundle, &store)
    }

    /// Returns an instant pure-SQLite dashboard snapshot (zero OS subprocesses).
    pub fn get_cached_dashboard(&self) -> Result<DashboardSnapshot, AppError> {
        let store = self.lock_store()?;
        let boots = store.list_boots(DEFAULT_DASHBOARD_BOOTS_LIMIT)?;
        let baselines = store.list_change_baselines(DEFAULT_DASHBOARD_BASELINES_LIMIT)?;
        let stats = store.stats()?;
        let mut inventory = store
            .get_cached_startup_inventory()?
            .or_else(|| store.latest_startup_snapshot().ok().flatten());
        if let Some(inv) = inventory.as_mut() {
            correlate_inventory_with_recent_boots(inv, &store, &boots);
        }
        let acl = store.get_cached_acl_status()?;
        let latest_boot = boots.first().cloned();
        let firmware_ms = latest_boot.as_ref().and_then(|b| b.firmware_ms);
        let startup_items = inventory
            .as_ref()
            .map(|inv| inv.items.as_slice())
            .unwrap_or(&[]);
        let ranking = compute_dashboard_ranking_from_store(&store, &boots, startup_items)?;
        let has_cached_data = stats.boot_count > 0 || inventory.is_some();

        Ok(DashboardSnapshot {
            from_cache: true,
            has_cached_data,
            overview: BootOverviewData {
                current_boot: None,
                firmware_ms,
                pending_current_boot: false,
                boot_read_status: ReadStatus::Ok,
                boot_read_error: None,
                acl,
                acl_error: None,
                stats,
                latest_boot,
                db_path: self.paths.db_path.clone(),
                log_path: boottime_storage::default_log_path()
                    .to_string_lossy()
                    .into_owned(),
            },
            boots,
            ranking,
            baselines,
            inventory,
        })
    }

    /// Collects live telemetry, ACL status, and full Startup Item inventory in parallel outside
    /// the SQLite lock, persists the batch without polluting `startup_snapshots`, and returns the
    /// refreshed dashboard snapshot while emitting progress updates.
    pub fn refresh_live_dashboard(
        &self,
        on_progress: &mut dyn FnMut(LoadProgress),
    ) -> Result<DashboardSnapshot, AppError> {
        on_progress(LoadProgress {
            stage: "opening_db".to_string(),
            percent: 12,
        });

        let (bundle, acl_result, mut inventory) = std::thread::scope(|scope| {
            let startup_handle = scope.spawn(|| self.host.scan_startup_sources(true).ok());

            on_progress(LoadProgress {
                stage: "checking_access".to_string(),
                percent: 25,
            });
            let acl_result = self.host.check_acl_status();
            let current_boot = self.host.current_boot_info().ok();

            on_progress(LoadProgress {
                stage: "reading_telemetry".to_string(),
                percent: 45,
            });
            let boot_read = self.host.read_boot_events(DEFAULT_DASHBOARD_BOOTS_LIMIT);
            let mut boots = boot_read.items;
            boots.sort_by_key(|b| std::cmp::Reverse(b.boot_start_utc));

            let (slowdown_status, slowdowns, shell_snapshot) =
                if let Some(oldest_start) = boots.iter().map(|b| b.boot_start_utc).min() {
                    let slowdown_read = self.host.read_slowdown_events(oldest_start);
                    let shell_snapshot = self.host.read_shell_core_snapshot(oldest_start);
                    (slowdown_read.status, slowdown_read.items, shell_snapshot)
                } else {
                    (
                        ReadStatus::Empty,
                        Vec::new(),
                        ShellCoreSnapshot::ok(None, Vec::new(), Vec::new()),
                    )
                };

            on_progress(LoadProgress {
                stage: "scanning_startup".to_string(),
                percent: 75,
            });
            let inventory = startup_handle.join().ok().flatten();

            let bundle = TelemetryBundle {
                current_boot,
                boot_read_status: boot_read.status,
                boot_error: boot_read.error_message,
                boots,
                slowdown_status,
                slowdowns,
                shell_snapshot,
            };
            (bundle, acl_result, inventory)
        });

        on_progress(LoadProgress {
            stage: "correlating".to_string(),
            percent: 90,
        });

        let (acl_opt, acl_err, acl_for_cache) = match acl_result {
            Ok(status) => (Some(status.clone()), None, status),
            Err(err) => {
                let msg = err.to_string();
                let fallback = AclStatus {
                    state: AclState::Unknown,
                    backup_exists: false,
                    message: Some(msg.clone()),
                };
                (None, Some(msg), fallback)
            }
        };

        let snapshot = {
            let store = self.lock_store()?;
            let sync_report = persist_telemetry_bundle(bundle, &store)?;
            let _ = store.set_cached_acl_status(&acl_for_cache);

            let stored_boots = store.list_boots(DEFAULT_DASHBOARD_BOOTS_LIMIT)?;
            let latest_boot = stored_boots.first().cloned();
            if let Some(inv) = inventory.as_mut() {
                correlate_inventory_with_recent_boots(inv, &store, &stored_boots);
                let _ = store.set_cached_startup_inventory(inv);
            }

            let baselines = store.list_change_baselines(DEFAULT_DASHBOARD_BASELINES_LIMIT)?;
            let stats = store.stats()?;
            let startup_items = inventory
                .as_ref()
                .map(|inv| inv.items.as_slice())
                .unwrap_or(&[]);
            let ranking =
                compute_dashboard_ranking_from_store(&store, &stored_boots, startup_items)?;
            let firmware_ms = sync_report
                .current_boot
                .as_ref()
                .and_then(|c| c.firmware_ms)
                .or_else(|| latest_boot.as_ref().and_then(|b| b.firmware_ms));

            DashboardSnapshot {
                from_cache: false,
                has_cached_data: true,
                overview: BootOverviewData {
                    current_boot: sync_report.current_boot,
                    firmware_ms,
                    pending_current_boot: sync_report.current_boot_pending,
                    boot_read_status: sync_report.boot_read_status,
                    boot_read_error: sync_report.boot_error,
                    acl: acl_opt,
                    acl_error: acl_err,
                    stats,
                    latest_boot,
                    db_path: self.paths.db_path.clone(),
                    log_path: boottime_storage::default_log_path()
                        .to_string_lossy()
                        .into_owned(),
                },
                boots: stored_boots,
                ranking,
                baselines,
                inventory,
            }
        };

        on_progress(LoadProgress {
            stage: "ready".to_string(),
            percent: 100,
        });

        Ok(snapshot)
    }

    /// Returns the boot overview after syncing recent telemetry.
    pub fn get_boot_overview(&self) -> Result<BootOverviewData, AppError> {
        let sync_report = self.sync_telemetry(DEFAULT_OVERVIEW_SYNC_BOOTS)?;
        let (acl, acl_error) = match self.host.check_acl_status() {
            Ok(status) => (Some(status), None),
            Err(err) => (None, Some(err.to_string())),
        };
        let (latest_boot, stats) = {
            let store = self.lock_store()?;
            let latest = store.list_boots(1)?.into_iter().next();
            let stats = store.stats()?;
            (latest, stats)
        };
        let firmware_ms = sync_report
            .current_boot
            .as_ref()
            .and_then(|c| c.firmware_ms)
            .or_else(|| latest_boot.as_ref().and_then(|b| b.firmware_ms));

        Ok(BootOverviewData {
            current_boot: sync_report.current_boot,
            firmware_ms,
            pending_current_boot: sync_report.current_boot_pending,
            boot_read_status: sync_report.boot_read_status,
            boot_read_error: sync_report.boot_error,
            acl,
            acl_error,
            stats,
            latest_boot,
            db_path: self.paths.db_path.clone(),
            log_path: boottime_storage::default_log_path()
                .to_string_lossy()
                .into_owned(),
        })
    }

    /// Syncs and lists up to `limit` recent Boot Records along with the [`SyncReport`].
    pub fn list_boots_with_sync(
        &self,
        limit: Option<usize>,
    ) -> Result<(SyncReport, Vec<BootRecord>), AppError> {
        let limit = limit
            .unwrap_or(DEFAULT_LIST_BOOTS_LIMIT)
            .clamp(1, MAX_LIMIT);
        let report = self.sync_telemetry(limit)?;
        let boots = {
            let store = self.lock_store()?;
            store.list_boots(limit)?
        };
        Ok((report, boots))
    }

    /// Lists up to `limit` recent Boot Records respecting [`SyncPolicy`].
    pub fn list_boots(
        &self,
        limit: Option<usize>,
        sync: SyncPolicy,
    ) -> Result<Vec<BootRecord>, AppError> {
        let limit = limit
            .unwrap_or(DEFAULT_LIST_BOOTS_LIMIT)
            .clamp(1, MAX_LIMIT);
        match sync {
            SyncPolicy::SyncBeforeRead => Ok(self.list_boots_with_sync(Some(limit))?.1),
            SyncPolicy::CacheFirst => {
                let cached = {
                    let store = self.lock_store()?;
                    store.list_boots(limit)?
                };
                if cached.is_empty() {
                    Ok(self.list_boots_with_sync(Some(limit))?.1)
                } else {
                    Ok(cached)
                }
            }
        }
    }

    /// Returns detailed Boot Phase waterfall, Slowdown Items, and Shell-Core attribution for a
    /// specific Boot Record (or the latest one when `boot_id` is `None`).
    pub fn get_boot_detail(
        &self,
        boot_id: Option<&str>,
        sync: SyncPolicy,
    ) -> Result<BootDetailData, AppError> {
        let trimmed_id = boot_id.map(str::trim).filter(|s| !s.is_empty());
        let needs_sync = match sync {
            SyncPolicy::SyncBeforeRead => true,
            SyncPolicy::CacheFirst => {
                let store = self.lock_store()?;
                match trimmed_id {
                    Some(id) => store.get_boot(id)?.is_none(),
                    None => store.list_boots(1)?.is_empty(),
                }
            }
        };
        if needs_sync {
            let _ = self.sync_telemetry(DEFAULT_OVERVIEW_SYNC_BOOTS)?;
        }

        let store = self.lock_store()?;
        let boot = match trimmed_id {
            Some(id) => store
                .get_boot(id)?
                .ok_or_else(|| AppError::NotFound(format!("boot `{id}`")))?,
            None => store
                .list_boots(1)?
                .into_iter()
                .next()
                .ok_or_else(|| AppError::NotFound("no boot records available".to_string()))?,
        };
        let phases = build_phase_waterfall(&boot);
        let slowdowns = store.get_slowdowns(&boot.boot_id)?;
        let attribution = store.get_attribution(&boot.boot_id)?;

        Ok(BootDetailData {
            boot,
            phases,
            slowdowns,
            attribution,
        })
    }

    /// Computes a 1-vs-1 or Change Baseline window [`BootComparison`].
    pub fn compare_boots(
        &self,
        before_boot_id: Option<&str>,
        after_boot_id: Option<&str>,
        baseline_id: Option<&str>,
        window: Option<usize>,
        sync: SyncPolicy,
    ) -> Result<BootComparison, AppError> {
        let before_opt = before_boot_id.map(str::trim).filter(|s| !s.is_empty());
        let after_opt = after_boot_id.map(str::trim).filter(|s| !s.is_empty());
        let baseline_opt = baseline_id.map(str::trim).filter(|s| !s.is_empty());

        let needs_sync = match sync {
            SyncPolicy::SyncBeforeRead => true,
            SyncPolicy::CacheFirst => {
                let store = self.lock_store()?;
                match (baseline_opt, before_opt, after_opt) {
                    (Some(_), None, None) => store.list_boots(1)?.is_empty(),
                    (None, Some(before_id), Some(after_id)) => {
                        store.get_boot(before_id)?.is_none() || store.get_boot(after_id)?.is_none()
                    }
                    _ => false,
                }
            }
        };
        if needs_sync {
            let _ = self.sync_telemetry(DEFAULT_COMPARE_SYNC_BOOTS);
        }

        let store = self.lock_store()?;
        match (baseline_opt, before_opt, after_opt) {
            (Some(base_id), None, None) => {
                let baseline = store
                    .get_change_baseline(base_id)?
                    .ok_or_else(|| AppError::NotFound(format!("change baseline `{base_id}`")))?;
                let all_boots = store.list_boots(MAX_LIMIT)?;
                let selected_boots = if let Some(raw_window) = window {
                    let w = raw_window.clamp(1, MAX_WINDOW);
                    // `list_boots` returns newest-first: pick `w` newest boots before the baseline
                    // and `w` earliest boots at or after the baseline.
                    let mut before: Vec<BootRecord> = all_boots
                        .iter()
                        .filter(|b| b.boot_start_utc < baseline.changed_at_utc)
                        .take(w)
                        .cloned()
                        .collect();
                    let mut after: Vec<BootRecord> = all_boots
                        .iter()
                        .filter(|b| b.boot_start_utc >= baseline.changed_at_utc)
                        .rev()
                        .take(w)
                        .cloned()
                        .collect();
                    before.append(&mut after);
                    before
                } else {
                    all_boots
                };

                let startup_diff = match (
                    store.startup_snapshot_before(baseline.changed_at_utc)?,
                    store.startup_snapshot_after(baseline.changed_at_utc)?,
                ) {
                    (Some(before_snap), Some(after_snap)) => {
                        Some(diff_startup_inventories(&before_snap, &after_snap))
                    }
                    _ => None,
                };

                Ok(compare_baseline_window(
                    &baseline,
                    &selected_boots,
                    startup_diff,
                ))
            }
            (None, Some(before_id), Some(after_id)) => {
                let before = store
                    .get_boot(before_id)?
                    .ok_or_else(|| AppError::NotFound(format!("boot `{before_id}`")))?;
                let after = store
                    .get_boot(after_id)?
                    .ok_or_else(|| AppError::NotFound(format!("boot `{after_id}`")))?;

                let startup_diff = match (
                    store.startup_snapshot_before(before.boot_start_utc)?,
                    store.startup_snapshot_after(after.boot_start_utc)?,
                ) {
                    (Some(before_snap), Some(after_snap)) => {
                        Some(diff_startup_inventories(&before_snap, &after_snap))
                    }
                    _ => None,
                };

                Ok(core_compare_boots(
                    before.boot_id.clone(),
                    &[before],
                    after.boot_id.clone(),
                    &[after],
                    startup_diff,
                ))
            }
            _ => Err(AppError::Usage(
                "provide either (beforeBootId, afterBootId) or baselineId".to_string(),
            )),
        }
    }

    /// Computes recurring cross-boot Slowdown Item rankings linked to Startup Items.
    pub fn get_slowdown_ranking(
        &self,
        limit_boots: Option<usize>,
        top: Option<usize>,
    ) -> Result<Vec<SlowdownRankingEntry>, AppError> {
        let limit_boots = limit_boots
            .unwrap_or(DEFAULT_SLOWDOWN_LIMIT_BOOTS)
            .clamp(1, MAX_LIMIT);
        let top = top.unwrap_or(DEFAULT_SLOWDOWN_TOP).clamp(1, MAX_TOP);

        let _ = self.sync_telemetry(limit_boots);
        let live_startup_items = self
            .host
            .scan_startup_sources(true)
            .map(|inv| inv.items)
            .ok();

        let store = self.lock_store()?;
        let boots = store.list_boots(limit_boots)?;
        let mut all_slowdowns = Vec::new();
        for boot in &boots {
            all_slowdowns.extend(store.get_slowdowns(&boot.boot_id)?);
        }

        let startup_items = match live_startup_items {
            Some(items) => items,
            None => store
                .latest_startup_snapshot()?
                .map(|inv| inv.items)
                .unwrap_or_default(),
        };

        let mut ranked = rank_slowdowns(&all_slowdowns, boots.len(), &startup_items);
        ranked.truncate(top);
        Ok(ranked)
    }

    /// Scans Startup Sources, correlates observed delays/launches across the last 20 boots, and
    /// updates the cached startup inventory when `include_advanced` is enabled.
    pub fn list_startup_items(&self, include_advanced: bool) -> Result<StartupInventory, AppError> {
        let _ = self.sync_telemetry(DEFAULT_STARTUP_CORRELATION_BOOTS);
        let mut inventory = self.host.scan_startup_sources(include_advanced)?;

        let store = self.lock_store()?;
        if let Ok(boots) = store.list_boots(DEFAULT_STARTUP_CORRELATION_BOOTS) {
            correlate_inventory_with_recent_boots(&mut inventory, &store, &boots);
        }
        if include_advanced {
            let _ = store.set_cached_startup_inventory(&inventory);
        }
        Ok(inventory)
    }

    /// Safely validates `ControlCapability`, saves before/after Startup Item snapshots, toggles
    /// the item via the host, records a monotonic [`ChangeBaseline`], and refreshes the correlated
    /// cached inventory for both GUI and CLI callers.
    pub fn toggle_startup_item(
        &self,
        item_id: &str,
        enabled: bool,
        note: Option<String>,
    ) -> Result<ToggleStartupResult, AppError> {
        let mut before_inventory = self.host.scan_startup_sources(true)?;
        let item = before_inventory
            .items
            .iter()
            .find(|i| i.id == item_id)
            .cloned()
            .ok_or_else(|| AppError::NotFound(format!("startup item `{item_id}`")))?;

        match item.control_capability {
            ControlCapability::Toggleable | ControlCapability::ElevationRequired => {}
            ControlCapability::ReadOnly
            | ControlCapability::SystemProtected
            | ControlCapability::PolicyManaged => {
                return Err(AppError::Refused(format!(
                    "startup item `{}` ({}) is not toggleable ({:?})",
                    item.name, item.id, item.control_capability
                )));
            }
        }

        let before_ts = {
            let store = self.lock_store()?;
            let mut ts = Utc::now();
            if let Ok(Some(latest_snap)) = store.latest_startup_snapshot() {
                if ts <= latest_snap.scanned_at_utc {
                    ts = latest_snap.scanned_at_utc + Duration::milliseconds(1);
                }
            }
            if let Ok(baselines) = store.list_change_baselines(1) {
                if let Some(latest_base) = baselines.first() {
                    if ts <= latest_base.changed_at_utc {
                        ts = latest_base.changed_at_utc + Duration::milliseconds(1);
                    }
                }
            }
            before_inventory.scanned_at_utc = ts;
            store.save_startup_snapshot(&before_inventory)?;
            ts
        };

        let outcome = self.host.set_startup_item_enabled(item_id, enabled)?;

        let changed_at_utc = before_ts + Duration::milliseconds(1);
        static BASELINE_SEQ: AtomicU64 = AtomicU64::new(1);
        let seq = BASELINE_SEQ.fetch_add(1, Ordering::Relaxed);
        let baseline = ChangeBaseline {
            id: format!("chg-{}-{seq}", changed_at_utc.format("%Y%m%dT%H%M%S%.9fZ")),
            changed_at_utc,
            startup_item_id: item.id.clone(),
            startup_item_name: item.name.clone(),
            source_kind: item.source_kind,
            previous_state: outcome.previous_state,
            new_state: outcome.new_state,
            note,
        };
        {
            let store = self.lock_store()?;
            store.record_change_baseline(&baseline)?;
        }

        if let Ok(mut after_inventory) = self.host.scan_startup_sources(true) {
            after_inventory.scanned_at_utc = changed_at_utc + Duration::milliseconds(1);
            let store = self.lock_store()?;
            let _ = store.save_startup_snapshot(&after_inventory);
            if let Ok(recent_boots) = store.list_boots(DEFAULT_STARTUP_CORRELATION_BOOTS) {
                correlate_inventory_with_recent_boots(&mut after_inventory, &store, &recent_boots);
            }
            let _ = store.set_cached_startup_inventory(&after_inventory);
        }

        Ok(ToggleStartupResult {
            item,
            outcome,
            baseline,
        })
    }

    /// Lists recorded Change Baselines newest-first.
    pub fn list_change_history(
        &self,
        limit: Option<usize>,
    ) -> Result<Vec<ChangeBaseline>, AppError> {
        let limit = limit.unwrap_or(DEFAULT_HISTORY_LIMIT).clamp(1, MAX_LIMIT);
        let store = self.lock_store()?;
        Ok(store.list_change_baselines(limit)?)
    }

    /// Reads Slowdown Items and Shell-Core attribution for an already-stored Boot Record.
    pub fn get_stored_boot_extras(
        &self,
        boot_id: &str,
    ) -> Result<
        (
            Vec<boottime_core::SlowdownItem>,
            Option<boottime_core::StartupAttribution>,
        ),
        AppError,
    > {
        let store = self.lock_store()?;
        Ok((
            store.get_slowdowns(boot_id)?,
            store.get_attribution(boot_id)?,
        ))
    }

    /// Checks Event Log read-ACL status.
    pub fn get_acl_status(&self) -> Result<AclStatus, AppError> {
        Ok(self.host.check_acl_status()?)
    }

    /// Grants reversible read-only Event Log ACL access and caches the resulting status.
    pub fn grant_acl(&self) -> Result<AclStatus, AppError> {
        let status = self.host.grant_read_only_acl()?;
        let store = self.lock_store()?;
        let _ = store.set_cached_acl_status(&status);
        Ok(status)
    }

    /// Restores Event Log ACL from backup and caches the resulting status.
    pub fn restore_acl(&self) -> Result<AclStatus, AppError> {
        let status = self.host.restore_acl_from_backup()?;
        let store = self.lock_store()?;
        let _ = store.set_cached_acl_status(&status);
        Ok(status)
    }

    /// Primes the Windows notification handler once if not yet marked primed in SQLite.
    pub fn ensure_wpn_handler_primed(&self) {
        let needs_prime = self
            .lock_store()
            .ok()
            .and_then(|store| store.get_wpn_handler_primed().ok())
            .map(|primed| !primed)
            .unwrap_or(false);
        if needs_prime && self.host.prime_windows_notification_handler().is_ok() {
            if let Ok(store) = self.lock_store() {
                let _ = store.set_wpn_handler_primed(true);
            }
        }
    }

    /// Ensures Windows identity/icon metadata is materialized and registered on GUI launch.
    pub fn self_heal_windows_identity(&self) {
        if let Ok(icon_path) = background::ensure_icon_png(&self.paths) {
            let _ = self
                .host
                .ensure_windows_identity(self.paths.gui_exe_path(), &icon_path);
        }
    }

    /// Builds the MCP client JSON config and AI prompt using bundled `bin/boottime.exe` when
    /// present next to `BootTime.exe`, falling back to `"boottime"` on `PATH`.
    pub fn get_mcp_config(&self) -> Result<McpConfig, AppError> {
        build_mcp_config(self.paths.exe_dir.as_deref())
    }
}

/// Pure helper building the MCP client configuration payload.
pub fn build_mcp_config(exe_dir: Option<&Path>) -> Result<McpConfig, AppError> {
    let command = exe_dir
        .map(|dir| dir.join("bin").join("boottime.exe"))
        .filter(|path| path.is_file())
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|| "boottime".to_string());

    let args = vec!["--mcp".to_string()];
    let config_value = json!({
        "mcpServers": {
            "boottime": {
                "command": command,
                "args": args,
            }
        }
    });
    let json_config = serde_json::to_string_pretty(&config_value)?;

    let tools: Vec<String> = MCP_READ_ONLY_TOOLS
        .iter()
        .map(|name| (*name).to_string())
        .collect();

    let ai_prompt = [
        "Use the read-only `boottime` MCP server to diagnose Windows boot performance.",
        "1. Always start by calling `get_boot_overview`. If Event Log read access is missing, stop guessing and ask me to run `boottime setup-acl` (or click Grant Read-Only Access in BootTime).",
        "2. Check `boot_type` (`cold` vs `fast_startup` vs `hibernate`) via `list_boots` before comparing boots so you never mix incompatible boot modes.",
        "3. Combine `get_slowdown_ranking`, `list_startup_items`, and `get_boot_detail` to separate pre-desktop bottlenecks from post-desktop startup items. Note that Event 101 (\"App\") can report busy non-startup processes such as antivirus scans or search indexing.",
        "4. Group recommendations into three risk tiers: Safe to disable / Confirm first / Do not disable. Remember that MCP is strictly read-only—tell me which items to toggle inside the BootTime GUI or CLI so a Change Baseline is recorded.",
        "5. After I reboot, call `list_change_history` and `compare_boots` around the Change Baseline to report real milliseconds/seconds saved per phase.",
        "Privacy note: MCP sanitizes user/host paths (`%USERPROFILE%`, `%LOCALAPPDATA%`, `<user>`, `<host>`) and redacts command arguments by default.",
    ]
    .join("\n");

    Ok(McpConfig {
        command,
        args,
        json_config,
        ai_prompt,
        tools,
    })
}

impl BootTimeApp<InMemoryHost> {
    /// Convenience constructor for offline in-memory tests.
    pub fn in_memory(host: InMemoryHost) -> Result<Self, AppError> {
        let store = HistoryStore::open_in_memory()?;
        Ok(Self::new(host, store, AppPaths::default()))
    }
}
