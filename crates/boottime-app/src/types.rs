use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use boottime_core::{
    AclState, AclStatus, BootRecord, ChangeBaseline, CurrentBootInfo, PhaseWaterfallEntry,
    ReadStatus, SlowdownItem, SlowdownRankingEntry, StartupAttribution, StartupInventory,
    StartupItem, ToggleOutcome,
};
use boottime_storage::HistoryStats;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Exact 7 strictly read-only MCP tool names exposed by `boottime --mcp` and `skills/boottime/SKILL.md`.
pub const MCP_READ_ONLY_TOOLS: &[&str] = &[
    "get_boot_overview",
    "list_boots",
    "get_boot_detail",
    "compare_boots",
    "get_slowdown_ranking",
    "list_startup_items",
    "list_change_history",
];

/// Controls whether read queries use archived SQLite data first or sync fresh OS telemetry first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncPolicy {
    /// Return archived SQLite data directly when present; sync telemetry only on cache miss.
    CacheFirst,
    /// Always run an incremental telemetry sync before reading from SQLite.
    SyncBeforeRead,
}

/// Environment paths and metadata passed into [`crate::BootTimeApp`].
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub db_path: String,
    pub exe_path: String,
    /// Optional GUI executable path used for startup/hibernate/identity registration when invoked
    /// from the CLI binary (`boottime.exe`). Defaults to `exe_path` when `None`.
    pub gui_exe_path: Option<String>,
    pub exe_dir: Option<PathBuf>,
    pub icon_png_path: Option<PathBuf>,
    pub embedded_icon_png: Option<&'static [u8]>,
    pub app_version: String,
}

impl AppPaths {
    pub fn gui_exe_path(&self) -> &str {
        self.gui_exe_path.as_deref().unwrap_or(&self.exe_path)
    }
}

impl Default for AppPaths {
    fn default() -> Self {
        Self {
            db_path: ":memory:".to_string(),
            exe_path: "BootTime.exe".to_string(),
            gui_exe_path: None,
            exe_dir: None,
            icon_png_path: None,
            embedded_icon_png: None,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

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

/// Canonical boot overview payload shared across GUI, CLI, and MCP adapters.
#[derive(Debug, Clone)]
pub struct BootOverviewData {
    pub current_boot: Option<CurrentBootInfo>,
    pub firmware_ms: Option<u64>,
    pub pending_current_boot: bool,
    pub boot_read_status: ReadStatus,
    pub boot_read_error: Option<String>,
    pub acl: Option<AclStatus>,
    pub acl_error: Option<String>,
    pub stats: HistoryStats,
    pub latest_boot: Option<BootRecord>,
    pub db_path: String,
}

impl BootOverviewData {
    /// Returns the ACL status, synthesizing `AclState::Unknown` when checking ACL failed.
    pub fn acl_or_unknown(&self) -> AclStatus {
        self.acl.clone().unwrap_or_else(|| AclStatus {
            state: AclState::Unknown,
            backup_exists: false,
            message: self.acl_error.clone(),
        })
    }
}

/// Canonical single-boot detail payload including precomputed Boot Phase waterfall.
#[derive(Debug, Clone)]
pub struct BootDetailData {
    pub boot: BootRecord,
    pub phases: Vec<PhaseWaterfallEntry>,
    pub slowdowns: Vec<SlowdownItem>,
    pub attribution: Option<StartupAttribution>,
}

/// Combined dashboard snapshot returned by cache-first load and parallel live refresh.
#[derive(Debug, Clone)]
pub struct DashboardSnapshot {
    pub from_cache: bool,
    pub has_cached_data: bool,
    pub overview: BootOverviewData,
    pub boots: Vec<BootRecord>,
    pub ranking: Vec<SlowdownRankingEntry>,
    pub baselines: Vec<ChangeBaseline>,
    pub inventory: Option<StartupInventory>,
}

/// Progress update emitted during live dashboard refresh.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadProgress {
    pub stage: String,
    pub percent: u8,
}

/// Canonical result of safely toggling a Startup Item and recording its Change Baseline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToggleStartupResult {
    pub item: StartupItem,
    pub outcome: ToggleOutcome,
    pub baseline: ChangeBaseline,
}

/// MCP client setup payload rendered by GUI Settings & AI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpConfig {
    pub command: String,
    pub args: Vec<String>,
    pub json_config: String,
    pub ai_prompt: String,
    pub tools: Vec<String>,
}

/// JSON export envelope for local history archives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryExportPayload {
    pub exported_at_utc: DateTime<Utc>,
    pub stats: HistoryStats,
    pub boots: Vec<BootRecord>,
    pub slowdowns_by_boot: BTreeMap<String, Vec<SlowdownItem>>,
    pub baselines: Vec<ChangeBaseline>,
    pub latest_startup_snapshot: Option<StartupInventory>,
}

/// Metadata returned after writing a history JSON archive to disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportHistoryResult {
    pub path: String,
    pub file_name: String,
    pub bytes: usize,
    pub boot_count: usize,
}

/// Metadata returned after writing a diagnostic log bundle to disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportLogResult {
    pub path: String,
    pub file_name: String,
    pub bytes: usize,
    pub line_count: usize,
}

/// Execution mode for the one-shot silent background runner (`--post-boot` vs `--post-resume`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostRunMode {
    /// Post-boot startup check triggered at logon (`--post-boot`).
    Boot,
    /// Opt-in hibernate resume check triggered by Task Scheduler (`--post-resume`).
    HibernateResume,
}

/// Polling timing configuration for the one-shot background runner.
#[derive(Debug, Clone, Copy)]
pub struct PostRunConfig {
    pub initial_delay: Duration,
    pub poll_interval: Duration,
    pub max_attempts: usize,
    pub settle_duration: Duration,
}

impl Default for PostRunConfig {
    fn default() -> Self {
        Self::boot()
    }
}

impl PostRunConfig {
    /// Standard polling profile for `--post-boot` while waiting for Event 100 to finalize.
    pub fn boot() -> Self {
        Self {
            initial_delay: Duration::from_secs(15),
            poll_interval: Duration::from_secs(20),
            max_attempts: 9,
            settle_duration: Duration::from_secs(3),
        }
    }

    /// Shorter polling profile for `--post-resume` because `Power-Troubleshooter` Event 1 is
    /// already written to the `System` log by the time Task Scheduler fires the trigger.
    pub fn hibernate_resume() -> Self {
        Self {
            initial_delay: Duration::from_secs(2),
            poll_interval: Duration::from_secs(3),
            max_attempts: 5,
            settle_duration: Duration::from_secs(3),
        }
    }
}
