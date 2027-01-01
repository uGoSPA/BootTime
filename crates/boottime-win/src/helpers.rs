//! OS-agnostic helpers for Windows telemetry formats, SDDL ACL descriptors, `StartupApproved`
//! binary blobs, task/service classification, and `wevtutil` output parsing.
//!
//! Everything in this module compiles and is unit-tested on both Linux and Windows.

use std::path::PathBuf;

use boottime_core::{ControlCapability, ReadStatus, StartupSourceKind, StartupState, StartupTier};
use chrono::{DateTime, Utc};

/// Number of 100-nanosecond intervals between the Windows FILETIME epoch (`1601-01-01T00:00:00Z`)
/// and the Unix epoch (`1970-01-01T00:00:00Z`).
const FILETIME_UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;

/// Decodes a Windows `StartupApproved` `REG_BINARY` value into a [`StartupState`].
///
/// Windows stores a 12-byte blob (4-byte flags + 8-byte little-endian FILETIME when disabled) under
/// `Explorer\StartupApproved\{Run,Run32,StartupFolder}`. Empty blobs or a leading `0x00` byte are
/// treated as [`StartupState::Unknown`]. For non-zero first bytes, bit 0 indicates disabled state
/// (e.g. `0x02`/`0x06` → `Enabled`, `0x03`/`0x07` → `Disabled`).
pub fn decode_startup_approved(bytes: &[u8]) -> StartupState {
    let Some(&first) = bytes.first() else {
        return StartupState::Unknown;
    };
    if first == 0x00 {
        return StartupState::Unknown;
    }
    if first & 0x01 == 0 {
        StartupState::Enabled
    } else {
        StartupState::Disabled
    }
}

/// Encodes a Windows 12-byte `StartupApproved` `REG_BINARY` value.
///
/// - `enabled = true`: byte 0 is `0x02`, remaining bytes are `0x00`.
/// - `enabled = false`: byte 0 is `0x03`, bytes `1..4` are `0x00`, and bytes `4..12` contain
///   `timestamp_filetime` in little-endian byte order.
pub fn encode_startup_approved(enabled: bool, timestamp_filetime: u64) -> [u8; 12] {
    let mut buf = [0u8; 12];
    if enabled {
        buf[0] = 0x02;
    } else {
        buf[0] = 0x03;
        buf[4..12].copy_from_slice(&timestamp_filetime.to_le_bytes());
    }
    buf
}

/// Converts a UTC timestamp into a Windows FILETIME value (100-ns ticks since 1601-01-01 UTC).
///
/// Timestamps prior to the Windows epoch saturate to `0`.
pub fn unix_to_filetime(dt: DateTime<Utc>) -> u64 {
    let secs = dt.timestamp();
    let nanos = i64::from(dt.timestamp_subsec_nanos());
    let ticks_since_unix = secs.saturating_mul(10_000_000).saturating_add(nanos / 100);
    let filetime = ticks_since_unix.saturating_add(FILETIME_UNIX_EPOCH_TICKS);
    if filetime <= 0 {
        0
    } else {
        filetime as u64
    }
}

/// Checks whether the DACL section of an SDDL string contains an allow ACE granting read access
/// (`0x1` or equivalent generic/file read rights such as `GR`/`GA`/`FR`/`FA`) to `sid`.
///
/// Matching is case-insensitive and ignores SACL (`S:`) entries and non-allow ACEs.
pub fn sddl_has_read_ace(sddl: &str, sid: &str) -> bool {
    let target_sid = sid.trim();
    if target_sid.is_empty() {
        return false;
    }

    let Some(dacl) = extract_dacl_section(sddl) else {
        return false;
    };

    for ace in iter_aces(dacl) {
        let parts: Vec<&str> = ace.split(';').collect();
        if parts.len() != 6 {
            continue;
        }
        let ace_type = parts[0].trim();
        let rights = parts[2].trim();
        let ace_sid = parts[5].trim();

        if !ace_type.eq_ignore_ascii_case("A") {
            continue;
        }
        if !ace_sid.eq_ignore_ascii_case(target_sid) {
            continue;
        }
        if rights_grant_read(rights) {
            return true;
        }
    }

    false
}

/// Idempotently appends `(A;;0x1;;;<sid>)` to the DACL of an SDDL string before any `S:` SACL
/// section, preserving existing SDDL components intact.
///
/// If `sddl_has_read_ace(sddl, sid)` is already `true`, returns `sddl` unchanged.
pub fn sddl_append_read_ace(sddl: &str, sid: &str) -> String {
    let trimmed_sid = sid.trim();
    if trimmed_sid.is_empty() || sddl_has_read_ace(sddl, trimmed_sid) {
        return sddl.to_string();
    }

    let ace = format!("(A;;0x1;;;{trimmed_sid})");
    let sacl_idx = find_section_marker(sddl, "S:");
    let dacl_idx = find_section_marker(sddl, "D:");

    match (dacl_idx, sacl_idx) {
        (Some(_), Some(s_pos)) => {
            let mut out = String::with_capacity(sddl.len() + ace.len());
            out.push_str(&sddl[..s_pos]);
            out.push_str(&ace);
            out.push_str(&sddl[s_pos..]);
            out
        }
        (Some(_), None) => {
            let mut out = String::with_capacity(sddl.len() + ace.len());
            out.push_str(sddl);
            out.push_str(&ace);
            out
        }
        (None, Some(s_pos)) => {
            let mut out = String::with_capacity(sddl.len() + 2 + ace.len());
            out.push_str(&sddl[..s_pos]);
            out.push_str("D:");
            out.push_str(&ace);
            out.push_str(&sddl[s_pos..]);
            out
        }
        (None, None) => {
            let mut out = String::with_capacity(sddl.len() + 2 + ace.len());
            out.push_str(sddl);
            out.push_str("D:");
            out.push_str(&ace);
            out
        }
    }
}

