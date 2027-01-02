use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

/// Outcome classification for reading telemetry from a host source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadStatus {
    Ok,
    Empty,
    AccessDenied,
    Error,
}

/// Uniform envelope for event-log reads returned by host adapters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootEventRead<T> {
    pub status: ReadStatus,
    pub items: Vec<T>,
    pub error_message: Option<String>,
}

impl<T> BootEventRead<T> {
    pub fn ok(items: Vec<T>) -> Self {
        let status = if items.is_empty() {
            ReadStatus::Empty
        } else {
            ReadStatus::Ok
        };
        Self {
            status,
            items,
            error_message: None,
        }
    }

    pub fn empty() -> Self {
        Self {
            status: ReadStatus::Empty,
            items: Vec::new(),
            error_message: None,
        }
    }

    pub fn access_denied(message: impl Into<String>) -> Self {
        Self {
            status: ReadStatus::AccessDenied,
            items: Vec::new(),
            error_message: Some(message.into()),
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self {
            status: ReadStatus::Error,
            items: Vec::new(),
            error_message: Some(message.into()),
        }
    }
}

/// Classification of Windows boot type reported by Kernel-Boot Event 27 (or Event 100 when present).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BootType {
    /// Traditional cold boot (`BootType = 0` / `0x0`).
    Cold,
    /// Windows Fast Startup / hybrid boot (`BootType = 1` / `0x1`).
    FastStartup,
    /// Resume from hibernation (`BootType = 2` / `0x2`).
    Hibernate,
    /// Missing or unrecognized `BootType` value.
    Unknown,
}

impl BootType {
    pub fn from_raw(value: Option<&str>) -> Self {
        let Some(raw) = value.map(str::trim).filter(|s| !s.is_empty()) else {
            return Self::Unknown;
        };
        let parsed = if let Some(hex) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
            u64::from_str_radix(hex, 16).ok()
        } else {
            raw.parse::<u64>().ok()
        };
        match parsed {
            Some(0) => Self::Cold,
            Some(1) => Self::FastStartup,
            Some(2) => Self::Hibernate,
            _ => Self::Unknown,
        }
    }
}

/// Phase-by-phase duration breakdown in milliseconds for a single boot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootPhaseBreakdown {
    pub firmware_ms: Option<u64>,
    #[serde(default)]
    pub hiber_read_ms: Option<u64>,
    pub kernel_init_ms: Option<u64>,
    pub driver_init_ms: Option<u64>,
    pub devices_init_ms: Option<u64>,
    pub prefetch_init_ms: Option<u64>,
    pub smss_init_ms: Option<u64>,
    pub winlogon_init_ms: Option<u64>,
    pub explorer_init_ms: Option<u64>,
    pub shell_startup_ms: Option<u64>,
    pub main_path_ms: u64,
    pub post_boot_ms: u64,
    pub total_ms: u64,
    pub user_logon_wait_ms: u64,
}

/// Supplementary degradation details reported by Windows Diagnostics-Performance
/// (Event 100 / Event 300) explaining why a boot was flagged as degraded against
/// Windows' internal rolling baseline.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct BootDegradationInfo {
    /// Measured slowdown in milliseconds relative to Windows' rolling baseline
    /// (`BootDegradationDelta` in Event 100).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_ms: Option<u64>,
    /// True when Windows detected a sudden step increase (`BootIsStepDegradation`).
    #[serde(default)]
    pub is_step: bool,
    /// True when Windows detected a gradual slowdown trend (`BootIsGradualDegradation`).
    #[serde(default)]
    pub is_gradual: bool,
    /// True when Windows reported identifying a root cause (`BootIsRootCauseIdentified`).
    #[serde(default)]
    pub root_cause_identified: bool,
}

impl BootDegradationInfo {
    /// Returns true when at least one supplementary degradation field is populated.
    pub fn has_details(&self) -> bool {
        self.delta_ms.is_some_and(|v| v > 0)
            || self.is_step
            || self.is_gradual
            || self.root_cause_identified
    }
}

/// A single Diagnostics-Performance Event 100 boot record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootRecord {
    pub boot_id: String,
    pub boot_start_utc: DateTime<Utc>,
    pub recorded_at_utc: DateTime<Utc>,
    pub start_known: bool,
    pub boot_start_raw: Option<String>,
    pub boot_type: BootType,
    pub is_degraded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub degradation: Option<BootDegradationInfo>,
    pub firmware_ms: Option<u64>,
    pub phases: BootPhaseBreakdown,
    pub startup_apps_count: u32,
}

impl BootRecord {
    /// Moment the desktop appeared (`boot_start_utc + main_path_ms`).
    pub fn desktop_utc(&self) -> DateTime<Utc> {
        self.boot_start_utc + Duration::milliseconds(self.phases.main_path_ms as i64)
    }

