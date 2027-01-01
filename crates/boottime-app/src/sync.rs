use boottime_core::{
    correlate_startup_inventory, rank_slowdowns, resolve_boot_startup_default, BootRecord,
    BootTelemetryHost, CurrentBootInfo, ReadStatus, ShellCoreSnapshot, SlowdownItem,
    SlowdownRankingEntry, StartupInventory, StartupItem,
};
use boottime_storage::{BootTelemetryEntry, HistoryStore};
use chrono::{DateTime, Utc};

use crate::error::AppError;
use crate::types::SyncReport;

pub(crate) const DEFAULT_DASHBOARD_RANKING_BOOTS: usize = 12;
pub(crate) const DEFAULT_DASHBOARD_RANKING_TOP: usize = 15;
pub(crate) const DEFAULT_STARTUP_CORRELATION_BOOTS: usize = 20;

/// Returns true when the currently running OS session is newer than the newest finalized
/// [`BootRecord`].
pub fn is_current_boot_pending(
    current: Option<&CurrentBootInfo>,
    latest_boot: Option<&BootRecord>,
) -> bool {
    match (current, latest_boot) {
        (Some(cur), Some(latest)) => cur.last_boot_utc > latest.recorded_at_utc,
        (Some(_), None) => true,
        _ => false,
    }
}

pub(crate) fn slowdown_matches_boot(slowdown: &SlowdownItem, boot: &BootRecord) -> bool {
    if let Some(raw) = &boot.boot_start_raw {
        if slowdown.boot_start_raw == *raw {
            return true;
        }
    }
    DateTime::parse_from_rfc3339(&slowdown.boot_start_raw)
        .map(|dt| dt.with_timezone(&Utc) == boot.boot_start_utc)
        .unwrap_or(false)
}

/// Raw telemetry batch fetched outside the SQLite mutex before archival persistence.
pub(crate) struct TelemetryBundle {
    pub current_boot: Option<CurrentBootInfo>,
    pub boot_read_status: ReadStatus,
    pub boot_error: Option<String>,
    pub boots: Vec<BootRecord>,
    pub slowdown_status: ReadStatus,
    pub slowdowns: Vec<SlowdownItem>,
    pub shell_snapshot: ShellCoreSnapshot,
}

/// Fetches recent boot events, slowdowns, and Shell-Core snapshot from `telemetry` without holding
/// any database lock.
pub(crate) fn fetch_telemetry_bundle(
    telemetry: &dyn BootTelemetryHost,
    max_boots: usize,
) -> TelemetryBundle {
    let current_boot = telemetry.current_boot_info().ok();
    let boot_read = telemetry.read_boot_events(max_boots);
    let mut boots = boot_read.items;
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

    TelemetryBundle {
        current_boot,
        boot_read_status: boot_read.status,
        boot_error: boot_read.error_message,
        boots,
        slowdown_status,
        slowdowns,
        shell_snapshot,
    }
}

/// Persists a fetched [`TelemetryBundle`] into `HistoryStore`, returning a [`SyncReport`].
///
/// This is the single canonical archival write path shared by GUI, CLI, MCP, live dashboard
/// refresh, and post-boot/post-resume workers.
pub(crate) fn persist_telemetry_bundle(
    bundle: TelemetryBundle,
    store: &HistoryStore,
) -> Result<SyncReport, AppError> {
    let TelemetryBundle {
        current_boot,
        boot_read_status,
        boot_error,
        boots,
        slowdown_status,
        slowdowns,
        shell_snapshot,
    } = bundle;

    let mut report = SyncReport {
        boot_read_status,
        boot_error,
        slowdown_read_status: slowdown_status,
        shell_core_status: shell_snapshot.status,
        shell_oldest_utc: shell_snapshot.oldest_utc,
        synced_boots: 0,
        synced_slowdowns: 0,
        current_boot: current_boot.clone(),
        current_boot_pending: false,
    };

    if boots.is_empty() {
        let cached_latest = store.list_boots(1)?.into_iter().next();
        report.current_boot_pending =
            is_current_boot_pending(current_boot.as_ref(), cached_latest.as_ref());
        return Ok(report);
    }

    report.current_boot_pending = is_current_boot_pending(current_boot.as_ref(), boots.first());

    let user_sid = current_boot
        .as_ref()
        .map(|c| c.current_user_sid.as_str())
        .unwrap_or("");

    let mut entries = Vec::with_capacity(boots.len());
    for (i, boot) in boots.iter().enumerate() {
        let matching_slowdowns = if slowdown_status == ReadStatus::Ok || !slowdowns.is_empty() {
            let matching: Vec<SlowdownItem> = slowdowns
                .iter()
                .filter(|s| slowdown_matches_boot(s, boot))
                .cloned()
                .collect();
            if matching.is_empty() {
                None
            } else {
                Some(matching)
            }
        } else {
            None
        };

        let next_boot_utc = if i > 0 {
            boots[i - 1].boot_start_utc
        } else if report.current_boot_pending {
            current_boot
                .as_ref()
                .map(|c| c.last_boot_utc)
                .unwrap_or(DateTime::<Utc>::MAX_UTC)
        } else {
            DateTime::<Utc>::MAX_UTC
        };

        let attribution =
            resolve_boot_startup_default(boot, next_boot_utc, &shell_snapshot, user_sid);

        entries.push(BootTelemetryEntry {
            boot: boot.clone(),
            slowdowns: matching_slowdowns,
            attribution: Some(attribution),
        });
    }

    let batch = store.ingest_telemetry_batch(&entries)?;
    report.synced_boots = batch.boots_upserted;
    report.synced_slowdowns = batch.slowdowns_written;

    Ok(report)
}

/// Correlates startup items across recent boots (newest-first) so items appearing in the
/// multi-boot Overview slowdown ranking always display their observed delay in Startup Manager
/// and CLI `startup list`, and Run-key launch durations remain populated even if the latest boot
/// was a Hibernate Resume or lacked Shell-Core events.
pub(crate) fn correlate_inventory_with_recent_boots(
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

pub(crate) fn compute_dashboard_ranking_from_store(
    store: &HistoryStore,
    boots: &[BootRecord],
    startup_items: &[StartupItem],
) -> Result<Vec<SlowdownRankingEntry>, AppError> {
    let sample_len = boots.len().min(DEFAULT_DASHBOARD_RANKING_BOOTS);
    let mut all_slowdowns = Vec::new();
    for boot in boots.iter().take(sample_len) {
        all_slowdowns.extend(store.get_slowdowns(&boot.boot_id)?);
    }
    let mut ranked = rank_slowdowns(&all_slowdowns, sample_len, startup_items);
    ranked.truncate(DEFAULT_DASHBOARD_RANKING_TOP);
    Ok(ranked)
}
