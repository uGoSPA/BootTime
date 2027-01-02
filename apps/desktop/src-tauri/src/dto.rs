use boottime_app::{
    BootDetailData, BootOverviewData, DashboardSnapshot, ExportHistoryResult, ExportLogResult,
    LoadProgress, McpConfig, ToggleStartupResult,
};
use boottime_core::{
    AclStatus, BootRecord, ChangeBaseline, CurrentBootInfo, PhaseWaterfallEntry, SlowdownItem,
    SlowdownRankingEntry, StartupAttribution, StartupInventory, ToggleOutcome,
};
use boottime_storage::{HistoryStats, ImportPlan};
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
    pub log_path: String,
}

impl From<BootOverviewData> for BootOverviewDto {
    fn from(data: BootOverviewData) -> Self {
        let acl = data.acl_or_unknown();
        Self {
            current_boot: data.current_boot,
            firmware_ms: data.firmware_ms,
            pending_current_boot: data.pending_current_boot,
            acl,
            stats: data.stats,
            latest_boot: data.latest_boot,
            db_path: data.db_path,
            log_path: data.log_path,
        }
    }
}

/// Detailed payload returned by the `get_boot_detail` IPC command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootDetailDto {
    pub boot: BootRecord,
    pub phases: Vec<PhaseWaterfallEntry>,
    pub slowdowns: Vec<SlowdownItem>,
    pub attribution: Option<StartupAttribution>,
}

impl From<BootDetailData> for BootDetailDto {
    fn from(data: BootDetailData) -> Self {
        Self {
            boot: data.boot,
            phases: data.phases,
            slowdowns: data.slowdowns,
            attribution: data.attribution,
        }
    }
}

/// Result payload returned by the `toggle_startup_item` IPC command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToggleResultDto {
    pub outcome: ToggleOutcome,
    pub baseline: ChangeBaseline,
}

impl From<ToggleStartupResult> for ToggleResultDto {
    fn from(res: ToggleStartupResult) -> Self {
        Self {
            outcome: res.outcome,
            baseline: res.baseline,
        }
    }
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

impl From<McpConfig> for McpConfigDto {
    fn from(cfg: McpConfig) -> Self {
        Self {
            command: cfg.command,
            args: cfg.args,
            json_config: cfg.json_config,
            ai_prompt: cfg.ai_prompt,
            tools: cfg.tools,
        }
    }
}

/// Combined dashboard snapshot returned by cache-first load and live parallel refresh.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DashboardSnapshotDto {
    pub from_cache: bool,
    pub has_cached_data: bool,
    pub overview: BootOverviewDto,
    pub boots: Vec<BootRecord>,
    pub ranking: Vec<SlowdownRankingEntry>,
    pub baselines: Vec<ChangeBaseline>,
    pub inventory: Option<StartupInventory>,
}

impl From<DashboardSnapshot> for DashboardSnapshotDto {
    fn from(snapshot: DashboardSnapshot) -> Self {
        Self {
            from_cache: snapshot.from_cache,
            has_cached_data: snapshot.has_cached_data,
            overview: snapshot.overview.into(),
            boots: snapshot.boots,
            ranking: snapshot.ranking,
            baselines: snapshot.baselines,
            inventory: snapshot.inventory,
        }
    }
}

/// Progress event emitted during first-run initialization and live dashboard refresh.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadProgressDto {
    pub stage: String,
    pub percent: u8,
}

impl From<LoadProgress> for LoadProgressDto {
    fn from(p: LoadProgress) -> Self {
        Self {
            stage: p.stage,
            percent: p.percent,
        }
    }
}

/// Result metadata returned by `export_history_to_file`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportHistoryResultDto {
    pub path: String,
    pub file_name: String,
    pub bytes: usize,
    pub boot_count: usize,
}

impl From<ExportHistoryResult> for ExportHistoryResultDto {
    fn from(r: ExportHistoryResult) -> Self {
        Self {
            path: r.path,
            file_name: r.file_name,
            bytes: r.bytes,
            boot_count: r.boot_count,
        }
    }
}

/// Result metadata returned by `export_logs_to_file`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportLogResultDto {
    pub path: String,
    pub file_name: String,
    pub bytes: usize,
    pub line_count: usize,
}

impl From<ExportLogResult> for ExportLogResultDto {
    fn from(r: ExportLogResult) -> Self {
        Self {
            path: r.path,
            file_name: r.file_name,
            bytes: r.bytes,
            line_count: r.line_count,
        }
    }
}

/// Result returned by `pick_and_plan_history_import` after selecting a JSON file natively.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickedHistoryImportDto {
    pub token: String,
    pub file_name: String,
    pub plan: ImportPlan,
}

/// Result returned by `set_window_visual_effects` indicating whether native Mica is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowVisualEffectsDto {
    pub mica_applied: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use boottime_core::{AclState, ReadStatus};

    #[test]
    fn overview_dto_preserves_wire_field_names_and_unknown_acl_fallback() {
        let data = BootOverviewData {
            current_boot: None,
            firmware_ms: Some(3_400),
            pending_current_boot: true,
            boot_read_status: ReadStatus::Ok,
            boot_read_error: None,
            acl: None,
            acl_error: Some("access check failed".to_string()),
            stats: HistoryStats {
                boot_count: 2,
                snapshot_count: 0,
                baseline_count: 0,
                oldest_boot_utc: None,
                newest_boot_utc: None,
            },
            latest_boot: None,
            db_path: "history.db".to_string(),
            log_path: "logs/boottime.log".to_string(),
        };

        let dto = BootOverviewDto::from(data);
        assert_eq!(dto.acl.state, AclState::Unknown);
        assert_eq!(dto.acl.message.as_deref(), Some("access check failed"));
        assert!(dto.pending_current_boot);
        assert_eq!(dto.firmware_ms, Some(3_400));
        assert_eq!(dto.db_path, "history.db");
        assert_eq!(dto.log_path, "logs/boottime.log");
    }

    #[test]
    fn detail_dto_forwards_precomputed_phase_waterfall() {
        use boottime_core::{build_phase_waterfall, parse_boot_event_100};

        let xml = r#"<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
            <System>
                <EventID>100</EventID>
                <TimeCreated SystemTime="2026-12-28T08:21:00.000Z"/>
            </System>
            <EventData>
                <Data Name="BootStartTime">2026-12-28T08:19:03.000Z</Data>
                <Data Name="BootTime">17500</Data>
                <Data Name="MainPathBootTime">9500</Data>
                <Data Name="BootPostBootTime">8000</Data>
                <Data Name="BootKernelInitTime">1100</Data>
                <Data Name="BootDriverInitTime">1800</Data>
                <Data Name="BootDevicesInitTime">900</Data>
                <Data Name="BootPrefetchInitTime">500</Data>
                <Data Name="BootSmssInitTime">1200</Data>
                <Data Name="BootUserLogonTime">2300</Data>
                <Data Name="BootExplorerInitTime">1700</Data>
            </EventData>
        </Event>"#;

        let boot = parse_boot_event_100(xml, None, Some(4_200)).expect("valid Event 100 XML");
        let phases = build_phase_waterfall(&boot);
        let dto = BootDetailDto::from(BootDetailData {
            boot,
            phases: phases.clone(),
            slowdowns: Vec::new(),
            attribution: None,
        });

        assert_eq!(dto.phases, phases);
        assert!(dto.phases.iter().any(|p| p.phase == "firmware_ms"));
        assert!(!dto.phases.iter().any(|p| p.phase == "shell_startup_ms"));
    }
}