    /// Generates a deterministic boot key from start timestamp (or fallback recording timestamp).
    pub fn deterministic_id(
        start_known: bool,
        boot_start_utc: DateTime<Utc>,
        recorded_at_utc: DateTime<Utc>,
    ) -> String {
        if start_known {
            boot_start_utc.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
        } else {
            format!(
                "fallback:{}",
                recorded_at_utc.format("%Y-%m-%dT%H:%M:%S%.3fZ")
            )
        }
    }
}

/// Live metadata for the currently running OS session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CurrentBootInfo {
    pub last_boot_utc: DateTime<Utc>,
    pub firmware_ms: Option<u64>,
    pub current_user_sid: String,
}

/// Component category for Diagnostics-Performance Events 101–110.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlowdownKind {
    App,
    Driver,
    Service,
    CoreSystem,
    Prefetch,
    BackgroundPrefetch,
    MachinePolicy,
    UserPolicy,
    Device,
    SessionManager,
}

impl SlowdownKind {
    pub fn from_event_id(event_id: u32) -> Option<Self> {
        match event_id {
            101 => Some(Self::App),
            102 => Some(Self::Driver),
            103 => Some(Self::Service),
            104 => Some(Self::CoreSystem),
            105 => Some(Self::Prefetch),
            106 => Some(Self::BackgroundPrefetch),
            107 => Some(Self::MachinePolicy),
            108 => Some(Self::UserPolicy),
            109 => Some(Self::Device),
            110 => Some(Self::SessionManager),
            _ => None,
        }
    }

    pub fn default_placement(self) -> SlowdownPlacement {
        match self {
            Self::App | Self::BackgroundPrefetch => SlowdownPlacement::Unknown,
            Self::Driver
            | Self::Service
            | Self::CoreSystem
            | Self::Prefetch
            | Self::MachinePolicy
            | Self::UserPolicy
            | Self::Device
            | Self::SessionManager => SlowdownPlacement::BeforeDesktop,
        }
    }
}

/// Whether Windows semantics place a slowdown item before the desktop appeared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlowdownPlacement {
    BeforeDesktop,
    Unknown,
}

/// A Diagnostics-Performance Event 101–110 slowdown entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlowdownItem {
    pub boot_start_raw: String,
    pub event_id: u32,
    pub kind: SlowdownKind,
    pub placement: SlowdownPlacement,
    pub name: String,
    pub friendly_name: Option<String>,
    pub display_name: String,
    pub total_ms: u64,
    pub degradation_ms: u64,
}

/// Shell-Core Event 62170 (`AllLogonTasks`) logon anchor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogonAnchor {
    pub time_utc: DateTime<Utc>,
    pub record_id: u64,
    pub process_id: u32,
    pub user_sid: Option<String>,
    pub task_name: String,
}

/// Shell-Core Event 9705–9708 Run/RunOnce registry processing event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunKeyEvent {
    pub event_id: u32,
    pub time_utc: DateTime<Utc>,
    pub record_id: u64,
    pub process_id: u32,
    pub user_sid: Option<String>,
    pub command: String,
    pub key_name: Option<String>,
}

/// Snapshot of Shell-Core Operational log data used for boot startup attribution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellCoreSnapshot {
    pub status: ReadStatus,
    pub oldest_utc: Option<DateTime<Utc>>,
    pub anchors: Vec<LogonAnchor>,
    pub run_events: Vec<RunKeyEvent>,
    pub error_message: Option<String>,
}

impl ShellCoreSnapshot {
    pub fn ok(
        oldest_utc: Option<DateTime<Utc>>,
        anchors: Vec<LogonAnchor>,
        run_events: Vec<RunKeyEvent>,
    ) -> Self {
        Self {
            status: ReadStatus::Ok,
            oldest_utc,
            anchors,
            run_events,
            error_message: None,
        }
    }

    pub fn unreadable(status: ReadStatus, message: impl Into<String>) -> Self {
        Self {
            status,
            oldest_utc: None,
            anchors: Vec::new(),
            run_events: Vec::new(),
            error_message: Some(message.into()),
        }
    }
}

/// A Run/RunOnce command paired from Shell-Core Events 9707 (start) and 9708 (finish).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributedRunCommand {
    pub command: String,
    pub executable_path: Option<String>,
    pub process_id: u32,
    pub started_utc: DateTime<Utc>,
    pub after_desktop_ms: i64,
    pub launch_duration_ms: Option<u64>,
}

/// Reason a boot's pre- or post-desktop Run-key attribution succeeded or could not be established.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttributionState {
    Ok,
    LogUnreadable,
    NoBootStart,
    OutOfRange,
    NoSession,
    LateOnly,
    Ambiguous,
    OtherUser,
}