/// Removes allow-read DACL ACEs (`A` with read rights) matching `sid` (case-insensitive) from
/// an SDDL string while preserving the Owner/Group prefix, DACL flags, all non-matching/deny/non-read
/// ACEs, and any `S:` SACL suffix verbatim.
pub fn sddl_remove_read_ace(sddl: &str, sid: &str) -> String {
    let target_sid = sid.trim();
    if target_sid.is_empty() {
        return sddl.to_string();
    }

    let Some(d_pos) = find_section_marker(sddl, "D:") else {
        return sddl.to_string();
    };

    let prefix = &sddl[..d_pos + 2];
    let after_d = &sddl[d_pos + 2..];
    let (dacl, suffix) = match find_section_marker(after_d, "S:") {
        Some(s_rel) => (&after_d[..s_rel], &after_d[s_rel..]),
        None => (after_d, ""),
    };

    // Preserve any DACL flags before the first ACE (e.g. "P", "AI", "AR").
    let first_ace = dacl.find('(').unwrap_or(dacl.len());
    let dacl_flags = &dacl[..first_ace];

    let mut rebuilt = String::with_capacity(sddl.len());
    rebuilt.push_str(prefix);
    rebuilt.push_str(dacl_flags);

    let mut rest = &dacl[first_ace..];
    while let Some(open) = rest.find('(') {
        if open > 0 {
            rebuilt.push_str(&rest[..open]);
        }
        let Some(close_rel) = rest[open..].find(')') else {
            rebuilt.push_str(&rest[open..]);
            rest = "";
            break;
        };
        let close = open + close_rel;
        let ace_body = &rest[open + 1..close];
        let parts: Vec<&str> = ace_body.split(';').collect();
        let should_remove = parts.len() == 6
            && parts[0].trim().eq_ignore_ascii_case("A")
            && parts[5].trim().eq_ignore_ascii_case(target_sid)
            && rights_grant_read(parts[2].trim());
        if !should_remove {
            rebuilt.push_str(&rest[open..=close]);
        }
        rest = &rest[close + 1..];
    }
    rebuilt.push_str(rest);
    rebuilt.push_str(suffix);
    rebuilt
}

/// Returns the NSIS command-line arguments for a one-click in-place update.
///
/// - GUI launches pass `/P /UPDATE /R`: passive progress bar only (no uninstall prompt or wizard),
///   auto-close, and automatically relaunch `BootTime.exe` when done.
/// - CLI launches pass `/P /UPDATE`: zero-click passive progress bar that auto-closes without
///   relaunching the GUI, so users see real progress and any errors instead of silent aborts.
pub fn build_nsis_update_args(launched_from_gui: bool) -> &'static str {
    if launched_from_gui {
        "/P /UPDATE /R"
    } else {
        "/P /UPDATE"
    }
}

/// Returns the default backup file path used to store the original event-log SDDL before granting
/// read-only access.
///
/// - Windows: `%LOCALAPPDATA%\BootTime\eventlog-acl-backup.txt`
/// - Non-Windows: `$XDG_DATA_HOME/boottime/eventlog-acl-backup.txt` or
///   `$HOME/.local/share/boottime/eventlog-acl-backup.txt`
pub fn default_acl_backup_path() -> PathBuf {
    let local_appdata = std::env::var("LOCALAPPDATA").ok();
    let user_profile = std::env::var("USERPROFILE").ok();
    let xdg_data_home = std::env::var("XDG_DATA_HOME").ok();
    let home = std::env::var("HOME").ok();
    resolve_acl_backup_path(
        cfg!(windows),
        local_appdata.as_deref(),
        user_profile.as_deref(),
        xdg_data_home.as_deref(),
        home.as_deref(),
    )
}

/// Pure helper that resolves the ACL backup path from explicit environment values.
pub fn resolve_acl_backup_path(
    is_windows: bool,
    local_appdata: Option<&str>,
    user_profile: Option<&str>,
    xdg_data_home: Option<&str>,
    home: Option<&str>,
) -> PathBuf {
    fn non_empty(v: Option<&str>) -> Option<&str> {
        v.map(str::trim).filter(|s| !s.is_empty())
    }

    if is_windows {
        if let Some(dir) = non_empty(local_appdata) {
            return PathBuf::from(dir)
                .join("BootTime")
                .join("eventlog-acl-backup.txt");
        }
        if let Some(profile) = non_empty(user_profile) {
            return PathBuf::from(profile)
                .join("AppData")
                .join("Local")
                .join("BootTime")
                .join("eventlog-acl-backup.txt");
        }
        PathBuf::from("BootTime").join("eventlog-acl-backup.txt")
    } else {
        if let Some(xdg) = non_empty(xdg_data_home) {
            return PathBuf::from(xdg)
                .join("boottime")
                .join("eventlog-acl-backup.txt");
        }
        if let Some(home_dir) = non_empty(home) {
            return PathBuf::from(home_dir)
                .join(".local")
                .join("share")
                .join("boottime")
                .join("eventlog-acl-backup.txt");
        }
        PathBuf::from(".local")
            .join("share")
            .join("boottime")
            .join("eventlog-acl-backup.txt")
    }
}

