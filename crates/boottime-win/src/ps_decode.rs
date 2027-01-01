//! OS-agnostic decoders turning `wevtutil` XML batches and PowerShell JSON payloads into
//! [`boottime_core`] domain models.
//!
//! Keeping these decoders outside `#[cfg(windows)]` ensures they are compiled, linted, and
//! unit-tested on Linux as well as Windows.

use std::collections::HashMap;

use boottime_core::{
    apply_kernel_boot_types, extract_executable_path, normalize_startup_items,
    parse_boot_event_100, parse_kernel_boot_firmware_event, parse_kernel_boot_type_event,
    parse_power_troubleshooter_event, parse_shell_core_event, parse_slowdown_event,
    parse_standby_resume_event_300, synthesize_resume_boot_records, BootEventRead, BootRecord,
    BootType, ControlCapability, CoverageStatus, KernelBootFirmwareEvent, KernelBootTypeEvent,
    ParsedShellEvent, PowerTroubleshooterEvent, ShellCoreSnapshot, SlowdownItem,
    StandbyResumeEvent300, StartupInventory, StartupItem, StartupScope, StartupSourceKind,
    StartupSourceResult, StartupState, StartupTier, StartupTrigger,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;

use crate::helpers::{
    decode_startup_approved, hex_to_bytes, is_system_task_folder, parse_registry_run_source_tier,
    parse_service_start_type, split_event_xml_documents,
};

/// Parses a `wevtutil qe ... /f:xml` payload of Diagnostics-Performance Event 100 records.
pub fn parse_boot_events_xml_batch(
    raw_xml: &str,
    firmware_ms: Option<u64>,
) -> BootEventRead<BootRecord> {
    let mut records = Vec::new();
    for doc in split_event_xml_documents(raw_xml) {
        if let Ok(record) = parse_boot_event_100(doc, None, firmware_ms) {
            records.push(record);
        }
    }
    records.sort_by_key(|a| std::cmp::Reverse(a.boot_start_utc));
    BootEventRead::ok(records)
}

/// Parses a `wevtutil qe System ... /f:xml` payload of `Microsoft-Windows-Kernel-Boot` Event 27 records.
pub fn parse_kernel_boot_type_events_xml_batch(raw_xml: &str) -> Vec<KernelBootTypeEvent> {
    let mut events = Vec::new();
    for doc in split_event_xml_documents(raw_xml) {
        if let Ok(ev) = parse_kernel_boot_type_event(doc) {
            events.push(ev);
        }
    }
    events
}

/// Parses Event 100 XML records and resolves `Unknown` boot types via `Kernel-Boot` Event 27 XML.
pub fn parse_boot_events_with_kernel_types(
    boot_xml: &str,
    kernel_boot_xml: Option<&str>,
    firmware_ms: Option<u64>,
) -> BootEventRead<BootRecord> {
    let mut read = parse_boot_events_xml_batch(boot_xml, firmware_ms);
    if let Some(kb_xml) = kernel_boot_xml {
        let events = parse_kernel_boot_type_events_xml_batch(kb_xml);
        apply_kernel_boot_types(&mut read.items, &events);
    }
    read
}

/// Parses a `wevtutil qe System ... /f:xml` payload of `Microsoft-Windows-Kernel-Boot` Event 30
/// firmware timing records.
pub fn parse_kernel_boot_firmware_events_xml_batch(raw_xml: &str) -> Vec<KernelBootFirmwareEvent> {
    let mut events = Vec::new();
    for doc in split_event_xml_documents(raw_xml) {
        if let Ok(ev) = parse_kernel_boot_firmware_event(doc) {
            events.push(ev);
        }
    }
    events
}

/// Parses a `wevtutil qe System ... /f:xml` payload of `Microsoft-Windows-Power-Troubleshooter`
/// Event 1 records.
pub fn parse_power_troubleshooter_events_xml_batch(raw_xml: &str) -> Vec<PowerTroubleshooterEvent> {
    let mut events = Vec::new();
    for doc in split_event_xml_documents(raw_xml) {
        if let Ok(ev) = parse_power_troubleshooter_event(doc) {
            events.push(ev);
        }
    }
    events
}

/// Parses a `wevtutil qe ... /f:xml` payload of `Diagnostics-Performance` Event 300 records.
pub fn parse_standby_resume_event_300_batch(raw_xml: &str) -> Vec<StandbyResumeEvent300> {
    let mut events = Vec::new();
    for doc in split_event_xml_documents(raw_xml) {
        if let Ok(ev) = parse_standby_resume_event_300(doc) {
            events.push(ev);
        }
    }
    events
}

/// Parses combined `Kernel-Boot` Events 27 & 30 from a single `System` XML batch.
pub fn parse_kernel_boot_events_batch(
    raw_xml: &str,
) -> (Vec<KernelBootTypeEvent>, Vec<KernelBootFirmwareEvent>) {
    let mut types = Vec::new();
    let mut firmware = Vec::new();
    for doc in split_event_xml_documents(raw_xml) {
        let Ok(parsed) = boottime_core::parse_event_xml(doc) else {
            continue;
        };
        match parsed.system.event_id {
            Some(27) => {
                if let Ok(ev) = parse_kernel_boot_type_event(doc) {
                    types.push(ev);
                }
            }
            Some(30) => {
                if let Ok(ev) = parse_kernel_boot_firmware_event(doc) {
                    firmware.push(ev);
                }
            }
            _ => {}
        }
    }
    (types, firmware)
}

/// Merges Event 100 boot records with Fast Startup and Hibernate Resume records synthesized from
/// `Kernel-Boot` (Events 27 & 30), `Power-Troubleshooter` (Event 1), and optional
/// `Diagnostics-Performance` Event 300 records, sorted newest-first and truncated to `max_events`.
pub fn merge_boot_and_resume_events(
    event100_xml: Option<&str>,
    kernel_boot_xml: Option<&str>,
    power_troubleshooter_xml: Option<&str>,
    event300_xml: Option<&str>,
    firmware_ms: Option<u64>,
    max_events: usize,
) -> Vec<BootRecord> {
    let mut event100_records = event100_xml
        .map(|xml| parse_boot_events_xml_batch(xml, firmware_ms).items)
        .unwrap_or_default();

    let (kernel_types, kernel_firmware) = kernel_boot_xml
        .map(parse_kernel_boot_events_batch)
        .unwrap_or_default();

    if !kernel_types.is_empty() {
        apply_kernel_boot_types(&mut event100_records, &kernel_types);
    }

    let power_events = power_troubleshooter_xml
        .map(parse_power_troubleshooter_events_xml_batch)
        .unwrap_or_default();
    let event300s = event300_xml
        .map(parse_standby_resume_event_300_batch)
        .unwrap_or_default();

    let resumed = synthesize_resume_boot_records(
        &event100_records,
        &kernel_types,
        &power_events,
        &kernel_firmware,
        &event300s,
    );

    event100_records.extend(resumed);
    event100_records.sort_by_key(|r| std::cmp::Reverse(r.boot_start_utc));
    event100_records.truncate(max_events.max(1));
    event100_records
}

/// Resolves the effective `CurrentBootInfo.last_boot_utc` by preferring a newer `Kernel-Boot`
/// Event 27 timestamp when the most recent boot was Fast Startup (`BootType=1`) or Hibernate
/// Resume (`BootType=2`), since `Win32_OperatingSystem.LastBootUpTime` does not advance across
/// hibernate/fast-startup resumes.
pub fn resolve_effective_last_boot_utc(
    os_last_boot_utc: DateTime<Utc>,
    latest_kb27: Option<KernelBootTypeEvent>,
) -> DateTime<Utc> {
    if let Some(ev) = latest_kb27 {
        if matches!(ev.boot_type, BootType::FastStartup | BootType::Hibernate)
            && ev.time_created_utc > os_last_boot_utc
        {
            return ev.time_created_utc;
        }
    }
    os_last_boot_utc
}

/// Parses a `wevtutil qe ... /f:xml` payload of Diagnostics-Performance Event 101–110 records.
pub fn parse_slowdown_events_xml_batch(
    raw_xml: &str,
    since_utc: DateTime<Utc>,
) -> BootEventRead<SlowdownItem> {
    let mut items = Vec::new();
    for doc in split_event_xml_documents(raw_xml) {
        if let Ok(item) = parse_slowdown_event(doc, None) {
            let keep = DateTime::parse_from_rfc3339(&item.boot_start_raw)
                .map(|dt| dt.with_timezone(&Utc) >= since_utc)
                .unwrap_or(true);
            if keep {
                items.push(item);
            }
        }
    }
    BootEventRead::ok(items)
}

/// Parses a `wevtutil qe ... /f:xml` payload of Shell-Core Operational events (62170 & 9705–9708).
pub fn parse_shell_core_xml_batch(
    raw_xml: &str,
    oldest_utc: Option<DateTime<Utc>>,
    since_utc: DateTime<Utc>,
) -> ShellCoreSnapshot {
    let mut anchors = Vec::new();
    let mut run_events = Vec::new();

    for doc in split_event_xml_documents(raw_xml) {
        match parse_shell_core_event(doc) {
            Ok(ParsedShellEvent::Anchor(anchor)) if anchor.time_utc >= since_utc => {
                anchors.push(anchor);
            }
            Ok(ParsedShellEvent::RunKey(ev)) if ev.time_utc >= since_utc => {
                run_events.push(ev);
            }
            _ => {}
        }
    }

    anchors.sort_by_key(|a| (a.time_utc, a.record_id));
    run_events.sort_by_key(|e| (e.time_utc, e.record_id));
    ShellCoreSnapshot::ok(oldest_utc, anchors, run_events)
}

/// Raw JSON record emitted by the Windows PowerShell startup inventory collector.
#[derive(Debug, Clone, Deserialize)]
pub struct RawSourceScan {
    pub source_id: String,
    pub source_kind: String,
    pub tier: String,
    pub status: String,
    #[serde(default)]
    pub error_message: Option<String>,
    #[serde(default)]
    pub items: Vec<RawStartupItem>,
}

/// Raw JSON item emitted by the Windows PowerShell startup inventory collector.
#[derive(Debug, Clone, Deserialize)]
pub struct RawStartupItem {
    pub id: String,
    pub name: String,
    pub source_kind: String,
    #[serde(default)]
    pub tier: Option<String>,
    pub scope: String,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub startup_approved_hex: Option<String>,
    #[serde(default)]
    pub service_start_type: Option<u32>,
    #[serde(default)]
    pub service_delayed: Option<bool>,
    #[serde(default)]
    pub task_folder: Option<String>,
    #[serde(default)]
    pub control_capability: Option<String>,
    pub location: String,
    pub command: String,
    #[serde(default)]
    pub executable_path: Option<String>,
    #[serde(default)]
    pub exists: Option<bool>,
    #[serde(default)]
    pub publisher: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub triggers: Vec<String>,
    #[serde(default)]
    pub requires_elevation: bool,
}

/// Decodes a JSON array (or single object) of [`RawSourceScan`] records into a normalized
/// [`StartupInventory`].
pub fn decode_startup_inventory_json(
    json: &str,
    include_advanced: bool,
    scanned_at_utc: DateTime<Utc>,
) -> Result<StartupInventory, String> {
    let trimmed = json.trim();
    if trimmed.is_empty() {
        return Ok(StartupInventory {
            scanned_at_utc,
            include_advanced,
            sources: Vec::new(),
            items: Vec::new(),
        });
    }

    let raw_sources: Vec<RawSourceScan> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).map_err(|err| err.to_string())?
    } else {
        vec![serde_json::from_str(trimmed).map_err(|err| err.to_string())?]
    };

    let mut sources = Vec::with_capacity(raw_sources.len());
    let mut all_items = Vec::new();
    let mut approved_cache: HashMap<String, StartupState> = HashMap::new();

    for raw_source in raw_sources {
        let source_kind = parse_source_kind(&raw_source.source_kind);
        let source_tier = parse_tier(raw_source.tier.as_str(), source_kind);
        if !include_advanced && source_tier == StartupTier::Advanced {
            continue;
        }
        let status = parse_coverage_status(&raw_source.status);

        let mut items = Vec::with_capacity(raw_source.items.len());
        for raw in raw_source.items {
            let item = convert_raw_item(raw, source_kind, source_tier, &mut approved_cache);
            if !include_advanced && item.tier == StartupTier::Advanced {
                continue;
            }
            all_items.push(item.clone());
            items.push(item);
        }

        sources.push(StartupSourceResult {
            source_id: raw_source.source_id,
            source_kind,
            tier: source_tier,
            status,
            items: normalize_startup_items(items),
            error_message: raw_source.error_message,
        });
    }

    Ok(StartupInventory {
        scanned_at_utc,
        include_advanced,
        sources,
        items: normalize_startup_items(all_items),
    })
}