/// One half (pre-desktop or post-desktop) of boot startup attribution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributionPart {
    pub state: AttributionState,
    pub commands: Vec<AttributedRunCommand>,
    pub logon_at_utc: Option<DateTime<Utc>>,
    pub ambiguous_times: Vec<DateTime<Utc>>,
    pub later_logon_count: usize,
}

impl AttributionPart {
    pub fn failed(state: AttributionState) -> Self {
        Self {
            state,
            commands: Vec::new(),
            logon_at_utc: None,
            ambiguous_times: Vec::new(),
            later_logon_count: 0,
        }
    }
}

/// Complete Run-key attribution for one boot, split at desktop appearance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupAttribution {
    pub pre_desktop: AttributionPart,
    pub post_desktop: AttributionPart,
}

/// Origin category for an inventoried startup entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupSourceKind {
    RegistryRun,
    RegistryRunOnce,
    RegistryPolicyRun,
    StartupFolder,
    MsixStartupTask,
    ScheduledTask,
    WindowsService,
    AdvancedAutorun,
}

/// Inventory scan tier controlling default vs advanced autorun coverage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupTier {
    Default,
    Advanced,
}

/// Account or machine scope for a startup item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupScope {
    CurrentUser,
    Machine,
}

/// Enabled/disabled state of a startup item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupState {
    Enabled,
    Disabled,
    Unknown,
}

/// Whether and how BootTime can modify a startup item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlCapability {
    Toggleable,
    ElevationRequired,
    ReadOnly,
    SystemProtected,
    PolicyManaged,
}

/// Trigger type that causes a startup entry to execute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupTrigger {
    Boot,
    Logon,
    Time,
    Event,
    ShellLoad,
    ApplicationLaunch,
    Other,
}

/// Normalized startup item from any supported source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupItem {
    pub id: String,
    pub name: String,
    pub source_kind: StartupSourceKind,
    pub tier: StartupTier,
    pub scope: StartupScope,
    pub state: StartupState,
    pub control_capability: ControlCapability,
    pub location: String,
    pub command: String,
    pub executable_path: Option<String>,
    pub exists: Option<bool>,
    pub publisher: Option<String>,
    pub description: Option<String>,
    pub triggers: Vec<StartupTrigger>,
    pub requires_elevation: bool,
    pub observed_delay_ms: Option<u64>,
    pub observed_launch_ms: Option<u64>,
}

/// Coverage completeness reported by an individual startup source scanner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverageStatus {
    Complete,
    Partial,
    Unavailable,
    AccessDenied,
}

/// Scan result for a single startup inventory source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupSourceResult {
    pub source_id: String,
    pub source_kind: StartupSourceKind,
    pub tier: StartupTier,
    pub status: CoverageStatus,
    pub items: Vec<StartupItem>,
    pub error_message: Option<String>,
}

/// Aggregated startup inventory across all scanned sources.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupInventory {
    pub scanned_at_utc: DateTime<Utc>,
    pub include_advanced: bool,
    pub sources: Vec<StartupSourceResult>,
    pub items: Vec<StartupItem>,
}

/// Recorded state change used as a before/after benchmark baseline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeBaseline {
    pub id: String,
    pub changed_at_utc: DateTime<Utc>,
    pub startup_item_id: String,
    pub startup_item_name: String,
    pub source_kind: StartupSourceKind,
    pub previous_state: StartupState,
    pub new_state: StartupState,
    pub note: Option<String>,
}

/// Difference for a single boot phase between two boots or boot windows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhaseDelta {
    pub phase: String,
    pub before_ms: Option<u64>,
    pub after_ms: Option<u64>,
    pub delta_ms: i64,
    pub delta_pct: Option<f64>,
}

/// Diff between two startup inventory snapshots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupInventoryDiff {
    pub added: Vec<StartupItem>,
    pub removed: Vec<StartupItem>,
    pub enabled: Vec<StartupItem>,
    pub disabled: Vec<StartupItem>,
    pub unchanged_count: usize,
}

/// Comparison result for either a 1-vs-1 boot pair or a multi-boot baseline window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BootComparison {
    pub before_label: String,
    pub after_label: String,
    pub before_boot_count: usize,
    pub after_boot_count: usize,
    pub phase_deltas: Vec<PhaseDelta>,
    pub startup_diff: Option<StartupInventoryDiff>,
}

/// Cross-boot aggregated slowdown ranking entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlowdownRankingEntry {
    pub key: String,
    pub display_name: String,
    pub kind: SlowdownKind,
    pub occurrences: usize,
    pub total_boots_sampled: usize,
    pub avg_degradation_ms: f64,
    pub max_degradation_ms: u64,
    pub avg_total_ms: f64,
    pub linked_startup_item_id: Option<String>,
}

/// Ordered entry in a boot phase waterfall view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhaseWaterfallEntry {
    pub phase: String,
    pub label: String,
    pub duration_ms: Option<u64>,
    pub start_offset_ms: Option<u64>,
    pub is_summary: bool,
    pub is_firmware: bool,
}

