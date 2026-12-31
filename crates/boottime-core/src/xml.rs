use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use crate::error::CoreError;
use crate::model::{
    BootPhaseBreakdown, BootRecord, BootType, LogonAnchor, RunKeyEvent, SlowdownItem, SlowdownKind,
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
    let winlogon_init_ms = parse_optional_u64(&parsed.data, "BootWinlogonInitTime")?
        .or(parse_optional_u64(&parsed.data, "BootWinLogonInitTime")?);
    let shell_startup_ms = parse_optional_u64(&parsed.data, "BootShellStartupTime")?
        .or(parse_optional_u64(&parsed.data, "BootShellInitTime")?);

    let phases = BootPhaseBreakdown {
        firmware_ms,
        kernel_init_ms: parse_optional_u64(&parsed.data, "BootKernelInitTime")?,
        driver_init_ms: parse_optional_u64(&parsed.data, "BootDriverInitTime")?,
        devices_init_ms: parse_optional_u64(&parsed.data, "BootDevicesInitTime")?,
        prefetch_init_ms: parse_optional_u64(&parsed.data, "BootPrefetchInitTime")?,
        smss_init_ms,
        winlogon_init_ms,
        explorer_init_ms: parse_optional_u64(&parsed.data, "BootExplorerInitTime")?,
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