/// Classifies a Windows event-log command or PowerShell error message into a [`ReadStatus`].
pub fn classify_win_event_error(message: &str) -> ReadStatus {
    let lower = message.to_ascii_lowercase();
    if lower.contains("no events were found") || lower.contains("nomatchingeventsfound") {
        ReadStatus::Empty
    } else if lower.contains("unauthorizedaccessexception")
        || lower.contains("access is denied")
        || lower.contains("error 5")
        || lower.contains("privilege is not held")
    {
        ReadStatus::AccessDenied
    } else {
        ReadStatus::Error
    }
}

/// Returns `true` when `folder_path` belongs to the Windows built-in `\Microsoft\Windows\*`
/// scheduled task hierarchy.
pub fn is_system_task_folder(folder_path: &str) -> bool {
    let normalized = folder_path.trim().replace('/', "\\");
    if normalized.is_empty() {
        return false;
    }
    let rooted = if normalized.starts_with('\\') {
        normalized
    } else {
        format!("\\{normalized}")
    };
    let lower = rooted.to_ascii_lowercase();
    let trimmed = lower.trim_end_matches('\\');
    trimmed == "\\microsoft\\windows" || trimmed.starts_with("\\microsoft\\windows\\")
}

/// Maps a registry startup source kind to its ADR-0004 scan tier.
pub fn parse_registry_run_source_tier(source_kind: StartupSourceKind) -> StartupTier {
    match source_kind {
        StartupSourceKind::AdvancedAutorun => StartupTier::Advanced,
        StartupSourceKind::RegistryRun
        | StartupSourceKind::RegistryRunOnce
        | StartupSourceKind::RegistryPolicyRun
        | StartupSourceKind::StartupFolder
        | StartupSourceKind::MsixStartupTask
        | StartupSourceKind::ScheduledTask
        | StartupSourceKind::WindowsService => StartupTier::Default,
    }
}

/// Converts a Windows Service Control Manager `Start` value (`SERVICE_*_START`) and its
/// `DelayedAutostart` flag into `(StartupState, is_delayed_auto)`.
///
/// - `0` (`SERVICE_BOOT_START`) / `1` (`SERVICE_SYSTEM_START`) → `(Enabled, false)`
/// - `2` (`SERVICE_AUTO_START`) → `(Enabled, delayed)`
/// - `4` (`SERVICE_DISABLED`) → `(Disabled, false)`
/// - `3` (`SERVICE_DEMAND_START` / Manual) or unrecognized values → `(Unknown, false)`
pub fn parse_service_start_type(start_type: u32, delayed: bool) -> (StartupState, bool) {
    match start_type {
        0 | 1 => (StartupState::Enabled, false),
        2 => (StartupState::Enabled, delayed),
        4 => (StartupState::Disabled, false),
        _ => (StartupState::Unknown, false),
    }
}

/// Returns `true` only for startup capabilities that BootTime permits toggling (ADR-0004).
pub fn can_toggle_capability(capability: ControlCapability) -> bool {
    matches!(
        capability,
        ControlCapability::Toggleable | ControlCapability::ElevationRequired
    )
}

/// Splits concatenated `<Event ...>...</Event>` XML documents emitted by `wevtutil qe /f:xml`
/// (with or without a surrounding `<Events>` element).
pub fn split_event_xml_documents(raw: &str) -> Vec<&str> {
    let mut docs = Vec::new();
    let mut cursor = 0;

    while let Some(rel_start) = find_event_open_tag(&raw[cursor..]) {
        let start = cursor + rel_start;
        let search_from = start;
        let Some(rel_end) = raw[search_from..].find("</Event>") else {
            break;
        };
        let end = search_from + rel_end + "</Event>".len();
        docs.push(&raw[start..end]);
        cursor = end;
    }

    docs
}

/// Extracts the `channelAccess` SDDL string from `wevtutil gl <channel>` stdout.
pub fn extract_sddl_from_wevtutil_gl(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some((key, value)) = trimmed.split_once(':') {
            if key.trim().eq_ignore_ascii_case("channelAccess") {
                let sddl = value.trim();
                if !sddl.is_empty() {
                    return Some(sddl.to_string());
                }
            }
        }
    }
    None
}

