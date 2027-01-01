use std::collections::BTreeMap;
use std::path::Path;

use boottime_core::{
    build_boot_notification_payload, compare_baseline_window, compare_boots as core_compare_boots,
    correlate_startup_inventory, diff_startup_inventories, rank_slowdowns,
    resolve_boot_startup_default, AclManager, AclState, AclStatus, AppIntegrationHost,
    BackgroundSettings, BootComparison, BootRecord, BootTelemetryHost, ChangeBaseline,
    ControlCapability, CurrentBootInfo, ReadStatus, ShellCoreSnapshot, SlowdownItem,
    SlowdownRankingEntry, StartupInventory, StartupInventoryHost,
};
use boottime_storage::HistoryStore;
use chrono::{DateTime, Duration, Utc};
use serde_json::json;

use crate::dto::{
    BootDetailDto, BootOverviewDto, DashboardSnapshotDto, ExportHistoryResultDto,
    ExportLogResultDto, HistoryExportDto, LoadProgressDto, McpConfigDto, ToggleResultDto,
};
use crate::error::CommandError;
use crate::post_boot::{build_background_settings, ensure_installed_icon_png, prefer_zh_language};

/// Exact 7 read-only MCP tool names exposed by `boottime --mcp` and `skills/boottime/SKILL.md`.
pub const MCP_READ_ONLY_TOOLS: &[&str] = &[
    "get_boot_overview",
    "list_boots",
    "get_boot_detail",
    "compare_boots",
    "get_slowdown_ranking",
    "list_startup_items",
    "list_change_history",
];

const DEFAULT_OVERVIEW_SYNC_BOOTS: usize = 10;
const DEFAULT_LIST_BOOTS_LIMIT: usize = 20;
const DEFAULT_COMPARE_SYNC_BOOTS: usize = 100;
const DEFAULT_SLOWDOWN_LIMIT_BOOTS: usize = 10;
const DEFAULT_SLOWDOWN_TOP: usize = 15;
const DEFAULT_HISTORY_LIMIT: usize = 50;
const MAX_LIMIT: usize = 1000;
const MAX_TOP: usize = 200;
const MAX_WINDOW: usize = 100;

/// Incrementally archives recent boots, slowdowns, and Shell-Core attribution into `HistoryStore`.
///
/// Gracefully tolerates `Empty`, `AccessDenied`, and `Error` telemetry reads so startup inventory
/// management and cached history views remain usable without Event Log ACL access.
pub fn sync_telemetry_into_store(
    telemetry: &dyn BootTelemetryHost,
    store: &HistoryStore,
    max_boots: usize,
) -> Result<(Option<CurrentBootInfo>, bool), CommandError> {
    let current_boot = telemetry.current_boot_info().ok();
    let boot_read = telemetry.read_boot_events(max_boots);

    if boot_read.items.is_empty() {
        let cached_latest = store.list_boots(1)?.into_iter().next();
        let pending = is_current_boot_pending(current_boot.as_ref(), cached_latest.as_ref());
        return Ok((current_boot, pending));
    }

    let mut boots = boot_read.items;
    boots.sort_by_key(|b| std::cmp::Reverse(b.boot_start_utc));

    for boot in &boots {
        store.upsert_boot(boot)?;
    }

    let pending = is_current_boot_pending(current_boot.as_ref(), boots.first());

    let oldest_start = boots
        .iter()
        .map(|b| b.boot_start_utc)
        .min()
        .unwrap_or_else(Utc::now);

    let slowdown_read = telemetry.read_slowdown_events(oldest_start);
    let slowdowns = slowdown_read.items;

    let shell_snapshot = telemetry.read_shell_core_snapshot(oldest_start);
    let user_sid = current_boot
        .as_ref()
        .map(|c| c.current_user_sid.as_str())
        .unwrap_or("");

    for (i, boot) in boots.iter().enumerate() {
        if slowdown_read.status == ReadStatus::Ok || !slowdowns.is_empty() {
            let matching_slowdowns: Vec<SlowdownItem> = slowdowns
                .iter()
                .filter(|s| slowdown_matches_boot(s, boot))
                .cloned()
                .collect();
            if !matching_slowdowns.is_empty() {
                store.upsert_slowdowns(&boot.boot_id, &matching_slowdowns)?;
            }
        }

        let next_boot_utc = if i > 0 {
            boots[i - 1].boot_start_utc
        } else if pending {
            current_boot
                .as_ref()
                .map(|c| c.last_boot_utc)
                .unwrap_or(DateTime::<Utc>::MAX_UTC)
        } else {
            DateTime::<Utc>::MAX_UTC
        };

        let attribution =
            resolve_boot_startup_default(boot, next_boot_utc, &shell_snapshot, user_sid);
        store.upsert_attribution(&boot.boot_id, &attribution)?;
    }

    Ok((current_boot, pending))
}

fn is_current_boot_pending(
    current: Option<&CurrentBootInfo>,
    latest_boot: Option<&BootRecord>,
) -> bool {
    match (current, latest_boot) {
        (Some(cur), Some(latest)) => cur.last_boot_utc > latest.recorded_at_utc,
        (Some(_), None) => true,
        _ => false,
    }
}

fn slowdown_matches_boot(slowdown: &SlowdownItem, boot: &BootRecord) -> bool {
    if let Some(raw) = &boot.boot_start_raw {
        if slowdown.boot_start_raw == *raw {
            return true;
        }
    }
    DateTime::parse_from_rfc3339(&slowdown.boot_start_raw)
        .map(|dt| dt.with_timezone(&Utc) == boot.boot_start_utc)
        .unwrap_or(false)
}

/// IPC handler for `get_boot_overview`.
pub fn get_boot_overview(
    telemetry: &dyn BootTelemetryHost,
    acl: &dyn AclManager,
    store: &HistoryStore,
    db_path: &str,
) -> Result<BootOverviewDto, CommandError> {
    let (current_boot, pending_current_boot) =
        sync_telemetry_into_store(telemetry, store, DEFAULT_OVERVIEW_SYNC_BOOTS)?;
    let latest_boot = store.list_boots(1)?.into_iter().next();
    let firmware_ms = current_boot
        .as_ref()
        .and_then(|c| c.firmware_ms)
        .or_else(|| latest_boot.as_ref().and_then(|b| b.firmware_ms));
    let acl_status = acl.check_acl_status().unwrap_or_else(|err| AclStatus {
        state: AclState::Unknown,
        backup_exists: false,
        message: Some(err.to_string()),
    });
    let stats = store.stats()?;

    Ok(BootOverviewDto {
        current_boot,
        firmware_ms,
        pending_current_boot,
        acl: acl_status,
        stats,
        latest_boot,
        db_path: db_path.to_string(),
    })
}

/// IPC handler for `list_boots`.
pub fn list_boots(
    telemetry: &dyn BootTelemetryHost,
    store: &HistoryStore,
    limit: Option<usize>,
) -> Result<Vec<BootRecord>, CommandError> {
    let limit = limit
        .unwrap_or(DEFAULT_LIST_BOOTS_LIMIT)
        .clamp(1, MAX_LIMIT);
    let _ = sync_telemetry_into_store(telemetry, store, limit)?;
    Ok(store.list_boots(limit)?)
}

/// Pure live telemetry + startup + ACL bundle collected without holding the SQLite mutex.
pub struct CollectedLiveDashboard {
    pub current_boot: Option<CurrentBootInfo>,
    pub boots: Vec<BootRecord>,
    pub slowdown_status: ReadStatus,
    pub slowdowns: Vec<SlowdownItem>,
    pub shell_snapshot: ShellCoreSnapshot,
    pub acl_status: AclStatus,
    pub inventory: Option<StartupInventory>,
}

const DEFAULT_DASHBOARD_BOOTS_LIMIT: usize = 50;
const DEFAULT_DASHBOARD_RANKING_BOOTS: usize = 12;
const DEFAULT_STARTUP_CORRELATION_BOOTS: usize = 20;
const DEFAULT_DASHBOARD_RANKING_TOP: usize = 15;
const DEFAULT_DASHBOARD_BASELINES_LIMIT: usize = 50;

fn compute_ranking_from_store(
    store: &HistoryStore,
    boots: &[BootRecord],
    startup_items: &[boottime_core::StartupItem],
) -> Result<Vec<SlowdownRankingEntry>, CommandError> {
    let sample_len = boots.len().min(DEFAULT_DASHBOARD_RANKING_BOOTS);
    let mut all_slowdowns = Vec::new();
    for boot in boots.iter().take(sample_len) {
        all_slowdowns.extend(store.get_slowdowns(&boot.boot_id)?);
    }
    let mut ranked = rank_slowdowns(&all_slowdowns, sample_len, startup_items);
    ranked.truncate(DEFAULT_DASHBOARD_RANKING_TOP);
    Ok(ranked)
}

/// Correlates startup items across recent boots (newest-first) so items appearing in the
/// multi-boot Overview slowdown ranking always display their observed delay in Startup Manager,
/// and Shell-Core Run-key launch durations remain populated even if the latest boot was a
/// Hibernate Resume or lacked Shell-Core events (#4).
fn correlate_inventory_with_recent_boots(
    inventory: &mut StartupInventory,
    store: &HistoryStore,
    boots: &[BootRecord],
) {
    let mut slowdowns = Vec::new();
    let mut attributed_commands = Vec::new();
    for boot in boots.iter().take(DEFAULT_STARTUP_CORRELATION_BOOTS) {
        slowdowns.extend(store.get_slowdowns(&boot.boot_id).unwrap_or_default());
        if let Ok(Some(attr)) = store.get_attribution(&boot.boot_id) {
            attributed_commands.extend(attr.pre_desktop.commands);
            attributed_commands.extend(attr.post_desktop.commands);
        }
    }
    correlate_startup_inventory(inventory, &attributed_commands, &slowdowns);
}

