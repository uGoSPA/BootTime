use boottime_core::{
    resolve_boot_startup_default, BootRecord, BootTelemetryHost, CurrentBootInfo, ReadStatus,
    SlowdownItem,
};
use boottime_storage::HistoryStore;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::CliError;

/// Summary of an on-demand incremental sync from a `BootTelemetryHost` into `HistoryStore`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncReport {
    pub boot_read_status: ReadStatus,
    pub boot_error: Option<String>,
    pub slowdown_read_status: ReadStatus,
    pub shell_core_status: ReadStatus,
    pub shell_oldest_utc: Option<DateTime<Utc>>,
    pub synced_boots: usize,
    pub synced_slowdowns: usize,
    pub current_boot: Option<CurrentBootInfo>,
    pub current_boot_pending: bool,
}

impl SyncReport {
    pub fn access_denied(&self) -> bool {
        self.boot_read_status == ReadStatus::AccessDenied
    }
}

/// Returns true when the currently running OS session is newer than the newest recorded Event 100.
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

/// Incrementally archives recent boots, slowdowns, and Shell-Core startup attribution into
/// `HistoryStore`, tolerating `AccessDenied`, `Empty`, and `Error` reads gracefully.
pub fn sync_host_to_store(
    telemetry: &dyn BootTelemetryHost,
    store: &HistoryStore,
    max_boots: usize,
) -> Result<SyncReport, CliError> {
    let current_boot = telemetry.current_boot_info().ok();
    let boot_read = telemetry.read_boot_events(max_boots);

    let mut report = SyncReport {
        boot_read_status: boot_read.status,
        boot_error: boot_read.error_message.clone(),
        slowdown_read_status: ReadStatus::Empty,
        shell_core_status: ReadStatus::Empty,
        shell_oldest_utc: None,
        synced_boots: 0,
        synced_slowdowns: 0,
        current_boot: current_boot.clone(),
        current_boot_pending: false,
    };

    if boot_read.items.is_empty() {
        let cached_latest = store.list_boots(1)?.into_iter().next();
        report.current_boot_pending =
            is_current_boot_pending(current_boot.as_ref(), cached_latest.as_ref());
        return Ok(report);
    }

    let mut boots = boot_read.items;
    boots.sort_by_key(|a| std::cmp::Reverse(a.boot_start_utc));

    for boot in &boots {
        store.upsert_boot(boot)?;
        report.synced_boots += 1;
    }

    report.current_boot_pending = is_current_boot_pending(current_boot.as_ref(), boots.first());

    let oldest_start = boots
        .iter()
        .map(|b| b.boot_start_utc)
        .min()
        .unwrap_or_else(Utc::now);

    let slowdown_read = telemetry.read_slowdown_events(oldest_start);
    report.slowdown_read_status = slowdown_read.status;
    let slowdowns: Vec<SlowdownItem> = slowdown_read.items;

    let shell_snapshot = telemetry.read_shell_core_snapshot(oldest_start);
    report.shell_core_status = shell_snapshot.status;
    report.shell_oldest_utc = shell_snapshot.oldest_utc;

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
                report.synced_slowdowns += matching_slowdowns.len();
            }
        }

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
        store.upsert_attribution(&boot.boot_id, &attribution)?;
    }

    Ok(report)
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