/// Formats a byte slice as lowercase hexadecimal without separators (for `reg add /t REG_BINARY`).
pub fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Parses a hexadecimal string (ignoring optional whitespace or `0x` prefix) into bytes.
pub fn hex_to_bytes(hex: &str) -> Option<Vec<u8>> {
    let compact: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
    let stripped = compact
        .strip_prefix("0x")
        .or_else(|| compact.strip_prefix("0X"))
        .unwrap_or(&compact);
    if stripped.is_empty() || !stripped.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(stripped.len() / 2);
    let bytes = stripped.as_bytes();
    for pair in bytes.as_chunks::<2>().0 {
        let hi = hex_nibble(pair[0])?;
        let lo = hex_nibble(pair[1])?;
        out.push((hi << 4) | lo);
    }
    Some(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn find_event_open_tag(slice: &str) -> Option<usize> {
    let mut offset = 0;
    while let Some(rel) = slice[offset..].find("<Event") {
        let pos = offset + rel;
        let after = slice[pos + "<Event".len()..].chars().next();
        if matches!(after, Some('>' | ' ' | '\t' | '\r' | '\n')) {
            return Some(pos);
        }
        offset = pos + "<Event".len();
    }
    None
}

fn find_section_marker(sddl: &str, marker: &str) -> Option<usize> {
    let bytes = sddl.as_bytes();
    let marker_bytes = marker.as_bytes();
    if marker_bytes.len() != 2 {
        return None;
    }
    let mut depth = 0usize;
    let mut i = 0;
    while i + 1 < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            _ if depth == 0
                && bytes[i].eq_ignore_ascii_case(&marker_bytes[0])
                && bytes[i + 1] == marker_bytes[1] =>
            {
                return Some(i);
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn extract_dacl_section(sddl: &str) -> Option<&str> {
    let start = find_section_marker(sddl, "D:")? + 2;
    let rest = &sddl[start..];
    let end = find_section_marker(rest, "S:").unwrap_or(rest.len());
    Some(&rest[..end])
}

fn iter_aces(section: &str) -> impl Iterator<Item = &str> {
    let mut aces = Vec::new();
    let mut start = None;
    for (idx, ch) in section.char_indices() {
        match ch {
            '(' => start = Some(idx + 1),
            ')' => {
                if let Some(s) = start.take() {
                    aces.push(&section[s..idx]);
                }
            }
            _ => {}
        }
    }
    aces.into_iter()
}

fn rights_grant_read(rights: &str) -> bool {
    let upper = rights.trim().to_ascii_uppercase();
    if upper.is_empty() {
        return false;
    }
    if let Some(hex) = upper.strip_prefix("0X") {
        if let Ok(mask) = u32::from_str_radix(hex, 16) {
            return (mask & 0x1) != 0;
        }
        return false;
    }
    if !upper.len().is_multiple_of(2) {
        return false;
    }
    upper
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .any(|chunk| matches!(chunk, b"GA" | b"GR" | b"FA" | b"FR"))
}

/// Formats the `HKCU\...\Run` command line for BootTime's post-boot runner.
pub fn format_startup_run_command(exe_path: &str) -> String {
    let trimmed = exe_path.trim().trim_matches('"');
    format!("\"{trimmed}\" --post-boot")
}

/// Formats the Windows Scheduled Task command line for BootTime's optional Hibernate Resume runner.
pub fn format_hibernate_resume_task_command(exe_path: &str) -> String {
    let trimmed = exe_path.trim().trim_matches('"');
    format!("\"{trimmed}\" --post-resume")
}

fn escape_xml_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_xml_text(input: &str) -> String {
    input
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Builds a Task Scheduler 1.2 XML definition for BootTime's optional per-user, non-elevated
/// Hibernate Resume briefing task.
///
/// Triggers ONLY on `System` channel `Microsoft-Windows-Power-Troubleshooter` Event ID 1 where
/// `EffectiveState == 5` (ACPI S4 / Hibernate) and `TargetState` is Hibernate (`5`) or Hybrid Sleep
/// fallback (`3`/`4`), strictly excluding normal S3/S0ix sleep and Fast Startup (`TargetState == 6`,
/// which is already handled by `HKCU\...\Run` `--post-boot`).
pub fn build_hibernate_resume_task_xml(exe_path: &str) -> String {
    let exe_trimmed = exe_path.trim().trim_matches('"');
    let escaped_exe = escape_xml_text(exe_trimmed);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Author>BootTime</Author>
    <Description>Optional one-shot BootTime briefing runner triggered after Windows resumes from hibernation (no resident daemon).</Description>
  </RegistrationInfo>
  <Triggers>
    <EventTrigger>
      <Enabled>true</Enabled>
      <Subscription>&lt;QueryList&gt;&lt;Query Id="0" Path="System"&gt;&lt;Select Path="System"&gt;*[System[Provider[@Name='Microsoft-Windows-Power-Troubleshooter'] and EventID=1] and EventData[Data[@Name='EffectiveState']='5' and (Data[@Name='TargetState']='5' or Data[@Name='TargetState']='4' or Data[@Name='TargetState']='3')]]&lt;/Select&gt;&lt;/Query&gt;&lt;/QueryList&gt;</Subscription>
    </EventTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <WakeToRun>false</WakeToRun>
    <ExecutionTimeLimit>PT5M</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{escaped_exe}</Command>
      <Arguments>--post-resume</Arguments>
    </Exec>
  </Actions>
</Task>
"#
    )
}

/// Encodes `text` as UTF-16LE with a leading BOM (`0xFF 0xFE`), as required by `schtasks /Create /XML`.
pub fn encode_utf16le_bom(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(2 + text.len() * 2);
    bytes.push(0xFF);
    bytes.push(0xFE);
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
}

/// Decodes raw stdout bytes from `schtasks /Query /XML`, supporting UTF-16LE (with or without BOM)
/// as well as UTF-8 / ASCII output.
pub fn decode_schtasks_output(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_le_bytes(pair))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    // Heuristic for BOM-less UTF-16LE XML (e.g. "<?xml" has NUL bytes in odd positions).
    if bytes.len() >= 4 && bytes[1] == 0 && bytes[3] == 0 {
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_le_bytes(pair))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    let trimmed = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8_lossy(trimmed).into_owned()
}

fn extract_xml_tag_body<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut search_from = 0usize;
    while let Some(rel) = xml[search_from..].find(&open) {
        let start_idx = search_from + rel;
        let after_open = &xml[start_idx + open.len()..];
        let first_ch = after_open.chars().next()?;
        if matches!(first_ch, '>' | ' ' | '\t' | '\r' | '\n') {
            let gt_rel = after_open.find('>')?;
            let body_start = start_idx + open.len() + gt_rel + 1;
            let body_end_rel = xml[body_start..].find(&close)?;
            return Some(&xml[body_start..body_start + body_end_rel]);
        }
        search_from = start_idx + open.len();
    }
    None
}

/// Parses `schtasks /Query /TN ... /XML` output in a locale-independent way to determine
/// whether the task is enabled or disabled and what command it executes.
pub fn parse_schtasks_query_xml_state(
    xml: &str,
) -> (boottime_core::StartupRegistrationState, Option<String>) {
    use boottime_core::StartupRegistrationState;

    if !xml.contains("<Task") {
        return (StartupRegistrationState::NotRegistered, None);
    }

    let settings_enabled = extract_xml_tag_body(xml, "Settings")
        .and_then(|s| extract_xml_tag_body(s, "Enabled"))
        .map(|v| !v.trim().eq_ignore_ascii_case("false"))
        .unwrap_or(true);
    let trigger_enabled = extract_xml_tag_body(xml, "EventTrigger")
        .and_then(|s| extract_xml_tag_body(s, "Enabled"))
        .map(|v| !v.trim().eq_ignore_ascii_case("false"))
        .unwrap_or(true);

    let state = if settings_enabled && trigger_enabled {
        StartupRegistrationState::Enabled
    } else {
        StartupRegistrationState::Disabled
    };

    let command = extract_xml_tag_body(xml, "Exec").and_then(|exec| {
        let cmd_raw = extract_xml_tag_body(exec, "Command")
            .map(|s| unescape_xml_text(s.trim()))
            .filter(|s| !s.is_empty())?;
        let args_raw = extract_xml_tag_body(exec, "Arguments")
            .map(|s| unescape_xml_text(s.trim()))
            .filter(|s| !s.is_empty());
        let cmd_clean = cmd_raw.trim_matches('"');
        Some(match args_raw {
            Some(args) => format!("\"{cmd_clean}\" {args}"),
            None => format!("\"{cmd_clean}\""),
        })
    });

    (state, command)
}

/// Parses a `reg query <key> /v <value>` output line for `REG_SZ` or `REG_EXPAND_SZ`.
pub fn parse_reg_query_string_value(output: &str, value_name: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        let Some((name, rest)) = split_first_token(trimmed) else {
            continue;
        };
        if !name.eq_ignore_ascii_case(value_name) {
            continue;
        }
        let Some((reg_type, data)) = split_first_token(rest) else {
            continue;
        };
        if reg_type.eq_ignore_ascii_case("REG_SZ") || reg_type.eq_ignore_ascii_case("REG_EXPAND_SZ")
        {
            return Some(data.trim_end().to_string());
        }
    }
    None
}

/// Parses a `reg query <key> /v <value>` output line for `REG_BINARY` into raw bytes.
pub fn parse_reg_query_binary_hex(output: &str, value_name: &str) -> Option<Vec<u8>> {
    for line in output.lines() {
        let trimmed = line.trim();
        let Some((name, rest)) = split_first_token(trimmed) else {
            continue;
        };
        if !name.eq_ignore_ascii_case(value_name) {
            continue;
        }
        let Some((reg_type, data)) = split_first_token(rest) else {
            continue;
        };
        if reg_type.eq_ignore_ascii_case("REG_BINARY") {
            return hex_to_bytes(data.trim());
        }
    }
    None
}

/// Parses a `reg query <key> /v <value>` output line for `REG_DWORD` (hex or decimal).
pub fn parse_reg_query_dword_value(output: &str, value_name: &str) -> Option<u32> {
    for line in output.lines() {
        let trimmed = line.trim();
        let Some((name, rest)) = split_first_token(trimmed) else {
            continue;
        };
        if !name.eq_ignore_ascii_case(value_name) {
            continue;
        }
        let Some((reg_type, data)) = split_first_token(rest) else {
            continue;
        };
        if reg_type.eq_ignore_ascii_case("REG_DWORD") {
            let token = data.split_whitespace().next()?;
            if let Some(hex) = token
                .strip_prefix("0x")
                .or_else(|| token.strip_prefix("0X"))
            {
                return u32::from_str_radix(hex, 16).ok();
            }
            return token.parse::<u32>().ok();
        }
    }
    None
}

/// Parses value names from `reg query <key>` output lines containing a `REG_*` type token.
pub fn parse_reg_query_value_names(output: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((name, rest)) = split_first_token(trimmed) else {
            continue;
        };
        let Some((reg_type, _)) = split_first_token(rest) else {
            continue;
        };
        if reg_type.len() >= 4 && reg_type[..4].eq_ignore_ascii_case("REG_") {
            names.push(name.to_string());
        }
    }
    names
}