/// Instant pure-SQLite dashboard snapshot (0 subprocesses, zero blocking Event Log/PowerShell calls).
pub fn get_cached_dashboard(
    store: &HistoryStore,
    db_path: &str,
) -> Result<DashboardSnapshotDto, CommandError> {
    let boots = store.list_boots(DEFAULT_DASHBOARD_BOOTS_LIMIT)?;
    let baselines = store.list_change_baselines(DEFAULT_DASHBOARD_BASELINES_LIMIT)?;
    let stats = store.stats()?;
    let mut inventory = store
        .get_cached_startup_inventory()?
        .or_else(|| store.latest_startup_snapshot().ok().flatten());
    if let Some(inv) = inventory.as_mut() {
        correlate_inventory_with_recent_boots(inv, store, &boots);
    }
    let acl = store.get_cached_acl_status()?.unwrap_or(AclStatus {
        state: AclState::Unknown,
        backup_exists: false,
        message: None,
    });
    let latest_boot = boots.first().cloned();
    let firmware_ms = latest_boot.as_ref().and_then(|b| b.firmware_ms);
    let startup_items = inventory
        .as_ref()
        .map(|inv| inv.items.as_slice())
        .unwrap_or(&[]);
    let ranking = compute_ranking_from_store(store, &boots, startup_items)?;
    let has_cached_data = stats.boot_count > 0 || inventory.is_some();

    Ok(DashboardSnapshotDto {
        from_cache: true,
        has_cached_data,
        overview: BootOverviewDto {
            current_boot: None,
            firmware_ms,
            pending_current_boot: false,
            acl,
            stats,
            latest_boot,
            db_path: db_path.to_string(),
        },
        boots,
        ranking,
        baselines,
        inventory,
    })
}

/// Collects live boot telemetry, ACL status, and full (`include_advanced = true`) startup
/// inventory in parallel **without** holding the SQLite mutex.
pub fn collect_live_dashboard_with_progress(
    telemetry: &(dyn BootTelemetryHost + Sync),
    startup: &(dyn StartupInventoryHost + Sync),
    acl: &(dyn AclManager + Sync),
    on_progress: &mut dyn FnMut(LoadProgressDto),
) -> CollectedLiveDashboard {
    on_progress(LoadProgressDto {
        stage: "opening_db".to_string(),
        percent: 12,
    });

    let (current_boot, boots, slowdown_status, slowdowns, shell_snapshot, acl_status, inventory) =
        std::thread::scope(|scope| {
            let startup_handle = scope.spawn(|| startup.scan_startup_sources(true).ok());

            on_progress(LoadProgressDto {
                stage: "checking_access".to_string(),
                percent: 25,
            });
            let acl_status = acl.check_acl_status().unwrap_or_else(|err| AclStatus {
                state: AclState::Unknown,
                backup_exists: false,
                message: Some(err.to_string()),
            });
            let current_boot = telemetry.current_boot_info().ok();

            on_progress(LoadProgressDto {
                stage: "reading_telemetry".to_string(),
                percent: 45,
            });
            let mut boots = telemetry
                .read_boot_events(DEFAULT_DASHBOARD_BOOTS_LIMIT)
                .items;
            boots.sort_by_key(|b| std::cmp::Reverse(b.boot_start_utc));

            let (slowdown_status, slowdowns, shell_snapshot) =
                if let Some(oldest_start) = boots.iter().map(|b| b.boot_start_utc).min() {
                    let slowdown_read = telemetry.read_slowdown_events(oldest_start);
                    let shell_snapshot = telemetry.read_shell_core_snapshot(oldest_start);
                    (slowdown_read.status, slowdown_read.items, shell_snapshot)
                } else {
                    (
                        ReadStatus::Empty,
                        Vec::new(),
                        ShellCoreSnapshot::ok(None, Vec::new(), Vec::new()),
                    )
                };

            on_progress(LoadProgressDto {
                stage: "scanning_startup".to_string(),
                percent: 75,
            });
            let inventory = startup_handle.join().ok().flatten();
            (
                current_boot,
                boots,
                slowdown_status,
                slowdowns,
                shell_snapshot,
                acl_status,
                inventory,
            )
        });

    on_progress(LoadProgressDto {
        stage: "correlating".to_string(),
        percent: 90,
    });

    CollectedLiveDashboard {
        current_boot,
        boots,
        slowdown_status,
        slowdowns,
        shell_snapshot,
        acl_status,
        inventory,
    }
}

/// Persists a [`CollectedLiveDashboard`] into SQLite (without polluting `startup_snapshots`)
/// and returns the refreshed [`DashboardSnapshotDto`].
pub fn persist_and_build_live_dashboard(
    collected: CollectedLiveDashboard,
    store: &HistoryStore,
    db_path: &str,
) -> Result<DashboardSnapshotDto, CommandError> {
    let CollectedLiveDashboard {
        current_boot,
        boots,
        slowdown_status,
        slowdowns,
        shell_snapshot,
        acl_status,
        mut inventory,
    } = collected;

    let pending_current_boot = if boots.is_empty() {
        let cached_latest = store.list_boots(1)?.into_iter().next();
        is_current_boot_pending(current_boot.as_ref(), cached_latest.as_ref())
    } else {
        for boot in &boots {
            store.upsert_boot(boot)?;
        }
        let pending = is_current_boot_pending(current_boot.as_ref(), boots.first());
        let user_sid = current_boot
            .as_ref()
            .map(|c| c.current_user_sid.as_str())
            .unwrap_or("");
        for (i, boot) in boots.iter().enumerate() {
            if slowdown_status == ReadStatus::Ok || !slowdowns.is_empty() {
                let matching: Vec<SlowdownItem> = slowdowns
                    .iter()
                    .filter(|s| slowdown_matches_boot(s, boot))
                    .cloned()
                    .collect();
                if !matching.is_empty() {
                    store.upsert_slowdowns(&boot.boot_id, &matching)?;
                }
            }
            let next_boot_utc = if i > 0 {
                boots[i - 1].boot_start_utc
            } else if pending {
                current_boot
                    .as_ref()
                    .map(|c| c.last_boot_utc)
                    .unwrap_or(DateTime::<Utc>::MAX_UTC)
            } else {
                DateTime::<Utc>::MAX_UTC
            };
            let attribution =
                resolve_boot_startup_default(boot, next_boot_utc, &shell_snapshot, user_sid);
            store.upsert_attribution(&boot.boot_id, &attribution)?;
        }
        pending
    };

    let _ = store.set_cached_acl_status(&acl_status);

    let stored_boots = store.list_boots(DEFAULT_DASHBOARD_BOOTS_LIMIT)?;
    let latest_boot = stored_boots.first().cloned();
    if let Some(inv) = inventory.as_mut() {
        correlate_inventory_with_recent_boots(inv, store, &stored_boots);
        let _ = store.set_cached_startup_inventory(inv);
    }

    let baselines = store.list_change_baselines(DEFAULT_DASHBOARD_BASELINES_LIMIT)?;
    let stats = store.stats()?;
    let startup_items = inventory
        .as_ref()
        .map(|inv| inv.items.as_slice())
        .unwrap_or(&[]);
    let ranking = compute_ranking_from_store(store, &stored_boots, startup_items)?;
    let firmware_ms = current_boot
        .as_ref()
        .and_then(|c| c.firmware_ms)
        .or_else(|| latest_boot.as_ref().and_then(|b| b.firmware_ms));

    Ok(DashboardSnapshotDto {
        from_cache: false,
        has_cached_data: true,
        overview: BootOverviewDto {
            current_boot,
            firmware_ms,
            pending_current_boot,
            acl: acl_status,
            stats,
            latest_boot,
            db_path: db_path.to_string(),
        },
        boots: stored_boots,
        ranking,
        baselines,
        inventory,
    })
}

/// IPC handler for `get_boot_detail`.
///
/// Reads directly from SQLite when the requested boot record is already archived, falling back to
/// a telemetry sync only on a cache miss.
pub fn get_boot_detail(
    telemetry: &dyn BootTelemetryHost,
    store: &HistoryStore,
    boot_id: Option<String>,
) -> Result<BootDetailDto, CommandError> {
    let trimmed_id = boot_id.as_deref().filter(|s| !s.trim().is_empty());
    let has_cached = match trimmed_id {
        Some(id) => store.get_boot(id)?.is_some(),
        None => !store.list_boots(1)?.is_empty(),
    };
    if !has_cached {
        let _ = sync_telemetry_into_store(telemetry, store, DEFAULT_OVERVIEW_SYNC_BOOTS)?;
    }

    let boot = match trimmed_id {
        Some(id) => store
            .get_boot(id)?
            .ok_or_else(|| CommandError::NotFound(format!("boot `{id}`")))?,
        None => store
            .list_boots(1)?
            .into_iter()
            .next()
            .ok_or_else(|| CommandError::NotFound("no boot records available".to_string()))?,
    };
    let slowdowns = store.get_slowdowns(&boot.boot_id)?;
    let attribution = store.get_attribution(&boot.boot_id)?;

    Ok(BootDetailDto {
        boot,
        slowdowns,
        attribution,
    })
}