fn convert_raw_item(
    raw: RawStartupItem,
    fallback_kind: StartupSourceKind,
    fallback_tier: StartupTier,
    approved_cache: &mut HashMap<String, StartupState>,
) -> StartupItem {
    let source_kind = parse_source_kind(&raw.source_kind);
    let source_kind = if raw.source_kind.trim().is_empty() {
        fallback_kind
    } else {
        source_kind
    };
    let scope = parse_scope(&raw.scope);

    let mut tier = raw
        .tier
        .as_deref()
        .map(|t| parse_tier(t, source_kind))
        .unwrap_or_else(|| parse_registry_run_source_tier(source_kind).max(fallback_tier));

    if source_kind == StartupSourceKind::ScheduledTask {
        if let Some(folder) = raw.task_folder.as_deref() {
            if is_system_task_folder(folder) {
                tier = StartupTier::Advanced;
            }
        }
    }

    let state = resolve_item_state(&raw, source_kind, approved_cache);
    let control_capability = raw
        .control_capability
        .as_deref()
        .map(parse_control_capability)
        .unwrap_or_else(|| default_capability(source_kind, tier, scope));

    let executable_path = raw
        .executable_path
        .filter(|s| !s.trim().is_empty())
        .or_else(|| extract_executable_path(&raw.command));

    let triggers = raw
        .triggers
        .iter()
        .map(|t| parse_trigger(t))
        .collect::<Vec<_>>();

    StartupItem {
        id: raw.id,
        name: raw.name,
        source_kind,
        tier,
        scope,
        state,
        control_capability,
        location: raw.location,
        command: raw.command,
        executable_path,
        exists: raw.exists,
        publisher: raw.publisher.filter(|s| !s.trim().is_empty()),
        description: raw.description.filter(|s| !s.trim().is_empty()),
        triggers,
        requires_elevation: raw.requires_elevation
            || control_capability == ControlCapability::ElevationRequired,
        observed_delay_ms: None,
        observed_launch_ms: None,
    }
}