/// Returns `true` only when `HKCU\...\Notifications\Settings\io.github.ugospa.boottime` is an
/// empty key or a synthetic stub written by BootTime v3.3–v3.5.1 (containing `ShowInActionCenter`
/// and optionally a non-zero `Enabled` DWORD, with no OS-owned WPN values like `Rank` or
/// `LastNotificationAddedTime`).
///
/// Returns `false` if `Enabled == 0` (user muted notifications), if `Enabled` is the only value,
/// or if any OS-managed WPN value exists.
pub fn is_synthetic_notification_settings_stub(output: &str) -> bool {
    let names = parse_reg_query_value_names(output);
    if names.is_empty() {
        return true;
    }

    let mut has_show_in_action_center = false;
    let mut has_enabled = false;
    for name in &names {
        if name.eq_ignore_ascii_case("ShowInActionCenter") {
            has_show_in_action_center = true;
        } else if name.eq_ignore_ascii_case("Enabled") {
            has_enabled = true;
        } else {
            return false;
        }
    }

    if !has_show_in_action_center {
        return false;
    }
    if has_enabled {
        return parse_reg_query_dword_value(output, "Enabled").is_some_and(|v| v != 0);
    }
    true
}

/// Formats command-line arguments for `ShellExecuteW("runas", ...)`, preserving non-guard args
/// (such as `boottime://` deep links) and appending `--no-auto-elevate` with Windows quoting rules.
pub fn build_runas_arguments(existing_args: &[String]) -> String {
    let mut out = Vec::with_capacity(existing_args.len() + 1);
    for arg in existing_args {
        if arg == "--no-auto-elevate" {
            continue;
        }
        out.push(quote_windows_arg(arg));
    }
    out.push("--no-auto-elevate".to_string());
    out.join(" ")
}