/// IPC handler for `compare_boots`.
///
/// Reads directly from SQLite when the requested boot records are already archived, falling back
/// to a telemetry sync only on a cache miss.
pub fn compare_boots(
    telemetry: &dyn BootTelemetryHost,
    store: &HistoryStore,
    before_boot_id: Option<String>,
    after_boot_id: Option<String>,
    baseline_id: Option<String>,
    window: Option<usize>,
) -> Result<BootComparison, CommandError> {
    let before_opt = before_boot_id.as_deref().filter(|s| !s.trim().is_empty());
    let after_opt = after_boot_id.as_deref().filter(|s| !s.trim().is_empty());
    let baseline_opt = baseline_id.as_deref().filter(|s| !s.trim().is_empty());

    let needs_sync = match (baseline_opt, before_opt, after_opt) {
        (Some(_), None, None) => store.list_boots(1)?.is_empty(),
        (None, Some(before_id), Some(after_id)) => {
            store.get_boot(before_id)?.is_none() || store.get_boot(after_id)?.is_none()
        }
        _ => false,
    };
    if needs_sync {
        let _ = sync_telemetry_into_store(telemetry, store, DEFAULT_COMPARE_SYNC_BOOTS)?;
    }

    match (baseline_opt, before_opt, after_opt) {
        (Some(base_id), None, None) => {
            let baseline = store
                .get_change_baseline(base_id)?
                .ok_or_else(|| CommandError::NotFound(format!("change baseline `{base_id}`")))?;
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
                .ok_or_else(|| CommandError::NotFound(format!("boot `{before_id}`")))?;
            let after = store
                .get_boot(after_id)?
                .ok_or_else(|| CommandError::NotFound(format!("boot `{after_id}`")))?;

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
        _ => Err(CommandError::Usage(
            "provide either (beforeBootId, afterBootId) or baselineId".to_string(),
        )),
    }
}

/// IPC handler for `get_slowdown_ranking`.
pub fn get_slowdown_ranking(
    telemetry: &dyn BootTelemetryHost,
    startup: &dyn StartupInventoryHost,
    store: &HistoryStore,
    limit_boots: Option<usize>,
    top: Option<usize>,
) -> Result<Vec<SlowdownRankingEntry>, CommandError> {
    let limit_boots = limit_boots
        .unwrap_or(DEFAULT_SLOWDOWN_LIMIT_BOOTS)
        .clamp(1, MAX_LIMIT);
    let top = top.unwrap_or(DEFAULT_SLOWDOWN_TOP).clamp(1, MAX_TOP);

    let _ = sync_telemetry_into_store(telemetry, store, limit_boots);
    let boots = store.list_boots(limit_boots)?;
    let mut all_slowdowns = Vec::new();
    for boot in &boots {
        all_slowdowns.extend(store.get_slowdowns(&boot.boot_id)?);
    }

    let startup_items = startup
        .scan_startup_sources(true)
        .map(|inv| inv.items)
        .or_else(|_| {
            store
                .latest_startup_snapshot()
                .map(|opt| opt.map(|inv| inv.items).unwrap_or_default())
        })
        .unwrap_or_default();

    let mut ranked = rank_slowdowns(&all_slowdowns, boots.len(), &startup_items);
    ranked.truncate(top);
    Ok(ranked)
}

/// IPC handler for `list_startup_items`.
pub fn list_startup_items(
    telemetry: &dyn BootTelemetryHost,
    startup: &dyn StartupInventoryHost,
    store: &HistoryStore,
    include_advanced: Option<bool>,
) -> Result<StartupInventory, CommandError> {
    // Gracefully sync recent telemetry so observed launch/slowdown delays can be correlated.
    let _ = sync_telemetry_into_store(telemetry, store, DEFAULT_OVERVIEW_SYNC_BOOTS);

    let mut inventory = startup.scan_startup_sources(include_advanced.unwrap_or(false))?;

    if let Ok(boots) = store.list_boots(DEFAULT_STARTUP_CORRELATION_BOOTS) {
        correlate_inventory_with_recent_boots(&mut inventory, store, &boots);
    }
    if include_advanced.unwrap_or(false) {
        let _ = store.set_cached_startup_inventory(&inventory);
    }
    Ok(inventory)
}

/// IPC handler for `toggle_startup_item`.
///
/// Validates `control_capability`, captures before/after startup snapshots, delegates the toggle
/// to `StartupInventoryHost`, and persists a `ChangeBaseline` in `HistoryStore`.
pub fn toggle_startup_item(
    startup: &dyn StartupInventoryHost,
    store: &HistoryStore,
    item_id: String,
    enabled: bool,
    note: Option<String>,
) -> Result<ToggleResultDto, CommandError> {
    let mut before_inventory = startup.scan_startup_sources(true)?;
    let item = before_inventory
        .items
        .iter()
        .find(|i| i.id == item_id)
        .cloned()
        .ok_or_else(|| CommandError::NotFound(format!("startup item `{item_id}`")))?;

    match item.control_capability {
        ControlCapability::Toggleable | ControlCapability::ElevationRequired => {}
        ControlCapability::ReadOnly
        | ControlCapability::SystemProtected
        | ControlCapability::PolicyManaged => {
            return Err(CommandError::Refused(format!(
                "startup item `{}` ({}) is not toggleable ({:?})",
                item.name, item.id, item.control_capability
            )));
        }
    }

    let mut before_ts = Utc::now();
    if let Ok(Some(latest_snap)) = store.latest_startup_snapshot() {
        if before_ts <= latest_snap.scanned_at_utc {
            before_ts = latest_snap.scanned_at_utc + Duration::milliseconds(1);
        }
    }
    if let Ok(baselines) = store.list_change_baselines(1) {
        if let Some(latest_base) = baselines.first() {
            if before_ts <= latest_base.changed_at_utc {
                before_ts = latest_base.changed_at_utc + Duration::milliseconds(1);
            }
        }
    }
    before_inventory.scanned_at_utc = before_ts;
    store.save_startup_snapshot(&before_inventory)?;

    let outcome = startup.set_startup_item_enabled(&item_id, enabled)?;

    let changed_at_utc = before_ts + Duration::milliseconds(1);
    let seq = {
        use std::sync::atomic::{AtomicU64, Ordering};
        static BASELINE_SEQ: AtomicU64 = AtomicU64::new(1);
        BASELINE_SEQ.fetch_add(1, Ordering::Relaxed)
    };
    let baseline = ChangeBaseline {
        id: format!("chg-{}-{seq}", changed_at_utc.format("%Y%m%dT%H%M%S%.9fZ")),
        changed_at_utc,
        startup_item_id: item.id,
        startup_item_name: item.name,
        source_kind: item.source_kind,
        previous_state: outcome.previous_state,
        new_state: outcome.new_state,
        note,
    };
    store.record_change_baseline(&baseline)?;

    if let Ok(mut after_inventory) = startup.scan_startup_sources(true) {
        after_inventory.scanned_at_utc = changed_at_utc + Duration::milliseconds(1);
        let _ = store.save_startup_snapshot(&after_inventory);
        if let Ok(recent_boots) = store.list_boots(DEFAULT_STARTUP_CORRELATION_BOOTS) {
            correlate_inventory_with_recent_boots(&mut after_inventory, store, &recent_boots);
        }
        let _ = store.set_cached_startup_inventory(&after_inventory);
    }

    Ok(ToggleResultDto { outcome, baseline })
}

/// IPC handler for `list_change_history`.
pub fn list_change_history(
    store: &HistoryStore,
    limit: Option<usize>,
) -> Result<Vec<ChangeBaseline>, CommandError> {
    let limit = limit.unwrap_or(DEFAULT_HISTORY_LIMIT).clamp(1, MAX_LIMIT);
    Ok(store.list_change_baselines(limit)?)
}

/// IPC handler for `get_acl_status`.
pub fn get_acl_status(acl: &dyn AclManager) -> Result<AclStatus, CommandError> {
    Ok(acl.check_acl_status()?)
}

/// IPC handler for `grant_acl`.
pub fn grant_acl(acl: &dyn AclManager, store: &HistoryStore) -> Result<AclStatus, CommandError> {
    let status = acl.grant_read_only_acl()?;
    let _ = store.set_cached_acl_status(&status);
    Ok(status)
}

/// IPC handler for `restore_acl`.
pub fn restore_acl(acl: &dyn AclManager, store: &HistoryStore) -> Result<AclStatus, CommandError> {
    let status = acl.restore_acl_from_backup()?;
    let _ = store.set_cached_acl_status(&status);
    Ok(status)
}

/// IPC handler for `get_mcp_config`.
///
/// Resolves bundled `bin/boottime.exe` next to `BootTime.exe` when present, otherwise falls back
/// to `"boottime"` on `PATH`. Never checks `dir/boottime.exe` because on Windows NTFS that
/// collides with `BootTime.exe`.
pub fn get_mcp_config(exe_dir: Option<&Path>) -> Result<McpConfigDto, CommandError> {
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

    Ok(McpConfigDto {
        command,
        args,
        json_config,
        ai_prompt,
        tools,
    })
}

/// IPC handler for `export_history_json`.
///
/// Reads directly from SQLite when boot records are already archived so exports complete
/// instantaneously; only syncs telemetry when the database is empty.
pub fn export_history_json(
    telemetry: &dyn BootTelemetryHost,
    store: &HistoryStore,
) -> Result<String, CommandError> {
    if store.list_boots(1)?.is_empty() {
        let _ = sync_telemetry_into_store(telemetry, store, DEFAULT_COMPARE_SYNC_BOOTS);
    }

    let stats = store.stats()?;
    let boots = store.list_boots(MAX_LIMIT)?;
    let mut slowdowns_by_boot = BTreeMap::new();
    for boot in &boots {
        let items = store.get_slowdowns(&boot.boot_id)?;
        if !items.is_empty() {
            slowdowns_by_boot.insert(boot.boot_id.clone(), items);
        }
    }
    let baselines = store.list_change_baselines(MAX_LIMIT)?;
    let latest_startup_snapshot = store.latest_startup_snapshot()?;

    let dump = HistoryExportDto {
        exported_at_utc: Utc::now(),
        stats,
        boots,
        slowdowns_by_boot,
        baselines,
        latest_startup_snapshot,
    };
    Ok(serde_json::to_string_pretty(&dump)?)
}

fn resolve_export_dir(db_path: &str) -> std::path::PathBuf {
    let home_downloads = if cfg!(windows) {
        std::env::var_os("USERPROFILE").map(|p| std::path::PathBuf::from(p).join("Downloads"))
    } else {
        std::env::var_os("HOME").map(|p| std::path::PathBuf::from(p).join("Downloads"))
    };
    if let Some(dir) = home_downloads {
        if dir.is_dir() {
            return dir;
        }
    }
    if let Some(parent) = Path::new(db_path).parent() {
        if !parent.as_os_str().is_empty() && parent.is_dir() {
            return parent.to_path_buf();
        }
    }
    std::env::temp_dir()
}

fn build_unique_export_path(dir: &Path, stem: &str, ext: &str) -> (std::path::PathBuf, String) {
    let base_name = format!("{stem}.{ext}");
    let candidate = dir.join(&base_name);
    if !candidate.exists() {
        return (candidate, base_name);
    }
    for idx in 2..=999 {
        let name = format!("{stem}-{idx}.{ext}");
        let path = dir.join(&name);
        if !path.exists() {
            return (path, name);
        }
    }
    let fallback = format!("{stem}-{}.{ext}", Utc::now().timestamp_millis());
    (dir.join(&fallback), fallback)
}

fn export_history_to_dir(
    telemetry: &dyn BootTelemetryHost,
    store: &HistoryStore,
    dir: &Path,
    stem: &str,
) -> Result<ExportHistoryResultDto, CommandError> {
    let json = export_history_json(telemetry, store)?;
    let boot_count = store.stats()?.boot_count as usize;
    let (dest, file_name) = build_unique_export_path(dir, stem, "json");
    std::fs::write(&dest, json.as_bytes()).map_err(|err| {
        CommandError::Internal(format!(
            "failed to write history export `{}`: {err}",
            dest.display()
        ))
    })?;
    Ok(ExportHistoryResultDto {
        path: dest.to_string_lossy().into_owned(),
        file_name,
        bytes: json.len(),
        boot_count,
    })
}

/// IPC handler for `export_history_to_file`.
///
/// Writes a timestamped JSON dump directly to Downloads (falling back to the DB directory or
/// temp dir) and returns the exact path so the UI can immediately confirm and reveal the file.
pub fn export_history_to_file(
    telemetry: &dyn BootTelemetryHost,
    store: &HistoryStore,
    db_path: &str,
) -> Result<ExportHistoryResultDto, CommandError> {
    let dir = resolve_export_dir(db_path);
    let stem = format!(
        "boottime-history-{}",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    );
    export_history_to_dir(telemetry, store, &dir, &stem)
}

fn export_logs_to_dir(
    log_path: &Path,
    dir: &Path,
    stem: &str,
    app_version: &str,
    is_elevated: bool,
) -> Result<ExportLogResultDto, CommandError> {
    let body = boottime_storage::read_combined_logs(log_path);
    let header = format!(
        "BootTime Diagnostic Logs\nExported: {}\nVersion: v{}\nOS: {} {}\nElevated: {}\nLog Path: {}\n",
        Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        app_version,
        std::env::consts::OS,
        std::env::consts::ARCH,
        is_elevated,
        log_path.display(),
    );
    let full = format!("{header}\n{body}");
    let line_count = full.lines().count();
    let (dest, file_name) = build_unique_export_path(dir, stem, "log");
    std::fs::write(&dest, full.as_bytes()).map_err(|err| {
        CommandError::Internal(format!(
            "failed to write diagnostic log export `{}`: {err}",
            dest.display()
        ))
    })?;
    Ok(ExportLogResultDto {
        path: dest.to_string_lossy().into_owned(),
        file_name,
        bytes: full.len(),
        line_count,
    })
}

/// IPC handler for `export_logs_to_file`.
///
/// Bundles rotated + active diagnostic logs (plus `%TEMP%/boottime-update-error.log` if present)
/// with a lightweight environment header and saves to Downloads.
pub fn export_logs_to_file(
    db_path: &str,
    app_version: &str,
    is_elevated: bool,
) -> Result<ExportLogResultDto, CommandError> {
    let log_path = boottime_storage::default_log_path();
    let dir = resolve_export_dir(db_path);
    let stem = format!(
        "boottime-logs-{}",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    );
    export_logs_to_dir(&log_path, &dir, &stem, app_version, is_elevated)
}

/// IPC handler for `reveal_exported_file`.
///
/// Highlights an exported `boottime-history*.json` or `boottime-logs*.log` file in File Explorer.
pub fn reveal_exported_file(path: String) -> Result<(), CommandError> {
    let p = Path::new(path.trim());
    let valid_name = p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
        (n.starts_with("boottime-history") && n.ends_with(".json"))
            || (n.starts_with("boottime-logs") && n.ends_with(".log"))
    });
    if !valid_name || !p.is_file() {
        return Err(CommandError::NotFound(format!(
            "exported file not found: {path}"
        )));
    }
    #[cfg(windows)]
    {
        let arg = format!("/select,{}", p.display());
        std::process::Command::new("explorer.exe")
            .arg(arg)
            .spawn()
            .map_err(|err| {
                CommandError::Internal(format!("failed to open File Explorer: {err}"))
            })?;
    }
    #[cfg(not(windows))]
    {
        let _ = p;
    }
    Ok(())
}