fn resolve_item_state(
    raw: &RawStartupItem,
    source_kind: StartupSourceKind,
    approved_cache: &mut HashMap<String, StartupState>,
) -> StartupState {
    if let Some(hex) = raw.startup_approved_hex.as_deref() {
        let key = hex.trim().to_ascii_lowercase();
        let decoded = approved_cache
            .entry(key)
            .or_insert_with(|| {
                hex_to_bytes(hex)
                    .map(|b| decode_startup_approved(&b))
                    .unwrap_or(StartupState::Unknown)
            })
            .to_owned();
        if decoded != StartupState::Unknown {
            return decoded;
        }
    }

    if source_kind == StartupSourceKind::WindowsService {
        if let Some(start_type) = raw.service_start_type {
            let (state, _) =
                parse_service_start_type(start_type, raw.service_delayed.unwrap_or(false));
            if state != StartupState::Unknown {
                return state;
            }
        }
    }

    match raw
        .state
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("enabled") | Some("true") => StartupState::Enabled,
        Some("disabled") | Some("false") => StartupState::Disabled,
        _ => StartupState::Unknown,
    }
}

fn default_capability(
    source_kind: StartupSourceKind,
    tier: StartupTier,
    scope: StartupScope,
) -> ControlCapability {
    if tier == StartupTier::Advanced {
        return ControlCapability::ReadOnly;
    }
    match source_kind {
        StartupSourceKind::RegistryPolicyRun => ControlCapability::PolicyManaged,
        StartupSourceKind::RegistryRun | StartupSourceKind::StartupFolder => {
            if scope == StartupScope::Machine {
                ControlCapability::ElevationRequired
            } else {
                ControlCapability::Toggleable
            }
        }
        StartupSourceKind::RegistryRunOnce => ControlCapability::ReadOnly,
        StartupSourceKind::MsixStartupTask => ControlCapability::ReadOnly,
        StartupSourceKind::ScheduledTask | StartupSourceKind::WindowsService => {
            if scope == StartupScope::Machine {
                ControlCapability::ElevationRequired
            } else {
                ControlCapability::Toggleable
            }
        }
        StartupSourceKind::AdvancedAutorun => ControlCapability::ReadOnly,
    }
}