fn quote_windows_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.chars().any(|c| matches!(c, ' ' | '\t' | '"')) {
        return arg.to_string();
    }

    let mut quoted = String::with_capacity(arg.len() + 2);
    quoted.push('"');
    let mut backslashes = 0usize;
    for ch in arg.chars() {
        if ch == '\\' {
            backslashes += 1;
        } else if ch == '"' {
            for _ in 0..(backslashes * 2 + 1) {
                quoted.push('\\');
            }
            quoted.push('"');
            backslashes = 0;
        } else {
            for _ in 0..backslashes {
                quoted.push('\\');
            }
            backslashes = 0;
            quoted.push(ch);
        }
    }
    for _ in 0..(backslashes * 2) {
        quoted.push('\\');
    }
    quoted.push('"');
    quoted
}

/// Returns `true` only for allowlisted Windows Settings deep-link URIs.
pub fn is_allowed_windows_settings_uri(uri: &str) -> bool {
    let trimmed = uri.trim();
    trimmed.eq_ignore_ascii_case(boottime_core::WINDOWS_STARTUP_SETTINGS_URI)
        || trimmed.eq_ignore_ascii_case(boottime_core::WINDOWS_NOTIFICATIONS_SETTINGS_URI)
        || trimmed.eq_ignore_ascii_case(boottime_core::WINDOWS_COLORS_SETTINGS_URI)
}

/// Minimum Windows NT build number for Windows 11 (21H2 = 22000).
pub const WINDOWS_11_MIN_BUILD: u32 = 22_000;

/// Returns `true` when `build` represents Windows 11 or newer.
pub fn is_windows_11_build(build: u32) -> bool {
    build >= WINDOWS_11_MIN_BUILD
}

/// Parses a `CurrentBuildNumber` registry string (e.g. `"22631"` or `" 19045 "`) into a build integer.
pub fn parse_windows_build_number(raw: &str) -> Option<u32> {
    raw.trim().parse::<u32>().ok()
}

/// Converts a Windows ABGR `REG_DWORD` (e.g. `DWM\AccentColor` / `Explorer\Accent\AccentColorMenu`)
/// into a lowercase `#rrggbb` hex string.
pub fn dword_abgr_to_hex(dword: u32) -> String {
    let r = dword & 0xff;
    let g = (dword >> 8) & 0xff;
    let b = (dword >> 16) & 0xff;
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Converts a Windows ARGB `REG_DWORD` (e.g. `DWM\ColorizationColor`) into a lowercase `#rrggbb` hex string.
pub fn dword_argb_to_hex(dword: u32) -> String {
    let r = (dword >> 16) & 0xff;
    let g = (dword >> 8) & 0xff;
    let b = dword & 0xff;
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Parses Windows `Explorer\Accent\AccentPalette` (`REG_BINARY`, 8 RGBA quads = 32 bytes; accepts >= 28 bytes).
///
/// Returns `(base [idx 3], light_mode_dark1 [idx 4], dark_mode_light2 [idx 1])` as `#rrggbb` strings.
pub fn parse_windows_accent_palette(bytes: &[u8]) -> Option<(String, String, String)> {
    if bytes.len() < 28 {
        return None;
    }
    let quad_hex = |idx: usize| {
        let base = idx * 4;
        format!(
            "#{:02x}{:02x}{:02x}",
            bytes[base],
            bytes[base + 1],
            bytes[base + 2]
        )
    };
    Some((quad_hex(3), quad_hex(4), quad_hex(1)))
}

/// Builds a [`boottime_core::SystemAppearance`] payload from queried Windows version and accent values.
///
/// Strictly hides system accent sync (`supports_system_accent = false`) on Windows 10 and unknown builds.
pub fn build_system_appearance(
    build: Option<u32>,
    dwm_accent_abgr: Option<u32>,
    explorer_accent_abgr: Option<u32>,
    accent_palette: Option<&[u8]>,
    dwm_colorization_argb: Option<u32>,
) -> boottime_core::SystemAppearance {
    let supports_system_accent = build.is_some_and(is_windows_11_build);
    if !supports_system_accent {
        return boottime_core::SystemAppearance {
            supports_system_accent: false,
            windows_build: build,
            accent_hex: None,
            accent_light_hex: None,
            accent_dark_hex: None,
        };
    }

    let palette = accent_palette.and_then(parse_windows_accent_palette);
    let accent_hex = dwm_accent_abgr
        .map(dword_abgr_to_hex)
        .or_else(|| explorer_accent_abgr.map(dword_abgr_to_hex))
        .or_else(|| palette.as_ref().map(|(base, _, _)| base.clone()))
        .or_else(|| dwm_colorization_argb.map(dword_argb_to_hex));

    let (accent_light_hex, accent_dark_hex) = match palette {
        Some((_, light_variant, dark_variant)) => (Some(light_variant), Some(dark_variant)),
        None => (None, None),
    };

    boottime_core::SystemAppearance {
        supports_system_accent: true,
        windows_build: build,
        accent_hex,
        accent_light_hex,
        accent_dark_hex,
    }
}

/// Ensures `path` exists with exact `bytes` (creating parent directories as needed).
/// Skips rewriting when the existing file already matches `bytes`.
pub fn materialize_icon_png(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    if let Ok(existing) = std::fs::read(path) {
        if existing == bytes {
            return Ok(());
        }
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("failed to create icon directory: {err}"))?;
        }
    }
    std::fs::write(path, bytes).map_err(|err| format!("failed to write notification icon: {err}"))
}