/// IPC handler for `get_background_settings`.
pub fn get_background_settings(
    integration: &dyn AppIntegrationHost,
    store: &HistoryStore,
) -> Result<BackgroundSettings, CommandError> {
    build_background_settings(integration, store)
}

/// IPC handler for `set_startup_task_enabled`.
///
/// When enabling, best-effort ensures Windows identity/icon metadata is present so BootTime
/// appears with its icon in Windows Settings > Apps > Startup.
pub fn set_startup_task_enabled(
    integration: &dyn AppIntegrationHost,
    store: &HistoryStore,
    exe_path: &str,
    enabled: bool,
) -> Result<BackgroundSettings, CommandError> {
    if enabled {
        if let Ok(icon_path) = ensure_installed_icon_png() {
            let _ = integration.ensure_windows_identity(exe_path, &icon_path);
        }
    }
    integration.set_startup_registration(exe_path, enabled)?;
    // Keep optional Hibernate Resume scheduled task synchronized with parent startup check state
    // without erasing the user's saved `hibernate_notify_enabled` preference.
    if enabled {
        if store.get_hibernate_notify_enabled()? {
            let _ = integration.set_hibernate_resume_task(exe_path, true);
        }
    } else {
        let _ = integration.set_hibernate_resume_task(exe_path, false);
    }
    build_background_settings(integration, store)
}

/// IPC handler for `set_post_boot_notify_enabled`.
pub fn set_post_boot_notify_enabled(
    integration: &dyn AppIntegrationHost,
    store: &HistoryStore,
    enabled: bool,
) -> Result<BackgroundSettings, CommandError> {
    store.set_post_boot_notify_enabled(enabled)?;
    build_background_settings(integration, store)
}

/// IPC handler for `set_hibernate_notify_enabled`.
///
/// Registers or deletes BootTime's optional per-user Windows Scheduled Task (`--post-resume`)
/// while honoring the parent startup check dependency.
pub fn set_hibernate_notify_enabled(
    integration: &dyn AppIntegrationHost,
    store: &HistoryStore,
    exe_path: &str,
    enabled: bool,
) -> Result<BackgroundSettings, CommandError> {
    store.set_hibernate_notify_enabled(enabled)?;
    if enabled {
        if let Ok(icon_path) = ensure_installed_icon_png() {
            let _ = integration.ensure_windows_identity(exe_path, &icon_path);
        }
        let parent_enabled = integration.query_startup_registration().0
            == boottime_core::StartupRegistrationState::Enabled;
        if parent_enabled {
            integration.set_hibernate_resume_task(exe_path, true)?;
        }
    } else {
        integration.set_hibernate_resume_task(exe_path, false)?;
    }
    build_background_settings(integration, store)
}

