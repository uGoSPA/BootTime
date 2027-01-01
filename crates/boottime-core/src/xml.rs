use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use crate::error::CoreError;
use crate::model::{
    BootDegradationInfo, BootPhaseBreakdown, BootRecord, BootType, LogonAnchor, RunKeyEvent,
    SlowdownItem, SlowdownKind,
};

/// Metadata extracted from a Windows Event XML `<System>` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EventSystemMeta {
    pub event_id: Option<u32>,
    pub time_created_utc: Option<DateTime<Utc>>,
    pub record_id: Option<u64>,
    pub process_id: Option<u32>,
    pub user_sid: Option<String>,
}

/// Complete parsed representation of a Windows Event XML document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedEventXml {
    pub system: EventSystemMeta,
    pub data: BTreeMap<String, String>,
}

/// Result of parsing a Shell-Core Operational event XML record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedShellEvent {
    /// Event 62170 logon anchor (`TaskName == AllLogonTasks`).
    Anchor(LogonAnchor),
    /// Events 9705–9708 Run/RunOnce registry processing event.
    RunKey(RunKeyEvent),
    /// Non-relevant event or Event 62170 with a different `TaskName`.
    Ignored { event_id: u32 },
}

/// Parses a Windows Event XML `<EventData><Data Name="...">...</Data></EventData>` map.
pub fn parse_event_data(xml: &str) -> Result<BTreeMap<String, String>, CoreError> {
    Ok(parse_event_xml(xml)?.data)
}