/// Parses a streamed PowerShell download progress line formatted as `"PROGRESS:<downloaded>:<total>"`.
///
/// A `<total>` value of `0` indicates unknown total size and returns `None` for total bytes.
pub fn parse_update_progress_line(line: &str) -> Option<(u64, Option<u64>)> {
    let rest = line.trim().strip_prefix("PROGRESS:")?;
    let (dl_raw, total_raw) = rest.split_once(':')?;
    let downloaded = dl_raw.trim().parse::<u64>().ok()?;
    let total = total_raw.trim().parse::<u64>().ok()?;
    Some((downloaded, (total > 0).then_some(total)))
}

/// Maps downloaded byte ratio (`0.0..=1.0`) smoothly onto the `10..=85` overall percent band.
pub fn compute_download_stage_percent(downloaded: u64, total: Option<u64>) -> u8 {
    let Some(total_bytes) = total.filter(|&t| t > 0) else {
        return 10;
    };
    let ratio = (downloaded.min(total_bytes) as f64) / (total_bytes as f64);
    let pct = 10.0 + (ratio * 75.0).round();
    pct.clamp(10.0, 85.0) as u8
}

/// Returns a PowerShell swapper script tailored to the detected [`boottime_core::InstallEdition`].
///
/// All dynamic values (PIDs, paths, flags) are passed exclusively through process environment
/// variables (`BOOTTIME_PARENT_PID`, `BOOTTIME_ASSET_PATH`, `BOOTTIME_EXTRACT_DIR`,
/// `BOOTTIME_TARGET_DIR`, `BOOTTIME_TEMP_DIR`, `BOOTTIME_RELAUNCH_GUI`) to prevent quoting bugs.
pub fn build_update_swapper_script(edition: boottime_core::InstallEdition) -> &'static str {
    match edition {
        boottime_core::InstallEdition::FullInstalled => {
            r#"$ErrorActionPreference = 'Stop'
$parentPid = 0
[void][int]::TryParse($env:BOOTTIME_PARENT_PID, [ref]$parentPid)
if ($parentPid -gt 0) {
    $deadline = (Get-Date).AddSeconds(5)
    while ((Get-Date) -lt $deadline) {
        $p = Get-Process -Id $parentPid -ErrorAction SilentlyContinue
        if ($null -eq $p) { break }
        Start-Sleep -Milliseconds 200
    }
}
try {
    $proc = Start-Process -FilePath $env:BOOTTIME_ASSET_PATH -WindowStyle Normal -Wait -PassThru
} catch {
    try {
        $_ | Out-String | Set-Content -LiteralPath (Join-Path ([System.IO.Path]::GetTempPath()) 'boottime-update-error.log') -Encoding UTF8
    } catch {}
    throw
} finally {
    if ($env:BOOTTIME_TEMP_DIR -and (Test-Path -LiteralPath $env:BOOTTIME_TEMP_DIR)) {
        Remove-Item -LiteralPath $env:BOOTTIME_TEMP_DIR -Recurse -Force -ErrorAction SilentlyContinue
    }
}
"#
        }
        boottime_core::InstallEdition::FullPortable => {
            r#"$ErrorActionPreference = 'Stop'
$parentPid = 0
[void][int]::TryParse($env:BOOTTIME_PARENT_PID, [ref]$parentPid)
if ($parentPid -gt 0) {
    $deadline = (Get-Date).AddSeconds(15)
    while ((Get-Date) -lt $deadline) {
        $p = Get-Process -Id $parentPid -ErrorAction SilentlyContinue
        if ($null -eq $p) { break }
        Start-Sleep -Milliseconds 250
    }
}
$targetDir = $env:BOOTTIME_TARGET_DIR.TrimEnd('\')
$extractDir = $env:BOOTTIME_EXTRACT_DIR
$targetGui = Join-Path $targetDir 'BootTime.exe'
$targetBinDir = Join-Path $targetDir 'bin'
$targetCli = Join-Path $targetBinDir 'boottime.exe'
try {
    foreach ($name in @('BootTime', 'boottime')) {
        foreach ($proc in @(Get-Process -Name $name -ErrorAction SilentlyContinue)) {
            $procPath = $null
            try { $procPath = $proc.Path } catch {}
            if ($procPath -and $procPath.StartsWith($targetDir, [System.StringComparison]::OrdinalIgnoreCase)) {
                try { Stop-Process -Id $proc.Id -Force -ErrorAction Stop } catch {}
            }
        }
    }
    Start-Sleep -Milliseconds 300
    $srcGui = Join-Path $extractDir 'BootTime.exe'
    $srcCli = Join-Path $extractDir 'bin\boottime.exe'
    if (-not (Test-Path -LiteralPath $srcGui) -or -not (Test-Path -LiteralPath $srcCli)) {
        throw 'Extracted portable update archive is missing BootTime.exe or bin\boottime.exe.'
    }
    New-Item -ItemType Directory -Force -Path $targetBinDir | Out-Null
    Copy-Item -LiteralPath $srcGui -Destination $targetGui -Force
    Copy-Item -LiteralPath $srcCli -Destination $targetCli -Force
    foreach ($docName in @('README.md', 'LICENSE')) {
        $docSrc = Join-Path $extractDir $docName
        if (Test-Path -LiteralPath $docSrc) {
            Copy-Item -LiteralPath $docSrc -Destination (Join-Path $targetDir $docName) -Force
        }
    }
    $skillSrc = Join-Path $extractDir 'skills'
    if (Test-Path -LiteralPath $skillSrc) {
        $skillDst = Join-Path $targetDir 'skills'
        if (Test-Path -LiteralPath $skillDst) {
            Remove-Item -LiteralPath $skillDst -Recurse -Force
        }
        Copy-Item -LiteralPath $skillSrc -Destination $skillDst -Recurse -Force
    }
    if ($env:BOOTTIME_RELAUNCH_GUI -eq '1' -and (Test-Path -LiteralPath $targetGui)) {
        Start-Process -FilePath $targetGui -WindowStyle Normal | Out-Null
    }
} catch {
    try {
        $_ | Out-String | Set-Content -LiteralPath (Join-Path ([System.IO.Path]::GetTempPath()) 'boottime-update-error.log') -Encoding UTF8
    } catch {}
    throw
} finally {
    if ($env:BOOTTIME_TEMP_DIR -and (Test-Path -LiteralPath $env:BOOTTIME_TEMP_DIR)) {
        Remove-Item -LiteralPath $env:BOOTTIME_TEMP_DIR -Recurse -Force -ErrorAction SilentlyContinue
    }
}
"#
        }
        boottime_core::InstallEdition::CliOnly => {
            r#"$ErrorActionPreference = 'Stop'
$parentPid = 0
[void][int]::TryParse($env:BOOTTIME_PARENT_PID, [ref]$parentPid)
if ($parentPid -gt 0) {
    $deadline = (Get-Date).AddSeconds(15)
    while ((Get-Date) -lt $deadline) {
        $p = Get-Process -Id $parentPid -ErrorAction SilentlyContinue
        if ($null -eq $p) { break }
        Start-Sleep -Milliseconds 250
    }
}
$targetDir = $env:BOOTTIME_TARGET_DIR.TrimEnd('\')
$extractDir = $env:BOOTTIME_EXTRACT_DIR
$targetCli = Join-Path $targetDir 'boottime.exe'
try {
    $srcCli = Get-ChildItem -LiteralPath $extractDir -Recurse -Filter 'boottime.exe' | Select-Object -First 1
    if (-not $srcCli) {
        throw 'Extracted CLI update archive is missing boottime.exe.'
    }
    $srcRoot = $srcCli.Directory.FullName
    New-Item -ItemType Directory -Force -Path $targetDir | Out-Null
    Copy-Item -LiteralPath $srcCli.FullName -Destination $targetCli -Force
    foreach ($docName in @('README.md', 'LICENSE')) {
        $docSrc = Join-Path $srcRoot $docName
        if (Test-Path -LiteralPath $docSrc) {
            Copy-Item -LiteralPath $docSrc -Destination (Join-Path $targetDir $docName) -Force
        }
    }
    $skillSrc = Join-Path $srcRoot 'skills'
    if (Test-Path -LiteralPath $skillSrc) {
        $skillDst = Join-Path $targetDir 'skills'
        if (Test-Path -LiteralPath $skillDst) {
            Remove-Item -LiteralPath $skillDst -Recurse -Force
        }
        Copy-Item -LiteralPath $skillSrc -Destination $skillDst -Recurse -Force
    }
} catch {
    try {
        $_ | Out-String | Set-Content -LiteralPath (Join-Path ([System.IO.Path]::GetTempPath()) 'boottime-update-error.log') -Encoding UTF8
    } catch {}
    throw
} finally {
    if ($env:BOOTTIME_TEMP_DIR -and (Test-Path -LiteralPath $env:BOOTTIME_TEMP_DIR)) {
        Remove-Item -LiteralPath $env:BOOTTIME_TEMP_DIR -Recurse -Force -ErrorAction SilentlyContinue
    }
}
"#
        }
    }
}

fn split_first_token(input: &str) -> Option<(&str, &str)> {
    let trimmed = input.trim_start();
    let idx = trimmed.find(char::is_whitespace)?;
    let first = &trimmed[..idx];
    let rest = trimmed[idx..].trim_start();
    if first.is_empty() {
        None
    } else {
        Some((first, rest))
    }
}