/// IPC handler for `set_preferred_language`.
pub fn set_preferred_language(store: &HistoryStore, lang: String) -> Result<(), CommandError> {
    let trimmed = lang.trim();
    if trimmed.is_empty() {
        return Err(CommandError::Usage(
            "preferred language tag must not be empty".to_string(),
        ));
    }
    store.set_preferred_language(trimmed)?;
    Ok(())
}

/// IPC handler for `send_test_boot_notification`.
///
/// Works even before Event Log ACL access is granted by falling back to a realistic sample boot
/// record when local history is empty.
pub fn send_test_boot_notification(
    telemetry: &dyn BootTelemetryHost,
    integration: &dyn AppIntegrationHost,
    store: &HistoryStore,
    exe_path: &str,
    lang: Option<String>,
) -> Result<(), CommandError> {
    if let Ok(icon_path) = ensure_installed_icon_png() {
        let _ = integration.ensure_windows_identity(exe_path, &icon_path);
    }
    let _ = sync_telemetry_into_store(telemetry, store, DEFAULT_OVERVIEW_SYNC_BOOTS);

    let is_zh = lang
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase().starts_with("zh"))
        .unwrap_or_else(|| prefer_zh_language(store));

    let boots = store.list_boots(10)?;
    let (sample_boot, prev_boot, top_slowdown);
    let (latest_ref, prev_ref, slow_ref) = if let Some(latest) = boots.first() {
        let prev = boots
            .iter()
            .skip(1)
            .find(|b| b.boot_type == latest.boot_type);
        top_slowdown = store.get_slowdowns(&latest.boot_id)?.into_iter().next();
        (latest, prev, top_slowdown.as_ref())
    } else {
        let now = Utc::now();
        let start = now - Duration::seconds(32);
        sample_boot = BootRecord {
            boot_id: "sample-boot-preview".to_string(),
            boot_start_utc: start,
            recorded_at_utc: now,
            start_known: true,
            boot_start_raw: Some(start.to_rfc3339()),
            boot_type: boottime_core::BootType::Cold,
            is_degraded: false,
            degradation: None,
            firmware_ms: Some(4_800),
            phases: boottime_core::BootPhaseBreakdown {
                firmware_ms: Some(4_800),
                hiber_read_ms: None,
                kernel_init_ms: Some(1_100),
                driver_init_ms: Some(2_400),
                devices_init_ms: Some(900),
                prefetch_init_ms: Some(500),
                smss_init_ms: Some(700),
                winlogon_init_ms: Some(1_200),
                explorer_init_ms: Some(2_100),
                shell_startup_ms: Some(1_600),
                main_path_ms: 11_800,
                post_boot_ms: 7_400,
                total_ms: 19_200,
                user_logon_wait_ms: 0,
            },
            startup_apps_count: 6,
        };
        prev_boot = BootRecord {
            boot_id: "sample-boot-prev".to_string(),
            phases: boottime_core::BootPhaseBreakdown {
                total_ms: 21_600,
                ..sample_boot.phases.clone()
            },
            ..sample_boot.clone()
        };
        (&sample_boot, Some(&prev_boot), None)
    };

    let payload = build_boot_notification_payload(latest_ref, prev_ref, slow_ref, is_zh);
    integration.send_boot_notification(&payload)?;
    Ok(())
}

/// IPC handler for `repair_windows_identity`.
pub fn repair_windows_identity(
    integration: &dyn AppIntegrationHost,
    store: &HistoryStore,
    exe_path: &str,
) -> Result<BackgroundSettings, CommandError> {
    let icon_path = ensure_installed_icon_png()?;
    integration.ensure_windows_identity(exe_path, &icon_path)?;
    if integration.prime_windows_notification_handler().is_ok() {
        let _ = store.set_wpn_handler_primed(true);
    }
    build_background_settings(integration, store)
}

/// IPC handler for `set_always_run_as_admin`.
pub fn set_always_run_as_admin(
    integration: &dyn AppIntegrationHost,
    store: &HistoryStore,
    enabled: bool,
) -> Result<BackgroundSettings, CommandError> {
    store.set_always_run_as_admin(enabled)?;
    build_background_settings(integration, store)
}

/// IPC handler for `relaunch_as_admin`.
///
/// Returns `Ok(false)` when the current process is already elevated so the caller does not exit.
pub fn relaunch_as_admin(
    integration: &dyn AppIntegrationHost,
    exe_path: &str,
) -> Result<bool, CommandError> {
    if integration.is_process_elevated() {
        return Ok(false);
    }
    integration.relaunch_as_admin(exe_path, &[])?;
    Ok(true)
}

/// IPC handler for `open_windows_settings`.
pub fn open_windows_settings(
    integration: &dyn AppIntegrationHost,
    uri: String,
) -> Result<(), CommandError> {
    if !boottime_win::helpers::is_allowed_windows_settings_uri(&uri) {
        return Err(CommandError::Usage(format!(
            "unsupported Windows Settings URI: {uri}"
        )));
    }
    integration.open_windows_settings(&uri)?;
    Ok(())
}

/// IPC handler for `get_system_appearance`.
pub fn get_system_appearance(
    integration: &dyn AppIntegrationHost,
) -> boottime_core::SystemAppearance {
    integration.query_system_appearance()
}

/// Builds persisted update settings combined with detected GUI edition and architecture.
pub fn get_update_settings(
    store: &HistoryStore,
    current_version: &str,
    exe_path: &Path,
) -> Result<boottime_core::UpdateSettings, CommandError> {
    let (edition, _) = boottime_core::detect_install_edition_from_paths(exe_path, true);
    let auto_check_updates = store.get_auto_check_updates()?;
    let skipped_version = store.get_skipped_update_version()?;
    let last_checked_utc = store.get_last_update_check_utc()?;
    Ok(boottime_core::UpdateSettings {
        current_version: boottime_core::normalize_version(current_version),
        edition,
        arch: boottime_core::UpdateArch::current(),
        auto_check_updates,
        skipped_version,
        last_checked_utc,
    })
}

/// IPC handler for `set_auto_check_updates`.
pub fn set_auto_check_updates(
    store: &HistoryStore,
    current_version: &str,
    exe_path: &Path,
    enabled: bool,
) -> Result<boottime_core::UpdateSettings, CommandError> {
    store.set_auto_check_updates(enabled)?;
    get_update_settings(store, current_version, exe_path)
}

/// IPC handler for `skip_update_version`.
pub fn skip_update_version(
    store: &HistoryStore,
    current_version: &str,
    exe_path: &Path,
    version: Option<String>,
) -> Result<boottime_core::UpdateSettings, CommandError> {
    store.set_skipped_update_version(version.as_deref())?;
    get_update_settings(store, current_version, exe_path)
}

/// Persists check timestamp and evaluates update availability without holding any lock during network I/O.
pub fn finalize_update_check(
    store: &HistoryStore,
    current_version: &str,
    exe_path: &Path,
    latest: boottime_core::ReleaseInfo,
) -> Result<boottime_core::UpdateCheckResult, CommandError> {
    let (edition, _) = boottime_core::detect_install_edition_from_paths(exe_path, true);
    let checked_at_utc = Utc::now();
    store.set_last_update_check_utc(checked_at_utc)?;
    let skipped_version = store.get_skipped_update_version()?;
    Ok(boottime_core::evaluate_update_check(
        current_version,
        edition,
        boottime_core::UpdateArch::current(),
        Some(latest),
        skipped_version.as_deref(),
        checked_at_utc,
    ))
}

/// Test convenience wrapper for `check_for_updates`.
#[cfg(test)]
pub fn check_for_updates(
    updater: &dyn boottime_core::UpdateHost,
    store: &HistoryStore,
    current_version: &str,
    exe_path: &Path,
) -> Result<boottime_core::UpdateCheckResult, CommandError> {
    let latest = updater.fetch_release(None)?;
    finalize_update_check(store, current_version, exe_path, latest)
}

/// IPC handler for `apply_update` streaming real-time progress snapshots to `on_progress`.
pub fn apply_update_with_progress(
    updater: &dyn boottime_core::UpdateHost,
    exe_path: &Path,
    release: boottime_core::ReleaseInfo,
    on_progress: &mut dyn FnMut(boottime_core::UpdateProgress),
) -> Result<boottime_core::UpdateApplyOutcome, CommandError> {
    let (edition, target_dir) = boottime_core::detect_install_edition_from_paths(exe_path, true);
    let request = boottime_core::build_update_apply_request(
        &release,
        edition,
        boottime_core::UpdateArch::current(),
        &target_dir,
        std::process::id(),
        true,
    )?;
    Ok(updater.apply_update_with_progress(&request, on_progress)?)
}

