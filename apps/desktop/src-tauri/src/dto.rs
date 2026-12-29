use std::collections::BTreeMap;

use boottime_core::{
    AclStatus, BootRecord, ChangeBaseline, CurrentBootInfo, SlowdownItem, StartupAttribution,
    StartupInventory, ToggleOutcome,
};
use boottime_storage::HistoryStats;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Summary payload returned by the `get_boot_overview` IPC command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootOverviewDto {
    pub current_boot: Option<CurrentBootInfo>,
    pub firmware_ms: Option<u64>,
    pub pending_current_boot: bool,
    pub acl: AclStatus,
    pub stats: HistoryStats,
    pub latest_boot: Option<BootRecord>,
    pub db_path: String,
}

/// Detailed payload returned by the `get_boot_detail` IPC command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootDetailDto {
    pub boot: BootRecord,
    pub slowdowns: Vec<SlowdownItem>,
    pub attribution: Option<StartupAttribution>,
}

/// Result payload returned by the `toggle_startup_item` IPC command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToggleResultDto {
    pub outcome: ToggleOutcome,
    pub baseline: ChangeBaseline,
}

/// MCP client setup payload returned by the `get_mcp_config` IPC command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpConfigDto {
    pub command: String,
    pub args: Vec<String>,
    pub json_config: String,
    pub ai_prompt: String,
    pub tools: Vec<String>,
}

/// Pretty-JSON export envelope returned by the `export_history_json` IPC command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryExportDto {
    pub exported_at_utc: DateTime<Utc>,
    pub stats: HistoryStats,
    pub boots: Vec<BootRecord>,
    pub slowdowns_by_boot: BTreeMap<String, Vec<SlowdownItem>>,
    pub baselines: Vec<ChangeBaseline>,
    pub latest_startup_snapshot: Option<StartupInventory>,
}