/// Parses both `<System>` metadata and named `<EventData><Data Name="...">` entries using
/// `quick-xml`, properly unescaping XML entities in both text nodes and attributes.
pub fn parse_event_xml(xml: &str) -> Result<ParsedEventXml, CoreError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut out = ParsedEventXml::default();
    let mut buf = Vec::new();

    let mut in_system = false;
    let mut in_event_id = false;
    let mut in_record_id = false;
    let mut current_data_name: Option<String> = None;
    let mut current_text = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let raw_name = e.name();
                let local = local_name_str(raw_name.as_ref())?;
                match local {
                    "System" => in_system = true,
                    "EventID" if in_system => {
                        in_event_id = true;
                        current_text.clear();
                    }
                    "EventRecordID" if in_system => {
                        in_record_id = true;
                        current_text.clear();
                    }
                    "TimeCreated" if in_system => {
                        read_time_created(&e, &mut out.system)?;
                    }
                    "Execution" if in_system => {
                        read_execution(&e, &mut out.system)?;
                    }
                    "Security" if in_system => {
                        read_security(&e, &mut out.system)?;
                    }
                    "Data" => {
                        current_data_name = read_attr(&e, b"Name")?;
                        current_text.clear();
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let raw_name = e.name();
                let local = local_name_str(raw_name.as_ref())?;
                match local {
                    "TimeCreated" if in_system => {
                        read_time_created(&e, &mut out.system)?;
                    }
                    "Execution" if in_system => {
                        read_execution(&e, &mut out.system)?;
                    }
                    "Security" if in_system => {
                        read_security(&e, &mut out.system)?;
                    }
                    "Data" => {
                        if let Some(name) = read_attr(&e, b"Name")? {
                            if !name.is_empty() {
                                out.data.insert(name, String::new());
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(e)) => {
                if in_event_id || in_record_id || current_data_name.is_some() {
                    let unescaped = e
                        .unescape()
                        .map_err(|err| CoreError::XmlParse(err.to_string()))?;
                    current_text.push_str(&unescaped);
                }
            }
            Ok(Event::CData(e)) => {
                if in_event_id || in_record_id || current_data_name.is_some() {
                    let text = std::str::from_utf8(e.as_ref())
                        .map_err(|err| CoreError::XmlParse(err.to_string()))?;
                    current_text.push_str(text);
                }
            }
            Ok(Event::End(e)) => {
                let raw_name = e.name();
                let local = local_name_str(raw_name.as_ref())?;
                match local {
                    "System" => in_system = false,
                    "EventID" if in_event_id => {
                        let trimmed = current_text.trim();
                        if !trimmed.is_empty() {
                            out.system.event_id = Some(parse_u32_field("EventID", trimmed)?);
                        }
                        in_event_id = false;
                        current_text.clear();
                    }
                    "EventRecordID" if in_record_id => {
                        let trimmed = current_text.trim();
                        if !trimmed.is_empty() {
                            out.system.record_id = Some(parse_u64_field("EventRecordID", trimmed)?);
                        }
                        in_record_id = false;
                        current_text.clear();
                    }
                    "Data" => {
                        if let Some(name) = current_data_name.take() {
                            if !name.is_empty() {
                                out.data.insert(name, std::mem::take(&mut current_text));
                            } else {
                                current_text.clear();
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => return Err(CoreError::XmlParse(err.to_string())),
            _ => {}
        }
        buf.clear();
    }

    Ok(out)
}

/// Parses a Diagnostics-Performance Event 100 XML record into a `BootRecord`.
///
/// Mirrors legacy `ConvertTo-BtBootRecord.ps1` semantics: when `BootStartTime` is missing or
/// unparseable, `boot_start_utc` falls back to `recorded_at_utc` and `start_known` is `false`.
pub fn parse_boot_event_100(
    xml: &str,
    recorded_at_override: Option<DateTime<Utc>>,
    firmware_ms: Option<u64>,
) -> Result<BootRecord, CoreError> {
    let parsed = parse_event_xml(xml)?;
    let recorded_at_utc = recorded_at_override
        .or(parsed.system.time_created_utc)
        .ok_or_else(|| CoreError::MissingField("TimeCreated/@SystemTime".to_string()))?;

    let boot_start_raw = parsed
        .data
        .get("BootStartTime")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let (boot_start_utc, start_known) = match boot_start_raw.as_deref() {
        Some(raw) => match parse_timestamp_utc(raw) {
            Some(ts) => (ts, true),
            None => (recorded_at_utc, false),
        },
        None => (recorded_at_utc, false),
    };

    let boot_type = BootType::from_raw(parsed.data.get("BootType").map(String::as_str));
    let is_degraded = parse_bool(
        parsed
            .data
            .get("BootIsDegradation")
            .or_else(|| parsed.data.get("BootIsDegraded"))
            .map(String::as_str),
    );
    let degradation = if is_degraded {
        let info = BootDegradationInfo {
            delta_ms: parse_optional_positive_u64(&parsed.data, "BootDegradationDelta"),
            is_step: parse_bool(parsed.data.get("BootIsStepDegradation").map(String::as_str)),
            is_gradual: parse_bool(
                parsed
                    .data
                    .get("BootIsGradualDegradation")
                    .map(String::as_str),
            ),
            root_cause_identified: parse_bool(
                parsed
                    .data
                    .get("BootIsRootCauseIdentified")
                    .map(String::as_str),
            ),
        };
        info.has_details().then_some(info)
    } else {
        None
    };

    let main_path_ms = parse_optional_u64(&parsed.data, "MainPathBootTime")?.unwrap_or(0);
    let post_boot_ms = parse_optional_u64(&parsed.data, "BootPostBootTime")?.unwrap_or(0);
    let total_ms =
        parse_optional_u64(&parsed.data, "BootTime")?.unwrap_or(main_path_ms + post_boot_ms);
    let user_logon_wait_ms =
        parse_optional_u64(&parsed.data, "UserLogonWaitDuration")?.unwrap_or(0);
    let startup_apps_count = parse_optional_u64(&parsed.data, "BootNumStartupApps")?
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(0);

    let smss_init_ms = parse_optional_u64(&parsed.data, "BootSmssInitTime")?
        .or(parse_optional_u64(&parsed.data, "BootSMSSInitTime")?);
    let explorer_init_ms = parse_optional_u64(&parsed.data, "BootExplorerInitTime")?;
    let winlogon_init_ms = parse_optional_u64(&parsed.data, "BootWinlogonInitTime")?
        .or(parse_optional_u64(&parsed.data, "BootWinLogonInitTime")?)
        .or_else(|| {
            // Windows 10/11 Event 100 v2 does not emit `BootWinlogonInitTime`; instead it splits
            // Winlogon initialization into user/machine profile processing and other logon init.
            let user_profile = parse_optional_u64(&parsed.data, "BootUserProfileProcessingTime")
                .ok()
                .flatten();
            let machine_profile =
                parse_optional_u64(&parsed.data, "BootMachineProfileProcessingTime")
                    .ok()
                    .flatten();
            let other_logon = parse_optional_u64(&parsed.data, "OtherLogonInitActivityDuration")
                .ok()
                .flatten();
            if user_profile.is_some() || machine_profile.is_some() || other_logon.is_some() {
                Some(
                    user_profile
                        .unwrap_or(0)
                        .saturating_add(machine_profile.unwrap_or(0))
                        .saturating_add(other_logon.unwrap_or(0)),
                )
            } else {
                let winlogon_start = parse_optional_u64(&parsed.data, "WinLogonStartTimeMS")
                    .ok()
                    .flatten()?;
                let explorer = explorer_init_ms?;
                main_path_ms.checked_sub(winlogon_start.saturating_add(explorer))
            }
        });
    let shell_startup_ms = parse_optional_u64(&parsed.data, "BootShellStartupTime")?
        .or(parse_optional_u64(&parsed.data, "BootShellInitTime")?);

    let phases = BootPhaseBreakdown {
        firmware_ms,
        hiber_read_ms: None,
        kernel_init_ms: parse_optional_u64(&parsed.data, "BootKernelInitTime")?,
        driver_init_ms: parse_optional_u64(&parsed.data, "BootDriverInitTime")?,
        devices_init_ms: parse_optional_u64(&parsed.data, "BootDevicesInitTime")?,
        prefetch_init_ms: parse_optional_u64(&parsed.data, "BootPrefetchInitTime")?,
        smss_init_ms,
        winlogon_init_ms,
        explorer_init_ms,
        shell_startup_ms,
        main_path_ms,
        post_boot_ms,
        total_ms,
        user_logon_wait_ms,
    };

    let boot_id = BootRecord::deterministic_id(start_known, boot_start_utc, recorded_at_utc);

    Ok(BootRecord {
        boot_id,
        boot_start_utc,
        recorded_at_utc,
        start_known,
        boot_start_raw,
        boot_type,
        is_degraded,
        degradation,
        firmware_ms,
        phases,
        startup_apps_count,
    })
}

/// Parses a Diagnostics-Performance Event 101–110 XML record into a `SlowdownItem`.
pub fn parse_slowdown_event(
    xml: &str,
    event_id_override: Option<u32>,
) -> Result<SlowdownItem, CoreError> {
    let parsed = parse_event_xml(xml)?;
    let event_id = event_id_override
        .or(parsed.system.event_id)
        .ok_or_else(|| CoreError::MissingField("EventID".to_string()))?;

    let kind =
        SlowdownKind::from_event_id(event_id).ok_or(CoreError::UnsupportedEvent(event_id))?;
    let placement = kind.default_placement();

    let boot_start_raw = parsed
        .data
        .get("StartTime")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    let name = parsed
        .data
        .get("Name")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let friendly_name = parsed
        .data
        .get("FriendlyName")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let display_name = match friendly_name.as_deref() {
        Some(friendly) if !name.is_empty() && friendly != name => {
            format!("{friendly} ({name})")
        }
        Some(friendly) if name.is_empty() => friendly.to_string(),
        _ => name.clone(),
    };

    let total_ms = parse_optional_u64(&parsed.data, "TotalTime")?.unwrap_or(0);
    let degradation_ms = parse_optional_u64(&parsed.data, "DegradationTime")?.unwrap_or(0);

    Ok(SlowdownItem {
        boot_start_raw,
        event_id,
        kind,
        placement,
        name,
        friendly_name,
        display_name,
        total_ms,
        degradation_ms,
    })
}

/// Parses a Shell-Core Operational event XML record (62170 logon anchor or 9705–9708 Run key).
///
/// Unlike legacy `ConvertTo-BtShellEvent.ps1`, quotes in `Command` are preserved intact so
/// callers can extract executable paths cleanly without losing quoted space boundaries.
pub fn parse_shell_core_event(xml: &str) -> Result<ParsedShellEvent, CoreError> {
    let parsed = parse_event_xml(xml)?;
    let event_id = parsed
        .system
        .event_id
        .ok_or_else(|| CoreError::MissingField("EventID".to_string()))?;
    let time_utc = parsed
        .system
        .time_created_utc
        .ok_or_else(|| CoreError::MissingField("TimeCreated/@SystemTime".to_string()))?;
    let record_id = parsed.system.record_id.unwrap_or(0);
    let process_id = parsed.system.process_id.unwrap_or(0);
    let user_sid = parsed.system.user_sid;

    match event_id {
        62170 => {
            let task_name = parsed
                .data
                .get("TaskName")
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            if task_name == "AllLogonTasks" {
                Ok(ParsedShellEvent::Anchor(LogonAnchor {
                    time_utc,
                    record_id,
                    process_id,
                    user_sid,
                    task_name,
                }))
            } else {
                Ok(ParsedShellEvent::Ignored { event_id })
            }
        }
        9705..=9708 => {
            // Preserve quotes inside Command; only trim surrounding whitespace.
            let command = parsed
                .data
                .get("Command")
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            let key_name = parsed
                .data
                .get("KeyName")
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            Ok(ParsedShellEvent::RunKey(RunKeyEvent {
                event_id,
                time_utc,
                record_id,
                process_id,
                user_sid,
                command,
                key_name,
            }))
        }
        _ => Ok(ParsedShellEvent::Ignored { event_id }),
    }
}

fn local_name_str(name: &[u8]) -> Result<&str, CoreError> {
    let raw = std::str::from_utf8(name).map_err(|err| CoreError::XmlParse(err.to_string()))?;
    Ok(raw.rsplit(':').next().unwrap_or(raw))
}

fn read_attr(e: &BytesStart<'_>, target: &[u8]) -> Result<Option<String>, CoreError> {
    for attr in e.attributes() {
        let attr = attr.map_err(|err| CoreError::XmlParse(err.to_string()))?;
        if attr.key.as_ref() == target {
            let value = attr
                .unescape_value()
                .map_err(|err| CoreError::XmlParse(err.to_string()))?;
            return Ok(Some(value.into_owned()));
        }
    }
    Ok(None)
}

fn read_time_created(e: &BytesStart<'_>, sys: &mut EventSystemMeta) -> Result<(), CoreError> {
    if let Some(raw) = read_attr(e, b"SystemTime")? {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let dt = parse_timestamp_utc(trimmed)
                .ok_or_else(|| CoreError::InvalidTimestamp(trimmed.to_string()))?;
            sys.time_created_utc = Some(dt);
        }
    }
    Ok(())
}

fn read_execution(e: &BytesStart<'_>, sys: &mut EventSystemMeta) -> Result<(), CoreError> {
    if let Some(raw) = read_attr(e, b"ProcessID")? {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            sys.process_id = Some(parse_u32_field("ProcessID", trimmed)?);
        }
    }
    Ok(())
}

fn read_security(e: &BytesStart<'_>, sys: &mut EventSystemMeta) -> Result<(), CoreError> {
    if let Some(raw) = read_attr(e, b"UserID")? {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            sys.user_sid = Some(trimmed.to_string());
        }
    }
    Ok(())
}

fn parse_timestamp_utc(raw: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

fn parse_bool(raw: Option<&str>) -> bool {
    matches!(
        raw.map(|s| s.trim().to_ascii_lowercase()).as_deref(),
        Some("true") | Some("1") | Some("yes")
    )
}

fn parse_optional_u64(
    data: &BTreeMap<String, String>,
    field: &str,
) -> Result<Option<u64>, CoreError> {
    let Some(raw) = data.get(field) else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    parse_u64_field(field, trimmed).map(Some)
}

/// Parses an optional supplementary positive `u64` diagnostic field without failing the parent
/// event if Windows emits `0`, a signed negative value, or a non-numeric placeholder.
fn parse_optional_positive_u64(data: &BTreeMap<String, String>, field: &str) -> Option<u64> {
    data.get(field)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|&v| v > 0)
}

fn parse_u64_field(field: &str, value: &str) -> Result<u64, CoreError> {
    value.parse::<u64>().map_err(|_| CoreError::InvalidField {
        field: field.to_string(),
        value: value.to_string(),
    })
}

fn parse_u32_field(field: &str, value: &str) -> Result<u32, CoreError> {
    value.parse::<u32>().map_err(|_| CoreError::InvalidField {
        field: field.to_string(),
        value: value.to_string(),
    })
}

/// Maximum timestamp delta (in seconds) allowed when matching Kernel-Boot Event 27 to Event 100.
pub const KERNEL_BOOT_TYPE_CORRELATION_WINDOW_SECS: i64 = 120;

/// Parsed `Microsoft-Windows-Kernel-Boot` Event ID 27 record carrying the true Windows boot type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KernelBootTypeEvent {
    pub time_created_utc: DateTime<Utc>,
    pub boot_type: BootType,
}

/// Parses a `System` channel `Microsoft-Windows-Kernel-Boot` Event 27 XML record.
pub fn parse_kernel_boot_type_event(xml: &str) -> Result<KernelBootTypeEvent, CoreError> {
    let parsed = parse_event_xml(xml)?;
    let time_created_utc = parsed
        .system
        .time_created_utc
        .ok_or_else(|| CoreError::MissingField("TimeCreated/@SystemTime".to_string()))?;
    let boot_type = BootType::from_raw(parsed.data.get("BootType").map(String::as_str));
    Ok(KernelBootTypeEvent {
        time_created_utc,
        boot_type,
    })
}

/// Populates `BootType` on `records` whose `boot_type` is `Unknown` by matching the closest
/// `Kernel-Boot` Event 27 within `±KERNEL_BOOT_TYPE_CORRELATION_WINDOW_SECS`.
pub fn apply_kernel_boot_types(records: &mut [BootRecord], kernel_events: &[KernelBootTypeEvent]) {
    let window_ms = KERNEL_BOOT_TYPE_CORRELATION_WINDOW_SECS * 1000;
    for record in records {
        if record.boot_type != BootType::Unknown {
            continue;
        }
        let anchor = if record.start_known {
            record.boot_start_utc
        } else {
            let total_ms = i64::try_from(record.phases.total_ms).unwrap_or(i64::MAX);
            record.recorded_at_utc - chrono::Duration::milliseconds(total_ms)
        };
        let best = kernel_events
            .iter()
            .filter(|ev| ev.boot_type != BootType::Unknown)
            .filter_map(|ev| {
                let delta_ms = (ev.time_created_utc - anchor).num_milliseconds();
                let abs_ms = delta_ms.abs();
                if abs_ms <= window_ms {
                    // Tie-break preferring Event 27 emitted at or shortly after boot start.
                    let penalty = if delta_ms >= -15_000 { 0u8 } else { 1u8 };
                    Some(((abs_ms, penalty), ev.boot_type))
                } else {
                    None
                }
            })
            .min_by_key(|(key, _)| *key);
        if let Some((_, boot_type)) = best {
            record.boot_type = boot_type;
        }
    }
}

/// Maximum timestamp delta (in seconds) within which a synthesized resume record is considered
/// the same boot as an existing Diagnostics-Performance Event 100 record.
pub const RESUME_EVENT100_DEDUP_WINDOW_SECS: i64 = 30;

/// Parsed `System` channel `Microsoft-Windows-Kernel-Boot` Event ID 30 record containing UEFI POST
/// firmware timing (`StartOSImageStart`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KernelBootFirmwareEvent {
    pub time_created_utc: DateTime<Utc>,
    pub firmware_ms: Option<u64>,
}

/// Parses a `System` channel `Microsoft-Windows-Kernel-Boot` Event 30 XML record.
pub fn parse_kernel_boot_firmware_event(xml: &str) -> Result<KernelBootFirmwareEvent, CoreError> {
    let parsed = parse_event_xml(xml)?;
    let time_created_utc = parsed
        .system
        .time_created_utc
        .ok_or_else(|| CoreError::MissingField("TimeCreated/@SystemTime".to_string()))?;
    let firmware_ms = parse_optional_u64(&parsed.data, "StartOSImageStart")?.filter(|&v| v > 0);
    Ok(KernelBootFirmwareEvent {
        time_created_utc,
        firmware_ms,
    })
}

/// Parsed `System` channel `Microsoft-Windows-Power-Troubleshooter` Event ID 1 record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerTroubleshooterEvent {
    pub time_created_utc: DateTime<Utc>,
    pub sleep_time_utc: Option<DateTime<Utc>>,
    pub wake_time_utc: Option<DateTime<Utc>>,
    pub target_state: Option<u32>,
    pub effective_state: Option<u32>,
    pub bios_init_ms: Option<u64>,
    pub hiber_read_ms: Option<u64>,
    pub driver_init_ms: Option<u64>,
    pub wake_duration_ms: Option<u64>,
}

/// Parses a `System` channel `Microsoft-Windows-Power-Troubleshooter` Event 1 XML record.
pub fn parse_power_troubleshooter_event(xml: &str) -> Result<PowerTroubleshooterEvent, CoreError> {
    let parsed = parse_event_xml(xml)?;
    let time_created_utc = parsed
        .system
        .time_created_utc
        .ok_or_else(|| CoreError::MissingField("TimeCreated/@SystemTime".to_string()))?;

    let sleep_time_utc = parsed
        .data
        .get("SleepTime")
        .and_then(|s| parse_timestamp_utc(s.trim()));
    let wake_time_utc = parsed
        .data
        .get("WakeTime")
        .and_then(|s| parse_timestamp_utc(s.trim()));
    let target_state =
        parse_optional_u64(&parsed.data, "TargetState")?.and_then(|v| u32::try_from(v).ok());
    let effective_state =
        parse_optional_u64(&parsed.data, "EffectiveState")?.and_then(|v| u32::try_from(v).ok());

    Ok(PowerTroubleshooterEvent {
        time_created_utc,
        sleep_time_utc,
        wake_time_utc,
        target_state,
        effective_state,
        bios_init_ms: parse_optional_u64(&parsed.data, "BiosInitDuration")?,
        hiber_read_ms: parse_optional_u64(&parsed.data, "HiberReadDuration")?,
        driver_init_ms: parse_optional_u64(&parsed.data, "DriverInitDuration")?,
        wake_duration_ms: parse_optional_u64(&parsed.data, "WakeDuration")?,
    })
}

/// Parsed `Microsoft-Windows-Diagnostics-Performance/Operational` Event ID 300 record
/// (Standby/Hibernate resume telemetry on Windows builds that emit Event 300).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandbyResumeEvent300 {
    pub time_created_utc: DateTime<Utc>,
    pub start_time_utc: Option<DateTime<Utc>>,
    pub start_time_raw: Option<String>,
    pub total_ms: Option<u64>,
    pub hiber_read_ms: Option<u64>,
    pub devices_init_ms: Option<u64>,
    pub bios_init_ms: Option<u64>,
    pub is_degraded: bool,
    pub degradation: Option<BootDegradationInfo>,
}