/// IPC handler for `open_external_url`.
pub fn open_external_url(
    updater: &dyn boottime_core::UpdateHost,
    url: String,
) -> Result<(), CommandError> {
    if !boottime_core::is_allowed_external_url(&url) {
        return Err(CommandError::Usage(format!(
            "unsupported external URL: {url}"
        )));
    }
    updater.open_external_url(&url)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use boottime_core::{
        BootEventRead, BootPhaseBreakdown, BootType, CoverageStatus, InMemoryHost, SlowdownKind,
        SlowdownPlacement, StartupItem, StartupScope, StartupSourceKind, StartupSourceResult,
        StartupState, StartupTier, StartupTrigger,
    };
    use chrono::TimeZone;

    fn make_boot(ts: DateTime<Utc>, boot_type: BootType, main_ms: u64, post_ms: u64) -> BootRecord {
        let total_ms = main_ms + post_ms;
        BootRecord {
            boot_id: BootRecord::deterministic_id(true, ts, ts),
            boot_start_utc: ts,
            recorded_at_utc: ts + Duration::seconds(60),
            start_known: true,
            boot_start_raw: Some(ts.to_rfc3339()),
            boot_type,
            is_degraded: post_ms > 20_000,
            degradation: None,
            firmware_ms: Some(4_200),
            phases: BootPhaseBreakdown {
                firmware_ms: Some(4_200),
                hiber_read_ms: None,
                kernel_init_ms: Some(1_100),
                driver_init_ms: Some(2_300),
                devices_init_ms: Some(900),
                prefetch_init_ms: Some(600),
                smss_init_ms: Some(700),
                winlogon_init_ms: Some(1_200),
                explorer_init_ms: Some(2_100),
                shell_startup_ms: Some(1_800),
                main_path_ms: main_ms,
                post_boot_ms: post_ms,
                total_ms,
                user_logon_wait_ms: 0,
            },
            startup_apps_count: 2,
        }
    }

    fn make_host() -> (InMemoryHost, BootRecord, BootRecord) {
        let t1 = Utc.with_ymd_and_hms(2026, 12, 20, 8, 0, 0).unwrap();
        let t2 = Utc.with_ymd_and_hms(2026, 12, 21, 8, 0, 0).unwrap();
        let b1 = make_boot(t1, BootType::Cold, 14_000, 18_000);
        let b2 = make_boot(t2, BootType::Cold, 13_500, 12_000);

        let slowdown = SlowdownItem {
            boot_start_raw: b1.boot_start_raw.clone().unwrap(),
            event_id: 101,
            kind: SlowdownKind::App,
            placement: SlowdownPlacement::Unknown,
            name: "ChatApp.exe".to_string(),
            friendly_name: Some("Chat App".to_string()),
            display_name: "Chat App (ChatApp.exe)".to_string(),
            total_ms: 4_500,
            degradation_ms: 3_100,
        };

        let toggleable = StartupItem {
            id: "run:chatapp".to_string(),
            name: "Chat App".to_string(),
            source_kind: StartupSourceKind::RegistryRun,
            tier: StartupTier::Default,
            scope: StartupScope::CurrentUser,
            state: StartupState::Enabled,
            control_capability: ControlCapability::Toggleable,
            location: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run".to_string(),
            command: r#""C:\Apps\ChatApp.exe" --minimized"#.to_string(),
            executable_path: Some(r"C:\Apps\ChatApp.exe".to_string()),
            exists: Some(true),
            publisher: Some("Example".to_string()),
            description: None,
            triggers: vec![StartupTrigger::Logon],
            requires_elevation: false,
            observed_delay_ms: None,
            observed_launch_ms: None,
        };

        let protected = StartupItem {
            id: "svc:defender".to_string(),
            name: "Security Service".to_string(),
            source_kind: StartupSourceKind::WindowsService,
            tier: StartupTier::Advanced,
            scope: StartupScope::Machine,
            state: StartupState::Enabled,
            control_capability: ControlCapability::SystemProtected,
            location: r"HKLM\SYSTEM\CurrentControlSet\Services\SecSvc".to_string(),
            command: r"C:\Windows\System32\secsvc.exe".to_string(),
            executable_path: Some(r"C:\Windows\System32\secsvc.exe".to_string()),
            exists: Some(true),
            publisher: Some("OS".to_string()),
            description: None,
            triggers: vec![StartupTrigger::Boot],
            requires_elevation: true,
            observed_delay_ms: None,
            observed_launch_ms: None,
        };

        let inventory = StartupInventory {
            scanned_at_utc: t1,
            include_advanced: true,
            sources: vec![
                StartupSourceResult {
                    source_id: "registry_run".to_string(),
                    source_kind: StartupSourceKind::RegistryRun,
                    tier: StartupTier::Default,
                    status: CoverageStatus::Complete,
                    items: vec![toggleable.clone()],
                    error_message: None,
                },
                StartupSourceResult {
                    source_id: "windows_service".to_string(),
                    source_kind: StartupSourceKind::WindowsService,
                    tier: StartupTier::Advanced,
                    status: CoverageStatus::Complete,
                    items: vec![protected.clone()],
                    error_message: None,
                },
            ],
            items: vec![toggleable, protected],
        };

        let host = InMemoryHost::new()
            .with_current_boot(CurrentBootInfo {
                last_boot_utc: t2 + Duration::hours(2),
                firmware_ms: Some(4_200),
                current_user_sid: "S-1-5-21-1001".to_string(),
            })
            .with_boot_events(BootEventRead::ok(vec![b1.clone(), b2.clone()]))
            .with_slowdowns(BootEventRead::ok(vec![slowdown]))
            .with_inventory(inventory)
            .with_acl_status(AclStatus {
                state: AclState::NotGranted,
                backup_exists: false,
                message: None,
            });

        (host, b1, b2)
    }

    #[test]
    fn overview_detail_ranking_and_export_round_trip() {
        let (host, b1, b2) = make_host();
        let store = HistoryStore::open_in_memory().unwrap();

        let overview = get_boot_overview(&host, &host, &store, "/tmp/history.db").unwrap();
        assert!(overview.pending_current_boot);
        assert_eq!(overview.firmware_ms, Some(4_200));
        assert_eq!(overview.stats.boot_count, 2);
        assert_eq!(overview.db_path, "/tmp/history.db");

        let boots = list_boots(&host, &store, Some(5)).unwrap();
        assert_eq!(boots.len(), 2);
        assert_eq!(boots[0].boot_id, b2.boot_id);

        let detail = get_boot_detail(&host, &store, Some(b1.boot_id.clone())).unwrap();
        assert_eq!(detail.slowdowns.len(), 1);
        assert!(detail.attribution.is_some());

        let ranking = get_slowdown_ranking(&host, &host, &store, Some(10), Some(5)).unwrap();
        assert_eq!(ranking.len(), 1);
        assert_eq!(
            ranking[0].linked_startup_item_id.as_deref(),
            Some("run:chatapp")
        );

        let exported = export_history_json(&host, &store).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&exported).unwrap();
        assert_eq!(parsed["stats"]["boot_count"], 2);
        assert_eq!(parsed["boots"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn toggle_refuses_protected_and_records_baseline_for_toggleable() {
        let (host, b1, b2) = make_host();
        let store = HistoryStore::open_in_memory().unwrap();

        let refused = toggle_startup_item(&host, &store, "svc:defender".to_string(), false, None);
        assert!(matches!(refused, Err(CommandError::Refused(_))));

        let result = toggle_startup_item(
            &host,
            &store,
            "run:chatapp".to_string(),
            false,
            Some("test disable".to_string()),
        )
        .unwrap();
        assert!(result.outcome.verified);
        assert_eq!(result.baseline.startup_item_id, "run:chatapp");
        assert_eq!(list_change_history(&store, Some(10)).unwrap().len(), 1);

        let cmp = compare_boots(
            &host,
            &store,
            Some(b1.boot_id),
            Some(b2.boot_id),
            None,
            None,
        )
        .unwrap();
        assert_eq!(cmp.before_boot_count, 1);
        assert_eq!(cmp.after_boot_count, 1);
    }

    #[test]
    fn acl_and_mcp_config_work_offline() {
        let (host, _, _) = make_host();
        let store = HistoryStore::open_in_memory().unwrap();
        assert_eq!(get_acl_status(&host).unwrap().state, AclState::NotGranted);
        assert_eq!(grant_acl(&host, &store).unwrap().state, AclState::Granted);
        assert_eq!(
            store.get_cached_acl_status().unwrap().unwrap().state,
            AclState::Granted
        );
        assert_eq!(
            restore_acl(&host, &store).unwrap().state,
            AclState::NotGranted
        );
        assert_eq!(
            store.get_cached_acl_status().unwrap().unwrap().state,
            AclState::NotGranted
        );

        let cfg = get_mcp_config(None).unwrap();
        assert_eq!(cfg.command, "boottime");
        assert_eq!(cfg.args, vec!["--mcp"]);
        assert_eq!(cfg.tools.len(), 7);
        let parsed: serde_json::Value = serde_json::from_str(&cfg.json_config).unwrap();
        assert_eq!(parsed["mcpServers"]["boottime"]["command"], "boottime");

        // Ensure root BootTime.exe alone falls back to "boottime", while bin/boottime.exe is resolved.
        let tmp = std::env::temp_dir().join(format!(
            "boottime-mcp-cfg-test-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("BootTime.exe"), b"gui").unwrap();
        let cfg_root_only = get_mcp_config(Some(&tmp)).unwrap();
        assert_eq!(cfg_root_only.command, "boottime");

        let bin_dir = tmp.join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let cli_path = bin_dir.join("boottime.exe");
        std::fs::write(&cli_path, b"cli").unwrap();
        let cfg_with_bin = get_mcp_config(Some(&tmp)).unwrap();
        assert_eq!(cfg_with_bin.command, cli_path.to_string_lossy().as_ref());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn background_settings_notifications_identity_and_uri_guard_work_offline() {
        let (host, _, _) = make_host();
        let store = HistoryStore::open_in_memory().unwrap();

        let initial = get_background_settings(&host, &store).unwrap();
        assert!(!initial.startup_task_enabled);
        assert!(initial.post_boot_notify_enabled);
        assert!(!initial.effective_post_boot_notify);

        let enabled =
            set_startup_task_enabled(&host, &store, r"C:\Apps\BootTime.exe", true).unwrap();
        assert!(enabled.startup_task_enabled);
        assert!(enabled.effective_post_boot_notify);
        assert!(enabled.windows_app_identity_registered);

        let notify_off = set_post_boot_notify_enabled(&host, &store, false).unwrap();
        assert!(notify_off.startup_task_enabled);
        assert!(!notify_off.post_boot_notify_enabled);
        assert!(!notify_off.effective_post_boot_notify);

        set_post_boot_notify_enabled(&host, &store, true).unwrap();
        let hib_on =
            set_hibernate_notify_enabled(&host, &store, r"C:\Apps\BootTime.exe", true).unwrap();
        assert!(hib_on.hibernate_notify_enabled);
        assert!(hib_on.effective_hibernate_notify);
        assert_eq!(
            hib_on.hibernate_task_registration,
            boottime_core::StartupRegistrationState::Enabled
        );

        let parent_off =
            set_startup_task_enabled(&host, &store, r"C:\Apps\BootTime.exe", false).unwrap();
        assert!(!parent_off.startup_task_enabled);
        assert!(parent_off.post_boot_notify_enabled);
        assert!(!parent_off.effective_post_boot_notify);
        assert!(parent_off.hibernate_notify_enabled);
        assert!(!parent_off.effective_hibernate_notify);
        assert_eq!(
            parent_off.hibernate_task_registration,
            boottime_core::StartupRegistrationState::NotRegistered
        );

        // Re-enabling parent restores the scheduled task automatically when preference is true.
        let parent_restored =
            set_startup_task_enabled(&host, &store, r"C:\Apps\BootTime.exe", true).unwrap();
        assert!(parent_restored.effective_hibernate_notify);
        let hib_off =
            set_hibernate_notify_enabled(&host, &store, r"C:\Apps\BootTime.exe", false).unwrap();
        assert!(!hib_off.hibernate_notify_enabled);
        assert!(!hib_off.effective_hibernate_notify);
        assert_eq!(
            hib_off.hibernate_task_registration,
            boottime_core::StartupRegistrationState::NotRegistered
        );
        let _ = set_startup_task_enabled(&host, &store, r"C:\Apps\BootTime.exe", false).unwrap();

        assert!(set_preferred_language(&store, "   ".to_string()).is_err());
        set_preferred_language(&store, "zh-CN".to_string()).unwrap();
        assert_eq!(
            store.get_preferred_language().unwrap().as_deref(),
            Some("zh-CN")
        );

        let repaired = repair_windows_identity(&host, &store, r"C:\Apps\BootTime.exe").unwrap();
        assert!(repaired.windows_app_identity_registered);

        // Test notification with real boots from host.
        send_test_boot_notification(&host, &host, &store, r"C:\Apps\BootTime.exe", None).unwrap();
        assert_eq!(host.sent_notifications().len(), 1);
        assert!(host.sent_notifications()[0].title.contains("开机完成"));

        // Test notification with empty store falls back to sample record.
        let empty_host = InMemoryHost::new();
        let empty_store = HistoryStore::open_in_memory().unwrap();
        send_test_boot_notification(
            &empty_host,
            &empty_host,
            &empty_store,
            r"C:\Apps\BootTime.exe",
            Some("en-US".to_string()),
        )
        .unwrap();
        assert_eq!(empty_host.sent_notifications().len(), 1);
        assert!(empty_host.sent_notifications()[0]
            .title
            .contains("Boot complete"));

        // URI allowlist.
        assert!(open_windows_settings(&host, "ms-settings:startupapps".to_string()).is_ok());
        assert!(open_windows_settings(&host, "ms-settings:notifications".to_string()).is_ok());
        assert!(open_windows_settings(&host, "ms-settings:colors".to_string()).is_ok());
        assert!(open_windows_settings(&host, "https://example.com".to_string()).is_err());
        assert_eq!(host.opened_settings_uris().len(), 3);

        // System appearance (Windows 10 hidden vs Windows 11 synced).
        assert!(!get_system_appearance(&host).supports_system_accent);
        let win11_host =
            InMemoryHost::new().with_system_appearance(boottime_core::SystemAppearance {
                supports_system_accent: true,
                windows_build: Some(22631),
                accent_hex: Some("#6b69d6".to_string()),
                accent_light_hex: Some("#5452b8".to_string()),
                accent_dark_hex: Some("#9c9aff".to_string()),
            });
        let win11 = get_system_appearance(&win11_host);
        assert!(win11.supports_system_accent);
        assert_eq!(win11.accent_hex.as_deref(), Some("#6b69d6"));
    }

    #[test]
    fn update_ipc_handlers_and_external_url_allowlist_work_offline() {
        let release = boottime_core::ReleaseInfo {
            tag_name: "v3.5.0".to_string(),
            version: "3.5.0".to_string(),
            name: "BootTime 3.5.0".to_string(),
            body: "## Highlights\n- New updater".to_string(),
            html_url: "https://github.com/uGoSPA/BootTime/releases/tag/v3.5.0".to_string(),
            published_at: Some("2026-12-30T08:00:00Z".to_string()),
            prerelease: false,
            assets: vec![
                boottime_core::ReleaseAsset {
                    name: "BootTime_3.5.0_x64-setup.exe".to_string(),
                    download_url: "https://github.com/uGoSPA/BootTime/releases/download/v3.5.0/BootTime_3.5.0_x64-setup.exe".to_string(),
                    size: 9_000_000,
                },
                boottime_core::ReleaseAsset {
                    name: "BootTime_3.5.0_x64-portable.zip".to_string(),
                    download_url: "https://github.com/uGoSPA/BootTime/releases/download/v3.5.0/BootTime_3.5.0_x64-portable.zip".to_string(),
                    size: 8_000_000,
                },
                boottime_core::ReleaseAsset {
                    name: "BootTime_3.5.0_arm64-setup.exe".to_string(),
                    download_url: "https://github.com/uGoSPA/BootTime/releases/download/v3.5.0/BootTime_3.5.0_arm64-setup.exe".to_string(),
                    size: 9_000_000,
                },
                boottime_core::ReleaseAsset {
                    name: "BootTime_3.5.0_arm64-portable.zip".to_string(),
                    download_url: "https://github.com/uGoSPA/BootTime/releases/download/v3.5.0/BootTime_3.5.0_arm64-portable.zip".to_string(),
                    size: 8_000_000,
                },
                boottime_core::ReleaseAsset {
                    name: "SHA256SUMS.txt".to_string(),
                    download_url: "https://github.com/uGoSPA/BootTime/releases/download/v3.5.0/SHA256SUMS.txt".to_string(),
                    size: 512,
                },
            ],
        };

        let host = InMemoryHost::new().with_latest_release(release.clone());
        let store = HistoryStore::open_in_memory().unwrap();

        let tmp = std::env::temp_dir().join(format!(
            "boottime-cmd-upd-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&tmp).unwrap();
        let gui_exe = tmp.join("BootTime.exe");
        std::fs::write(&gui_exe, b"gui").unwrap();

        let s_portable = get_update_settings(&store, "3.4.0", &gui_exe).unwrap();
        assert_eq!(
            s_portable.edition,
            boottime_core::InstallEdition::FullPortable
        );
        assert!(s_portable.auto_check_updates);

        std::fs::write(tmp.join("uninstall.exe"), b"u").unwrap();
        let s_nsis = get_update_settings(&store, "3.4.0", &gui_exe).unwrap();
        assert_eq!(s_nsis.edition, boottime_core::InstallEdition::FullInstalled);

        let check = check_for_updates(&host, &store, "3.4.0", &gui_exe).unwrap();
        assert!(check.update_available);
        assert!(check.should_notify);
        assert!(store.get_last_update_check_utc().unwrap().is_some());

        let skipped =
            skip_update_version(&store, "3.4.0", &gui_exe, Some("v3.5.0".to_string())).unwrap();
        assert_eq!(skipped.skipped_version.as_deref(), Some("3.5.0"));
        let check_skipped = check_for_updates(&host, &store, "3.4.0", &gui_exe).unwrap();
        assert!(check_skipped.is_skipped);
        assert!(!check_skipped.should_notify);

        let off = set_auto_check_updates(&store, "3.4.0", &gui_exe, false).unwrap();
        assert!(!off.auto_check_updates);

        let mut stages = Vec::new();
        let outcome = apply_update_with_progress(&host, &gui_exe, release, &mut |p| {
            stages.push(p.stage);
        })
        .unwrap();
        assert!(outcome.requires_restart);
        assert_eq!(outcome.applied_version, "3.5.0");
        assert_eq!(host.applied_updates().len(), 1);
        assert_eq!(
            stages.first(),
            Some(&boottime_core::UpdateProgressStage::Preparing)
        );
        assert_eq!(
            stages.last(),
            Some(&boottime_core::UpdateProgressStage::Completed)
        );
        assert!(stages.contains(&boottime_core::UpdateProgressStage::DownloadingAsset));
        assert!(stages.contains(&boottime_core::UpdateProgressStage::Launching));

        assert!(open_external_url(
            &host,
            "https://github.com/uGoSPA/BootTime/releases".to_string()
        )
        .is_ok());
        assert!(open_external_url(&host, "https://example.com".to_string()).is_err());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn admin_launch_and_wpn_repair_commands_work_offline() {
        let store = HistoryStore::open_in_memory().unwrap();
        let host = InMemoryHost::new();

        let s_default = get_background_settings(&host, &store).unwrap();
        assert!(!s_default.is_elevated);
        assert!(!s_default.always_run_as_admin);

        let s_enabled = set_always_run_as_admin(&host, &store, true).unwrap();
        assert!(s_enabled.always_run_as_admin);
        assert!(store.get_always_run_as_admin().unwrap());

        let s_repaired = repair_windows_identity(&host, &store, r"C:\Apps\BootTime.exe").unwrap();
        assert!(s_repaired.windows_app_identity_registered);
        assert_eq!(host.wpn_prime_count(), 1);
        assert!(store.get_wpn_handler_primed().unwrap());

        let launched = relaunch_as_admin(&host, r"C:\Apps\BootTime.exe").unwrap();
        assert!(launched);
        assert_eq!(
            host.relaunch_admin_calls(),
            vec![(r"C:\Apps\BootTime.exe".to_string(), Vec::new())]
        );

        let elevated_host = InMemoryHost::new().with_elevated(true);
        let skipped = relaunch_as_admin(&elevated_host, r"C:\Apps\BootTime.exe").unwrap();
        assert!(!skipped);
        assert!(elevated_host.relaunch_admin_calls().is_empty());

        let cancelled_host = InMemoryHost::new().with_relaunch_admin_error("UAC cancelled");
        let err = relaunch_as_admin(&cancelled_host, r"C:\Apps\BootTime.exe").unwrap_err();
        assert!(err.to_string().contains("UAC cancelled"));
    }

    #[test]
    fn cached_and_live_dashboard_round_trip_without_polluting_snapshots() {
        let store = HistoryStore::open_in_memory().unwrap();
        let empty = get_cached_dashboard(&store, "test.db").unwrap();
        assert!(empty.from_cache);
        assert!(!empty.has_cached_data);
        assert!(empty.boots.is_empty());

        let b1 = make_boot(
            Utc.with_ymd_and_hms(2026, 12, 30, 8, 0, 0).unwrap(),
            BootType::Cold,
            12_000,
            10_000,
        );
        let inv = StartupInventory {
            scanned_at_utc: b1.recorded_at_utc,
            include_advanced: true,
            sources: Vec::new(),
            items: Vec::new(),
        };
        let host = InMemoryHost::new()
            .with_boot_events(BootEventRead::ok(vec![b1.clone()]))
            .with_inventory(inv);

        let mut stages = Vec::new();
        let collected = collect_live_dashboard_with_progress(&host, &host, &host, &mut |p| {
            stages.push(p.stage);
        });
        assert_eq!(
            stages,
            vec![
                "opening_db",
                "checking_access",
                "reading_telemetry",
                "scanning_startup",
                "correlating"
            ]
        );

        let live = persist_and_build_live_dashboard(collected, &store, "test.db").unwrap();
        assert!(!live.from_cache);
        assert!(live.has_cached_data);
        assert_eq!(live.boots.len(), 1);
        assert_eq!(live.overview.stats.snapshot_count, 0);
        assert!(live.inventory.as_ref().is_some_and(|i| i.include_advanced));

        let cached = get_cached_dashboard(&store, "test.db").unwrap();
        assert!(cached.from_cache);
        assert!(cached.has_cached_data);
        assert_eq!(cached.boots.len(), 1);
        assert!(cached
            .inventory
            .as_ref()
            .is_some_and(|i| i.include_advanced));
    }

    #[test]
    fn export_history_to_dir_writes_valid_json_and_avoids_overwrite() {
        let (host, _, _) = make_host();
        let store = HistoryStore::open_in_memory().unwrap();
        let dir = std::env::temp_dir().join(format!("boottime-export-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let first =
            export_history_to_dir(&host, &store, &dir, "boottime-history-20261230-120000").unwrap();
        assert_eq!(first.file_name, "boottime-history-20261230-120000.json");
        assert_eq!(first.boot_count, 2);
        let content = std::fs::read_to_string(&first.path).unwrap();
        assert_eq!(content.len(), first.bytes);
        let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(parsed["boots"].as_array().unwrap().len(), 2);

        let second =
            export_history_to_dir(&host, &store, &dir, "boottime-history-20261230-120000").unwrap();
        assert_eq!(second.file_name, "boottime-history-20261230-120000-2.json");
        assert_ne!(first.path, second.path);

        assert!(reveal_exported_file(first.path.clone()).is_ok());
        assert!(reveal_exported_file(dir.join("evil.txt").to_string_lossy().into_owned()).is_err());

        let log_path = dir.join("boottime.log");
        boottime_storage::append_log_to(&log_path, "info", "test", "hello diagnostic");
        let exported_log = export_logs_to_dir(
            &log_path,
            &dir,
            "boottime-logs-20261230-120000",
            "3.6.2",
            false,
        )
        .unwrap();
        assert_eq!(exported_log.file_name, "boottime-logs-20261230-120000.log");
        assert!(exported_log.bytes > 0);
        assert!(exported_log.line_count >= 6);
        let log_content = std::fs::read_to_string(&exported_log.path).unwrap();
        assert!(log_content.contains("Version: v3.6.2"));
        assert!(log_content.contains("hello diagnostic"));
        assert!(reveal_exported_file(exported_log.path.clone()).is_ok());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn startup_items_correlate_slowdowns_from_recent_older_boots_matching_ranking() {
        let store = HistoryStore::open_in_memory().unwrap();
        let older_boot = make_boot(
            Utc.with_ymd_and_hms(2026, 12, 28, 19, 57, 58).unwrap(),
            BootType::Cold,
            25_000,
            30_000,
        );
        let latest_boot = make_boot(
            Utc.with_ymd_and_hms(2026, 12, 30, 14, 6, 55).unwrap(),
            BootType::Cold,
            20_000,
            18_000,
        );

        let clip_slowdown = SlowdownItem {
            boot_start_raw: older_boot.boot_start_raw.clone().unwrap(),
            event_id: 101,
            kind: boottime_core::SlowdownKind::App,
            placement: boottime_core::SlowdownPlacement::Unknown,
            name: "ClipRenew.exe".to_string(),
            friendly_name: Some("Acquire License From Store".to_string()),
            display_name: "Acquire License From Store (ClipRenew.exe)".to_string(),
            total_ms: 25_400,
            degradation_ms: 20_400,
        };

        let clip_item = StartupItem {
            id: "task:cliprenew".to_string(),
            name: "ClipRenew".to_string(),
            publisher: Some("Microsoft".to_string()),
            description: None,
            source_kind: StartupSourceKind::ScheduledTask,
            location: r"\Microsoft\Windows\Clip\ClipRenew".to_string(),
            scope: StartupScope::Machine,
            tier: StartupTier::Advanced,
            state: StartupState::Enabled,
            triggers: vec![StartupTrigger::Logon],
            command: r"C:\Windows\System32\ClipRenew.exe".to_string(),
            executable_path: Some(r"C:\Windows\System32\ClipRenew.exe".to_string()),
            exists: Some(true),
            control_capability: ControlCapability::ElevationRequired,
            requires_elevation: true,
            observed_delay_ms: None,
            observed_launch_ms: None,
        };

        let inv = StartupInventory {
            scanned_at_utc: latest_boot.recorded_at_utc,
            include_advanced: true,
            sources: Vec::new(),
            items: vec![clip_item],
        };

        // Latest boot has ZERO slowdowns; only `older_boot` has ClipRenew.exe (20400 ms).
        let host = InMemoryHost::new()
            .with_boot_events(BootEventRead::ok(vec![latest_boot, older_boot]))
            .with_slowdowns(BootEventRead::ok(vec![clip_slowdown]))
            .with_inventory(inv);

        let collected = collect_live_dashboard_with_progress(&host, &host, &host, &mut |_| {});
        let live = persist_and_build_live_dashboard(collected, &store, "test.db").unwrap();

        // Ranking links ClipRenew.exe -> task:cliprenew...
        assert_eq!(live.ranking.len(), 1);
        assert_eq!(
            live.ranking[0].linked_startup_item_id.as_deref(),
            Some("task:cliprenew")
        );
        // ...and Startup Manager inventory ALSO displays observed_delay_ms = 20400 ms!
        let live_clip = live
            .inventory
            .as_ref()
            .unwrap()
            .items
            .iter()
            .find(|i| i.id == "task:cliprenew")
            .unwrap();
        assert_eq!(live_clip.observed_delay_ms, Some(20_400));

        // Direct `list_startup_items` RPC and `get_cached_dashboard` also agree.
        let listed = list_startup_items(&host, &host, &store, Some(true)).unwrap();
        let listed_clip = listed
            .items
            .iter()
            .find(|i| i.id == "task:cliprenew")
            .unwrap();
        assert_eq!(listed_clip.observed_delay_ms, Some(20_400));

        let cached = get_cached_dashboard(&store, "test.db").unwrap();
        let cached_clip = cached
            .inventory
            .as_ref()
            .unwrap()
            .items
            .iter()
            .find(|i| i.id == "task:cliprenew")
            .unwrap();
        assert_eq!(cached_clip.observed_delay_ms, Some(20_400));
    }
}