fn parse_source_kind(raw: &str) -> StartupSourceKind {
    match raw.trim().to_ascii_lowercase().as_str() {
        "registry_run" => StartupSourceKind::RegistryRun,
        "registry_run_once" => StartupSourceKind::RegistryRunOnce,
        "registry_policy_run" => StartupSourceKind::RegistryPolicyRun,
        "startup_folder" => StartupSourceKind::StartupFolder,
        "msix_startup_task" => StartupSourceKind::MsixStartupTask,
        "scheduled_task" => StartupSourceKind::ScheduledTask,
        "windows_service" => StartupSourceKind::WindowsService,
        _ => StartupSourceKind::AdvancedAutorun,
    }
}

fn parse_tier(raw: &str, source_kind: StartupSourceKind) -> StartupTier {
    match raw.trim().to_ascii_lowercase().as_str() {
        "default" => StartupTier::Default,
        "advanced" => StartupTier::Advanced,
        _ => parse_registry_run_source_tier(source_kind),
    }
}

fn parse_scope(raw: &str) -> StartupScope {
    match raw.trim().to_ascii_lowercase().as_str() {
        "machine" | "hklm" | "common" => StartupScope::Machine,
        _ => StartupScope::CurrentUser,
    }
}

fn parse_coverage_status(raw: &str) -> CoverageStatus {
    match raw.trim().to_ascii_lowercase().as_str() {
        "complete" => CoverageStatus::Complete,
        "partial" => CoverageStatus::Partial,
        "access_denied" => CoverageStatus::AccessDenied,
        _ => CoverageStatus::Unavailable,
    }
}

fn parse_control_capability(raw: &str) -> ControlCapability {
    match raw.trim().to_ascii_lowercase().as_str() {
        "toggleable" => ControlCapability::Toggleable,
        "elevation_required" => ControlCapability::ElevationRequired,
        "system_protected" => ControlCapability::SystemProtected,
        "policy_managed" => ControlCapability::PolicyManaged,
        _ => ControlCapability::ReadOnly,
    }
}

fn parse_trigger(raw: &str) -> StartupTrigger {
    match raw.trim().to_ascii_lowercase().as_str() {
        "boot" => StartupTrigger::Boot,
        "logon" => StartupTrigger::Logon,
        "time" => StartupTrigger::Time,
        "event" => StartupTrigger::Event,
        "shell_load" => StartupTrigger::ShellLoad,
        "application_launch" => StartupTrigger::ApplicationLaunch,
        _ => StartupTrigger::Other,
    }
}