/// Parses a `Diagnostics-Performance` Event 300 XML record (optional enrichment/fallback).
pub fn parse_standby_resume_event_300(xml: &str) -> Result<StandbyResumeEvent300, CoreError> {
    let parsed = parse_event_xml(xml)?;
    let time_created_utc = parsed
        .system
        .time_created_utc
        .ok_or_else(|| CoreError::MissingField("TimeCreated/@SystemTime".to_string()))?;

    let start_time_raw = parsed
        .data
        .get("ResumeStartTime")
        .or_else(|| parsed.data.get("StartTime"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let start_time_utc = start_time_raw.as_deref().and_then(parse_timestamp_utc);

    let total_ms = parse_optional_u64(&parsed.data, "StandbyResumeTotal")?
        .or(parse_optional_u64(&parsed.data, "ResumeDuration")?);
    let hiber_read_ms = parse_optional_u64(&parsed.data, "StandbyResumeHibernateRead")?
        .or(parse_optional_u64(&parsed.data, "HiberReadDuration")?)
        .or(parse_optional_u64(&parsed.data, "HiberReadTime")?);
    let devices_init_ms = parse_optional_u64(&parsed.data, "StandbyResumeDevicesInit")?
        .or(parse_optional_u64(&parsed.data, "ResumeDevicesDuration")?)
        .or(parse_optional_u64(&parsed.data, "ResumeDevicesTime")?)
        .or(parse_optional_u64(&parsed.data, "DeviceResumeTime")?);
    let bios_init_ms = parse_optional_u64(&parsed.data, "BiosInitDuration")?
        .or(parse_optional_u64(&parsed.data, "BiosInitTime")?)
        .or(parse_optional_u64(&parsed.data, "ResumeBiosInitTime")?);
    let is_degraded = parse_bool(
        parsed
            .data
            .get("IsDegradation")
            .or_else(|| parsed.data.get("ResumeIsDegradation"))
            .or_else(|| parsed.data.get("StandbyIsDegradation"))
            .map(String::as_str),
    );
    let degradation = if is_degraded {
        let delta_ms = parse_optional_positive_u64(&parsed.data, "ResumeDegradationDelta")
            .or_else(|| parse_optional_positive_u64(&parsed.data, "StandbyDegradationDelta"))
            .or_else(|| parse_optional_positive_u64(&parsed.data, "DegradationDelta"));
        let is_step = parse_bool(
            parsed
                .data
                .get("ResumeIsStepDegradation")
                .or_else(|| parsed.data.get("StandbyIsStepDegradation"))
                .or_else(|| parsed.data.get("IsStepDegradation"))
                .map(String::as_str),
        );
        let is_gradual = parse_bool(
            parsed
                .data
                .get("ResumeIsGradualDegradation")
                .or_else(|| parsed.data.get("StandbyIsGradualDegradation"))
                .or_else(|| parsed.data.get("IsGradualDegradation"))
                .map(String::as_str),
        );
        let root_cause_identified = parse_bool(
            parsed
                .data
                .get("ResumeIsRootCauseIdentified")
                .or_else(|| parsed.data.get("StandbyIsRootCauseIdentified"))
                .or_else(|| parsed.data.get("IsRootCauseIdentified"))
                .map(String::as_str),
        );
        let info = BootDegradationInfo {
            delta_ms,
            is_step,
            is_gradual,
            root_cause_identified,
        };
        info.has_details().then_some(info)
    } else {
        None
    };

    Ok(StandbyResumeEvent300 {
        time_created_utc,
        start_time_utc,
        start_time_raw,
        total_ms,
        hiber_read_ms,
        devices_init_ms,
        bios_init_ms,
        is_degraded,
        degradation,
    })
}

fn find_matching_resume_kb27(
    anchor: DateTime<Utc>,
    kernel_types: &[KernelBootTypeEvent],
) -> Option<KernelBootTypeEvent> {
    let window_ms = KERNEL_BOOT_TYPE_CORRELATION_WINDOW_SECS * 1000;
    kernel_types
        .iter()
        .copied()
        .filter(|ev| matches!(ev.boot_type, BootType::FastStartup | BootType::Hibernate))
        .filter_map(|ev| {
            let abs_ms = (ev.time_created_utc - anchor).num_milliseconds().abs();
            (abs_ms <= window_ms).then_some((abs_ms, ev))
        })
        .min_by_key(|(abs_ms, _)| *abs_ms)
        .map(|(_, ev)| ev)
}

fn find_matching_kb30_firmware(
    anchor: DateTime<Utc>,
    kernel_firmware: &[KernelBootFirmwareEvent],
) -> Option<u64> {
    let window_ms = 60_000i64;
    kernel_firmware
        .iter()
        .filter_map(|ev| {
            let fw = ev.firmware_ms?;
            let abs_ms = (ev.time_created_utc - anchor).num_milliseconds().abs();
            (abs_ms <= window_ms).then_some((abs_ms, fw))
        })
        .min_by_key(|(abs_ms, _)| *abs_ms)
        .map(|(_, fw)| fw)
}

fn overlaps_existing_event100(
    existing_event100: &[BootRecord],
    resume_start_utc: DateTime<Utc>,
    kb27_time: Option<DateTime<Utc>>,
) -> bool {
    let window_ms = RESUME_EVENT100_DEDUP_WINDOW_SECS * 1000;
    existing_event100.iter().any(|e100| {
        if e100.boot_type == BootType::Cold {
            // A confirmed Cold Boot is never the same event as a Fast Startup or Hibernate resume
            // unless their start timestamps are virtually identical (<= 10s).
            let same_instant = (e100.boot_start_utc - resume_start_utc)
                .num_milliseconds()
                .abs()
                <= 10_000;
            return same_instant;
        }
        let near_start = (e100.boot_start_utc - resume_start_utc)
            .num_milliseconds()
            .abs()
            <= window_ms;
        let near_kb27 = kb27_time
            .is_some_and(|kb| (e100.boot_start_utc - kb).num_milliseconds().abs() <= window_ms);
        near_start || near_kb27
    })
}

/// Synthesizes Fast Startup (`BootType::FastStartup`) and Hibernate Resume (`BootType::Hibernate`)
/// [`BootRecord`] entries from `Power-Troubleshooter` Event 1, `Kernel-Boot` Events 27 & 30, and
/// optional `Diagnostics-Performance` Event 300 records.
///
/// Normal S3 / Modern Standby sleep wakes are strictly excluded: a resume event is emitted only
/// when it matches a `Kernel-Boot` Event 27 with `BootType` 1 or 2, OR when a `Power-Troubleshooter`
/// Event 1 reports `EffectiveState == 5` (ACPI S4 / Hibernate). Any resume already covered by an
/// existing Event 100 record is deduplicated out.
pub fn synthesize_resume_boot_records(
    existing_event100: &[BootRecord],
    kernel_types: &[KernelBootTypeEvent],
    power_events: &[PowerTroubleshooterEvent],
    kernel_firmware: &[KernelBootFirmwareEvent],
    event_300s: &[StandbyResumeEvent300],
) -> Vec<BootRecord> {
    let mut synthesized: Vec<BootRecord> = Vec::new();
    let mut consumed_e300 = vec![false; event_300s.len()];

    for pt in power_events {
        let anchor = pt.wake_time_utc.unwrap_or(pt.time_created_utc);
        let matched_kb27 = find_matching_resume_kb27(anchor, kernel_types);

        let boot_type = if let Some(kb) = matched_kb27 {
            kb.boot_type
        } else if pt.effective_state == Some(5) {
            if pt.target_state == Some(6) {
                BootType::FastStartup
            } else {
                BootType::Hibernate
            }
        } else {
            // Normal S3/S0ix sleep wake — never mix into boot history.
            continue;
        };

        // Match optional Diagnostics-Performance Event 300 within ±60s for enrichment.
        let matched_e300_idx = event_300s
            .iter()
            .enumerate()
            .filter(|(idx, _)| !consumed_e300[*idx])
            .filter_map(|(idx, ev)| {
                let abs_ms = (ev.time_created_utc - pt.time_created_utc)
                    .num_milliseconds()
                    .abs();
                (abs_ms <= 60_000).then_some((abs_ms, idx))
            })
            .min_by_key(|(abs_ms, _)| *abs_ms)
            .map(|(_, idx)| idx);

        let matched_e300 = matched_e300_idx.map(|idx| {
            consumed_e300[idx] = true;
            &event_300s[idx]
        });

        let kb30_fw = find_matching_kb30_firmware(
            matched_kb27.map(|kb| kb.time_created_utc).unwrap_or(anchor),
            kernel_firmware,
        );

        let firmware_ms = pt
            .bios_init_ms
            .filter(|&v| v > 0)
            .or_else(|| matched_e300.and_then(|e| e.bios_init_ms).filter(|&v| v > 0))
            .or(kb30_fw);

        let hiber_read_ms = pt
            .hiber_read_ms
            .or_else(|| matched_e300.and_then(|e| e.hiber_read_ms));
        let driver_init_ms = pt.driver_init_ms;
        let devices_init_ms = matched_e300.and_then(|e| e.devices_init_ms);

        let combined_resume_ms = hiber_read_ms
            .unwrap_or(0)
            .saturating_add(pt.wake_duration_ms.unwrap_or(0));
        let main_path_ms = if combined_resume_ms > 0 {
            combined_resume_ms
        } else {
            matched_e300.and_then(|e| e.total_ms).unwrap_or(0)
        };
        let total_ms = main_path_ms;

        let main_path_i64 = i64::try_from(main_path_ms).unwrap_or(i64::MAX);
        let hiber_read_i64 = i64::try_from(hiber_read_ms.unwrap_or(0)).unwrap_or(0);
        let (boot_start_utc, start_known) = if let Some(wake) = pt.wake_time_utc {
            (wake - chrono::Duration::milliseconds(main_path_i64), true)
        } else if let Some(kb) = matched_kb27 {
            (
                kb.time_created_utc - chrono::Duration::milliseconds(hiber_read_i64),
                true,
            )
        } else {
            (
                pt.time_created_utc - chrono::Duration::milliseconds(main_path_i64),
                false,
            )
        };

        if overlaps_existing_event100(
            existing_event100,
            boot_start_utc,
            matched_kb27.map(|kb| kb.time_created_utc),
        ) {
            continue;
        }

        let recorded_at_utc = match matched_kb27 {
            Some(kb) => pt.time_created_utc.max(kb.time_created_utc),
            None => pt.time_created_utc,
        };
        let boot_id = BootRecord::deterministic_id(start_known, boot_start_utc, recorded_at_utc);
        if synthesized.iter().any(|r| r.boot_id == boot_id) {
            continue;
        }

        synthesized.push(BootRecord {
            boot_id,
            boot_start_utc,
            recorded_at_utc,
            start_known,
            boot_start_raw: Some(boot_start_utc.to_rfc3339()),
            boot_type,
            is_degraded: matched_e300.is_some_and(|e| e.is_degraded),
            degradation: matched_e300.and_then(|e| e.degradation.clone()),
            firmware_ms,
            phases: BootPhaseBreakdown {
                firmware_ms,
                hiber_read_ms,
                kernel_init_ms: None,
                driver_init_ms,
                devices_init_ms,
                prefetch_init_ms: None,
                smss_init_ms: None,
                winlogon_init_ms: None,
                explorer_init_ms: None,
                shell_startup_ms: None,
                main_path_ms,
                post_boot_ms: 0,
                total_ms,
                user_logon_wait_ms: 0,
            },
            startup_apps_count: 0,
        });
    }

    // Fallback: unmatched Diagnostics-Performance Event 300 entries correlated with Kernel-Boot 27
    // (FastStartup or Hibernate only — normal S3 sleep Event 300s without KB27 1/2 are excluded).
    for (idx, e300) in event_300s.iter().enumerate() {
        if consumed_e300[idx] {
            continue;
        }
        let anchor = e300.start_time_utc.unwrap_or(e300.time_created_utc);
        let Some(kb) = find_matching_resume_kb27(anchor, kernel_types)
            .or_else(|| find_matching_resume_kb27(e300.time_created_utc, kernel_types))
        else {
            continue;
        };

        let kb30_fw = find_matching_kb30_firmware(kb.time_created_utc, kernel_firmware);
        let firmware_ms = e300.bios_init_ms.filter(|&v| v > 0).or(kb30_fw);
        let hiber_read_ms = e300.hiber_read_ms;
        let main_path_ms = e300.total_ms.unwrap_or_else(|| hiber_read_ms.unwrap_or(0));
        let total_ms = main_path_ms;

        let hiber_i64 = i64::try_from(hiber_read_ms.unwrap_or(0)).unwrap_or(0);
        let boot_start_utc = e300
            .start_time_utc
            .unwrap_or_else(|| kb.time_created_utc - chrono::Duration::milliseconds(hiber_i64));
        let recorded_at_utc = e300.time_created_utc.max(kb.time_created_utc);

        if overlaps_existing_event100(existing_event100, boot_start_utc, Some(kb.time_created_utc))
        {
            continue;
        }
        if synthesized.iter().any(|r| {
            (r.boot_start_utc - boot_start_utc).num_seconds().abs()
                <= RESUME_EVENT100_DEDUP_WINDOW_SECS
        }) {
            continue;
        }

        let boot_id = BootRecord::deterministic_id(true, boot_start_utc, recorded_at_utc);
        synthesized.push(BootRecord {
            boot_id,
            boot_start_utc,
            recorded_at_utc,
            start_known: true,
            boot_start_raw: e300
                .start_time_raw
                .clone()
                .or_else(|| Some(boot_start_utc.to_rfc3339())),
            boot_type: kb.boot_type,
            is_degraded: e300.is_degraded,
            degradation: e300.degradation.clone(),
            firmware_ms,
            phases: BootPhaseBreakdown {
                firmware_ms,
                hiber_read_ms,
                kernel_init_ms: None,
                driver_init_ms: None,
                devices_init_ms: e300.devices_init_ms,
                prefetch_init_ms: None,
                smss_init_ms: None,
                winlogon_init_ms: None,
                explorer_init_ms: None,
                shell_startup_ms: None,
                main_path_ms,
                post_boot_ms: 0,
                total_ms,
                user_logon_wait_ms: 0,
            },
            startup_apps_count: 0,
        });
    }

    synthesized.sort_by_key(|r| std::cmp::Reverse(r.boot_start_utc));
    synthesized
}