/// Read-access state of the Windows Diagnostics-Performance event log ACL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AclState {
    Granted,
    NotGranted,
    Unknown,
}

/// Status and backup metadata for event-log ACL management.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AclStatus {
    pub state: AclState,
    pub backup_exists: bool,
    pub message: Option<String>,
}

/// Result of attempting to enable or disable a startup item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToggleOutcome {
    pub previous_state: StartupState,
    pub new_state: StartupState,
    pub verified: bool,
    pub message: Option<String>,
}

/// Stable Windows AppUserModelID used for Start Menu shortcuts, Toast notifications, and Settings.
pub const BOOTTIME_AUMID: &str = "io.github.ugospa.boottime";

/// Registry value name under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
pub const BOOTTIME_RUN_VALUE_NAME: &str = "BootTime";

/// Windows Task Scheduler task name for BootTime's optional Hibernate Resume briefing runner.
pub const BOOTTIME_HIBERNATE_TASK_NAME: &str = "BootTime Hibernate Resume";

/// Custom per-user URL protocol scheme for Toast click activation.
pub const BOOTTIME_URI_SCHEME: &str = "boottime";

/// Windows Settings deep-link URI for Startup Apps.
pub const WINDOWS_STARTUP_SETTINGS_URI: &str = "ms-settings:startupapps";

/// Windows Settings deep-link URI for Notifications.
pub const WINDOWS_NOTIFICATIONS_SETTINGS_URI: &str = "ms-settings:notifications";

/// Windows Settings deep-link URI for Personalization > Colors.
pub const WINDOWS_COLORS_SETTINGS_URI: &str = "ms-settings:colors";

/// Windows Settings deep-link URI for Accessibility > Visual effects.
pub const WINDOWS_VISUAL_EFFECTS_SETTINGS_URI: &str = "ms-settings:easeofaccess-visualeffects";

/// Windows 11 system appearance info queried from Personalization > Colors and Accessibility > Visual effects.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SystemAppearance {
    /// True only on Windows 11+ (build >= 22000). False on Windows 10 and non-Windows so the UI hides sync.
    pub supports_system_accent: bool,
    /// True only on Windows 11 22H2+ (build >= 22621), matching the native Mica backdrop boundary.
    #[serde(default)]
    pub supports_mica: bool,
    /// Detected Windows OS build number when available (e.g. 22631 on Win11, 19045 on Win10).
    pub windows_build: Option<u32>,
    /// Base Windows accent color as normalized lowercase `#rrggbb`.
    pub accent_hex: Option<String>,
    /// Optional light-mode accent variant (`SystemAccentColorDark1` / `AccentPalette` index 4).
    pub accent_light_hex: Option<String>,
    /// Optional dark-mode accent variant (`SystemAccentColorLight2` / `AccentPalette` index 1).
    pub accent_dark_hex: Option<String>,
    /// Windows "Transparency effects" setting (`Personalize\EnableTransparency`: 1=true, 0=false).
    #[serde(default)]
    pub transparency_enabled: Option<bool>,
    /// Windows "Always show scrollbars" setting (`Accessibility\DynamicScrollbars`: 0=true, 1=false).
    #[serde(default)]
    pub always_show_scrollbars: Option<bool>,
}

/// Observed Windows Startup registration state for BootTime's own post-boot runner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupRegistrationState {
    #[default]
    NotRegistered,
    Enabled,
    Disabled,
}

/// Combined live Windows integration and preference state for background sync and notifications.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundSettings {
    pub startup_task_enabled: bool,
    pub startup_registration: StartupRegistrationState,
    pub startup_command: Option<String>,
    pub post_boot_notify_enabled: bool,
    pub effective_post_boot_notify: bool,
    #[serde(default)]
    pub hibernate_notify_enabled: bool,
    #[serde(default)]
    pub hibernate_task_registration: StartupRegistrationState,
    #[serde(default)]
    pub hibernate_task_command: Option<String>,
    #[serde(default)]
    pub effective_hibernate_notify: bool,
    pub windows_app_identity_registered: bool,
    pub windows_notifications_enabled: Option<bool>,
    pub last_notified_boot_id: Option<String>,
    pub last_post_boot_run_utc: Option<DateTime<Utc>>,
    pub is_elevated: bool,
    pub always_run_as_admin: bool,
}

/// Structured content for a post-boot duration briefing notification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootNotificationPayload {
    pub boot_id: String,
    pub title: String,
    pub summary_line: String,
    pub detail_line: Option<String>,
    pub launch_uri: String,
    pub action_label: String,
    pub attribution: String,
}

/// Parsed deep-link target from a `boottime://` activation URI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchTarget {
    pub page: String,
    pub boot_id: Option<String>,
}
