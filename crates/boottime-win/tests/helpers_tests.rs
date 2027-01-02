#[cfg(not(windows))]
use boottime_core::{AclManager, AclState, BootTelemetryHost, StartupInventoryHost};
use boottime_core::{
    ControlCapability, CoverageStatus, ReadStatus, StartupScope, StartupSourceKind, StartupState,
    StartupTier,
};
use boottime_win::helpers::{
    build_nsis_update_args, bytes_to_hex, can_toggle_capability, classify_win_event_error,
    decode_startup_approved, default_acl_backup_path, encode_startup_approved,
    extract_sddl_from_wevtutil_gl, hex_to_bytes, is_system_task_folder,
    parse_registry_run_source_tier, parse_service_start_type, resolve_acl_backup_path,
    sddl_append_read_ace, sddl_has_read_ace, sddl_remove_read_ace, split_event_xml_documents,
    unix_to_filetime,
};
use boottime_win::ps_decode::{
    decode_startup_inventory_json, parse_boot_events_xml_batch, parse_shell_core_xml_batch,
    parse_slowdown_events_xml_batch,
};
#[cfg(not(windows))]
use boottime_win::WindowsHost;
use chrono::{TimeZone, Utc};

#[test]
fn decode_startup_approved_handles_standard_and_edge_values() {
    assert_eq!(decode_startup_approved(&[]), StartupState::Unknown);
    assert_eq!(decode_startup_approved(&[0x00; 12]), StartupState::Unknown);

    assert_eq!(
        decode_startup_approved(&[0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        StartupState::Enabled
    );
    assert_eq!(
        decode_startup_approved(&[0x06, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        StartupState::Enabled
    );
    assert_eq!(
        decode_startup_approved(&[0x03, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]),
        StartupState::Disabled
    );
    assert_eq!(
        decode_startup_approved(&[0x07, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]),
        StartupState::Disabled
    );
    assert_eq!(decode_startup_approved(&[0x02]), StartupState::Enabled);
    assert_eq!(decode_startup_approved(&[0x03]), StartupState::Disabled);
}

#[test]
fn encode_startup_approved_matches_12_byte_windows_layout() {
    let enabled = encode_startup_approved(true, 0x01DB_1234_5678_9ABC);
    assert_eq!(enabled, [0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(decode_startup_approved(&enabled), StartupState::Enabled);

    let ts = 0x01DB_1234_5678_9ABCu64;
    let disabled = encode_startup_approved(false, ts);
    assert_eq!(disabled[0], 0x03);
    assert_eq!(&disabled[1..4], &[0, 0, 0]);
    assert_eq!(u64::from_le_bytes(disabled[4..12].try_into().unwrap()), ts);
    assert_eq!(decode_startup_approved(&disabled), StartupState::Disabled);
}

#[test]
fn unix_to_filetime_converts_epoch_and_saturates_early_dates() {
    let epoch = Utc.with_ymd_and_hms(1970, 1, 1, 0, 0, 0).unwrap();
    assert_eq!(unix_to_filetime(epoch), 116_444_736_000_000_000);

    let later = Utc.with_ymd_and_hms(1970, 1, 1, 0, 0, 1).unwrap();
    assert_eq!(unix_to_filetime(later), 116_444_736_010_000_000);

    let ancient = Utc.with_ymd_and_hms(1500, 1, 1, 0, 0, 0).unwrap();
    assert_eq!(unix_to_filetime(ancient), 0);
}

#[test]
fn sddl_has_read_ace_respects_dacl_rights_and_case() {
    let sid = "S-1-5-21-1000-2000-3000-1001";
    let base = "O:BAG:SYD:(A;;0x7;;;SY)(A;;0x7;;;BA)(A;;0x1;;;S-1-5-32-573)S:(AU;FA;CCDCLCSWRPWPDTLOCRSDRCWDWO;;;WD)";
    assert!(!sddl_has_read_ace(base, sid));
    assert!(sddl_has_read_ace(base, "s-1-5-32-573"));

    let with_user = format!(
        "O:BAG:SYD:(A;;0x7;;;SY)(A;;0x1;;;{})S:(AU;FA;CCDCLCSWRPWPDTLOCRSDRCWDWO;;;WD)",
        sid.to_ascii_lowercase()
    );
    assert!(sddl_has_read_ace(&with_user, sid));

    let with_combined = format!("D:(A;;0x3;;;{sid})");
    assert!(sddl_has_read_ace(&with_combined, sid));

    let with_gr = format!("D:(A;;GR;;;{sid})");
    assert!(sddl_has_read_ace(&with_gr, sid));

    let with_write_only = format!("D:(A;;0x2;;;{sid})");
    assert!(!sddl_has_read_ace(&with_write_only, sid));

    let with_deny = format!("D:(D;;0x1;;;{sid})");
    assert!(!sddl_has_read_ace(&with_deny, sid));

    // ACE appearing only in SACL must not count as DACL read access.
    let sacl_only = format!("O:BAG:SYS:(A;;0x1;;;{sid})");
    assert!(!sddl_has_read_ace(&sacl_only, sid));

    // Non-read 2-char token must not falsely match.
    let non_read_sym = format!("D:(A;;GW;;;{sid})");
    assert!(!sddl_has_read_ace(&non_read_sym, sid));
    assert!(!sddl_has_read_ace(base, "  "));
}

#[test]
fn sddl_append_read_ace_is_idempotent_and_preserves_sacl() {
    let sid = "S-1-5-21-1000-2000-3000-1001";
    let base = "O:BAG:SYD:(A;;0x7;;;SY)(A;;0x7;;;BA)S:(AU;FA;CCDCLCSWRPWPDTLOCRSDRCWDWO;;;WD)";
    let once = sddl_append_read_ace(base, sid);
    assert_eq!(
        once,
        format!("O:BAG:SYD:(A;;0x7;;;SY)(A;;0x7;;;BA)(A;;0x1;;;{sid})S:(AU;FA;CCDCLCSWRPWPDTLOCRSDRCWDWO;;;WD)")
    );
    assert!(sddl_has_read_ace(&once, sid));

    // Idempotent second call.
    assert_eq!(sddl_append_read_ace(&once, sid), once);

    // Without SACL.
    let no_sacl = "O:BAG:SYD:(A;;0x7;;;SY)";
    assert_eq!(
        sddl_append_read_ace(no_sacl, sid),
        format!("O:BAG:SYD:(A;;0x7;;;SY)(A;;0x1;;;{sid})")
    );

    // Without DACL, with SACL.
    let no_dacl = "O:BAG:SYS:(AU;FA;WD)";
    assert_eq!(
        sddl_append_read_ace(no_dacl, sid),
        format!("O:BAG:SYD:(A;;0x1;;;{sid})S:(AU;FA;WD)")
    );

    // Empty SDDL.
    assert_eq!(sddl_append_read_ace("", sid), format!("D:(A;;0x1;;;{sid})"));
}

#[test]
fn sddl_remove_read_ace_round_trips_and_preserves_flags_sacl_and_other_aces() {
    let sid = "S-1-5-21-1000-2000-3000-1001";
    let base = "O:BAG:SYD:AI(A;;0x7;;;SY)(A;;0x7;;;BA)(A;;0x1;;;S-1-5-32-573)S:(AU;FA;CCDCLCSWRPWPDTLOCRSDRCWDWO;;;WD)";
    let with_user = sddl_append_read_ace(base, sid);
    assert!(sddl_has_read_ace(&with_user, sid));

    // Round-trip removes only the added allow-read ACE and preserves D:AI flags and S: SACL.
    let removed = sddl_remove_read_ace(&with_user, sid);
    assert_eq!(removed, base);
    assert!(!sddl_has_read_ace(&removed, sid));

    // Idempotent when ACE is already absent.
    assert_eq!(sddl_remove_read_ace(&removed, sid), removed);

    // Case-insensitive SID match; preserves deny ACE and write-only ACE for the same SID.
    let mixed = format!(
        "O:BAG:SYD:(D;;0x1;;;{sid})(A;;0x2;;;{sid})(A;;GR;;;{})S:(AU;FA;WD)",
        sid.to_ascii_lowercase()
    );
    assert_eq!(
        sddl_remove_read_ace(&mixed, sid),
        format!("O:BAG:SYD:(D;;0x1;;;{sid})(A;;0x2;;;{sid})S:(AU;FA;WD)")
    );
}

#[test]
fn build_nsis_update_args_distinguishes_gui_and_cli() {
    assert_eq!(build_nsis_update_args(true), "/P /UPDATE /R");
    assert_eq!(build_nsis_update_args(false), "/P /UPDATE");
}

#[test]
fn acl_backup_path_resolves_for_windows_and_unix() {
    let win = resolve_acl_backup_path(
        true,
        Some(r"C:\Users\Alice\AppData\Local"),
        Some(r"C:\Users\Alice"),
        None,
        None,
    );
    assert!(win.to_string_lossy().contains("BootTime"));
    assert!(win.to_string_lossy().ends_with("eventlog-acl-backup.txt"));

    let win_fallback = resolve_acl_backup_path(true, Some("  "), Some(r"C:\Users\Bob"), None, None);
    assert!(win_fallback.to_string_lossy().contains("AppData"));
    assert!(win_fallback
        .to_string_lossy()
        .ends_with("eventlog-acl-backup.txt"));

    let unix_xdg = resolve_acl_backup_path(false, None, None, Some("/tmp/xdg"), Some("/home/u"));
    assert_eq!(
        unix_xdg,
        std::path::PathBuf::from("/tmp/xdg/boottime/eventlog-acl-backup.txt")
    );

    let unix_home = resolve_acl_backup_path(false, None, None, Some(""), Some("/home/alice"));
    assert_eq!(
        unix_home,
        std::path::PathBuf::from("/home/alice/.local/share/boottime/eventlog-acl-backup.txt")
    );

    let default_path = default_acl_backup_path();
    assert!(default_path.ends_with("eventlog-acl-backup.txt"));
}

#[test]
fn classify_win_event_error_handles_empty_access_denied_and_generic() {
    assert_eq!(
        classify_win_event_error(
            "No events were found that match the specified selection criteria."
        ),
        ReadStatus::Empty
    );
    assert_eq!(
        classify_win_event_error(
            "NoMatchingEventsFound,Microsoft.PowerShell.Commands.GetWinEventCommand"
        ),
        ReadStatus::Empty
    );
    assert_eq!(
        classify_win_event_error(
            "UnauthorizedAccessException: Attempted to perform an unauthorized operation."
        ),
        ReadStatus::AccessDenied
    );
    assert_eq!(
        classify_win_event_error("Failed to open event query. Access is denied."),
        ReadStatus::AccessDenied
    );
    assert_eq!(
        classify_win_event_error("The specified channel could not be found."),
        ReadStatus::Error
    );
}

#[test]
fn is_system_task_folder_distinguishes_microsoft_windows_hierarchy() {
    assert!(is_system_task_folder(r"\Microsoft\Windows\Defrag"));
    assert!(is_system_task_folder(r"/microsoft/windows/Shell"));
    assert!(is_system_task_folder(
        r"Microsoft\Windows\UpdateOrchestrator"
    ));
    assert!(is_system_task_folder(r"\Microsoft\Windows"));
    assert!(is_system_task_folder(r"\Microsoft\Windows\"));

    assert!(!is_system_task_folder(r"\"));
    assert!(!is_system_task_folder(""));
    assert!(!is_system_task_folder(r"\Microsoft\Office\Telemetry"));
    assert!(!is_system_task_folder(r"\Microsoft\WindowsHelper"));
    assert!(!is_system_task_folder(r"\GoogleUser\Updater"));
}

#[test]
fn tier_service_and_capability_helpers_match_adr_0004() {
    assert_eq!(
        parse_registry_run_source_tier(StartupSourceKind::RegistryRun),
        StartupTier::Default
    );
    assert_eq!(
        parse_registry_run_source_tier(StartupSourceKind::RegistryRunOnce),
        StartupTier::Default
    );
    assert_eq!(
        parse_registry_run_source_tier(StartupSourceKind::RegistryPolicyRun),
        StartupTier::Default
    );
    assert_eq!(
        parse_registry_run_source_tier(StartupSourceKind::StartupFolder),
        StartupTier::Default
    );
    assert_eq!(
        parse_registry_run_source_tier(StartupSourceKind::MsixStartupTask),
        StartupTier::Default
    );
    assert_eq!(
        parse_registry_run_source_tier(StartupSourceKind::ScheduledTask),
        StartupTier::Default
    );
    assert_eq!(
        parse_registry_run_source_tier(StartupSourceKind::WindowsService),
        StartupTier::Default
    );
    assert_eq!(
        parse_registry_run_source_tier(StartupSourceKind::AdvancedAutorun),
        StartupTier::Advanced
    );

    assert_eq!(
        parse_service_start_type(0, false),
        (StartupState::Enabled, false)
    );
    assert_eq!(
        parse_service_start_type(1, false),
        (StartupState::Enabled, false)
    );
    assert_eq!(
        parse_service_start_type(2, false),
        (StartupState::Enabled, false)
    );
    assert_eq!(
        parse_service_start_type(2, true),
        (StartupState::Enabled, true)
    );
    assert_eq!(
        parse_service_start_type(3, false),
        (StartupState::Unknown, false)
    );
    assert_eq!(
        parse_service_start_type(4, false),
        (StartupState::Disabled, false)
    );
    assert_eq!(
        parse_service_start_type(9, true),
        (StartupState::Unknown, false)
    );

    assert!(can_toggle_capability(ControlCapability::Toggleable));
    assert!(can_toggle_capability(ControlCapability::ElevationRequired));
    assert!(!can_toggle_capability(ControlCapability::ReadOnly));
    assert!(!can_toggle_capability(ControlCapability::SystemProtected));
    assert!(!can_toggle_capability(ControlCapability::PolicyManaged));
}

#[test]
fn hex_and_wevtutil_helpers_round_trip_cleanly() {
    let sample = [0x03u8, 0x00, 0x00, 0x00, 0xab, 0xcd];
    let hex = bytes_to_hex(&sample);
    assert_eq!(hex, "03000000abcd");
    assert_eq!(hex_to_bytes(&hex).unwrap(), sample);
    assert_eq!(hex_to_bytes("0x03 00 00 00 AB CD").unwrap(), sample);
    assert!(hex_to_bytes("abc").is_none());
    assert!(hex_to_bytes("zz").is_none());

    let gl = "\
name: Microsoft-Windows-Diagnostics-Performance/Operational
enabled: true
channelAccess: O:BAG:SYD:(A;;0x7;;;SY)(A;;0x7;;;BA)S:(AU;FA;WD)
";
    assert_eq!(
        extract_sddl_from_wevtutil_gl(gl).as_deref(),
        Some("O:BAG:SYD:(A;;0x7;;;SY)(A;;0x7;;;BA)S:(AU;FA;WD)")
    );
    assert!(extract_sddl_from_wevtutil_gl("name: Foo\nenabled: true\n").is_none());
}

#[test]
fn xml_batch_decoders_reuse_core_xml_parser() {
    let boot_xml = r#"<Events>
<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
  <System>
    <EventID>100</EventID>
    <TimeCreated SystemTime="2026-12-20T08:01:00.000Z"/>
  </System>
  <EventData>
    <Data Name="BootStartTime">2026-12-20T08:00:00.000Z</Data>
    <Data Name="BootType">0</Data>
    <Data Name="BootIsDegraded">false</Data>
    <Data Name="MainPathBootTime">12000</Data>
    <Data Name="BootPostBootTime">5000</Data>
    <Data Name="BootTime">17000</Data>
  </EventData>
</Event>
</Events>"#;
    assert_eq!(split_event_xml_documents(boot_xml).len(), 1);
    let read = parse_boot_events_xml_batch(boot_xml, Some(3400));
    assert_eq!(read.status, ReadStatus::Ok);
    assert_eq!(read.items.len(), 1);
    assert_eq!(read.items[0].firmware_ms, Some(3400));
    assert_eq!(read.items[0].phases.main_path_ms, 12000);

    let slow_xml = r#"
<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
  <System><EventID>101</EventID><TimeCreated SystemTime="2026-12-20T08:01:00.000Z"/></System>
  <EventData>
    <Data Name="StartTime">2026-12-20T08:00:00.000Z</Data>
    <Data Name="Name">Discord.exe</Data>
    <Data Name="FriendlyName">Discord</Data>
    <Data Name="TotalTime">4000</Data>
    <Data Name="DegradationTime">1500</Data>
  </EventData>
</Event>"#;
    let since = Utc.with_ymd_and_hms(2026, 12, 19, 0, 0, 0).unwrap();
    let slow = parse_slowdown_events_xml_batch(slow_xml, since);
    assert_eq!(slow.status, ReadStatus::Ok);
    assert_eq!(slow.items[0].name, "Discord.exe");

    let shell_xml = r#"
<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
  <System><EventID>62170</EventID><EventRecordID>1</EventRecordID><TimeCreated SystemTime="2026-12-20T08:00:10.000Z"/><Execution ProcessID="4000"/></System>
  <EventData><Data Name="TaskName">AllLogonTasks</Data></EventData>
</Event>
<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
  <System><EventID>9707</EventID><EventRecordID>2</EventRecordID><TimeCreated SystemTime="2026-12-20T08:00:11.000Z"/><Execution ProcessID="4000"/></System>
  <EventData><Data Name="Command">"C:\Program Files\App\app.exe" --min</Data></EventData>
</Event>"#;
    let snap = parse_shell_core_xml_batch(shell_xml, Some(since), since);
    assert_eq!(snap.status, ReadStatus::Ok);
    assert_eq!(snap.anchors.len(), 1);
    assert_eq!(snap.run_events.len(), 1);
    assert_eq!(
        snap.run_events[0].command,
        r#""C:\Program Files\App\app.exe" --min"#
    );
}

#[test]
fn decode_startup_inventory_json_applies_approved_and_tier_filtering() {
    let json = r#"[
      {
        "source_id": "registry_run",
        "source_kind": "registry_run",
        "tier": "default",
        "status": "complete",
        "items": [
          {
            "id": "registry_run:current_user:hkcu64:discord",
            "name": "Discord",
            "source_kind": "registry_run",
            "scope": "current_user",
            "startup_approved_hex": "030000001122334455667788",
            "location": "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            "command": "\"C:\\Users\\Alice\\AppData\\Local\\Discord\\Update.exe\" --processStart Discord.exe",
            "triggers": ["logon"]
          }
        ]
      },
      {
        "source_id": "scheduled_task",
        "source_kind": "scheduled_task",
        "tier": "default",
        "status": "complete",
        "items": [
          {
            "id": "task:ms-defrag",
            "name": "ScheduledDefrag",
            "source_kind": "scheduled_task",
            "task_folder": "\\Microsoft\\Windows\\Defrag\\",
            "scope": "machine",
            "state": "enabled",
            "location": "\\Microsoft\\Windows\\Defrag\\ScheduledDefrag",
            "command": "defrag.exe -c",
            "triggers": ["time"]
          }
        ]
      },
      {
        "source_id": "windows_service",
        "source_kind": "windows_service",
        "tier": "default",
        "status": "complete",
        "items": [
          {
            "id": "service:acme",
            "name": "Acme Updater",
            "source_kind": "windows_service",
            "scope": "machine",
            "service_start_type": 2,
            "service_delayed": true,
            "location": "AcmeUpdater",
            "command": "\"C:\\Program Files\\Acme\\updater.exe\"",
            "triggers": ["boot"]
          }
        ]
      },
      {
        "source_id": "advanced_autorun",
        "source_kind": "advanced_autorun",
        "tier": "advanced",
        "status": "complete",
        "items": [
          {
            "id": "adv:winlogon:shell",
            "name": "Shell",
            "source_kind": "advanced_autorun",
            "scope": "machine",
            "state": "enabled",
            "location": "HKLM\\...\\Winlogon\\Shell",
            "command": "explorer.exe",
            "triggers": ["shell_load"]
          }
        ]
      }
    ]"#;

    let now = Utc.with_ymd_and_hms(2026, 12, 29, 0, 0, 0).unwrap();
    let default_inv = decode_startup_inventory_json(json, false, now).unwrap();
    assert!(!default_inv.include_advanced);
    assert_eq!(default_inv.sources.len(), 3);
    assert_eq!(default_inv.sources[0].status, CoverageStatus::Complete);
    // System task and advanced autorun excluded in default view.
    assert_eq!(default_inv.items.len(), 2);

    let discord = default_inv
        .items
        .iter()
        .find(|i| i.name == "Discord")
        .unwrap();
    assert_eq!(discord.state, StartupState::Disabled);
    assert_eq!(discord.scope, StartupScope::CurrentUser);
    assert_eq!(discord.control_capability, ControlCapability::Toggleable);
    assert_eq!(
        discord.executable_path.as_deref(),
        Some(r"C:\Users\Alice\AppData\Local\Discord\Update.exe")
    );

    let acme = default_inv
        .items
        .iter()
        .find(|i| i.name == "Acme Updater")
        .unwrap();
    assert_eq!(acme.state, StartupState::Enabled);
    assert_eq!(
        acme.control_capability,
        ControlCapability::ElevationRequired
    );
    assert!(acme.requires_elevation);

    let adv_inv = decode_startup_inventory_json(json, true, now).unwrap();
    assert_eq!(adv_inv.sources.len(), 4);
    assert_eq!(adv_inv.items.len(), 4);
    let defrag = adv_inv
        .items
        .iter()
        .find(|i| i.name == "ScheduledDefrag")
        .unwrap();
    assert_eq!(defrag.tier, StartupTier::Advanced);
}

#[cfg(not(windows))]
#[test]
fn windows_host_degrades_gracefully_on_non_windows() {
    let host = WindowsHost::new();
    let default_host = WindowsHost;
    let _ = default_host;

    assert!(!WindowsHost::is_supported());

    let boot_read = host.read_boot_events(5);
    assert_eq!(boot_read.status, ReadStatus::Error);
    assert!(boot_read
        .error_message
        .as_deref()
        .unwrap_or("")
        .contains("only available on Windows"));

    assert!(host.current_boot_info().is_err());

    let now = Utc::now();
    assert_eq!(host.read_slowdown_events(now).status, ReadStatus::Error);
    assert_eq!(host.read_shell_core_snapshot(now).status, ReadStatus::Error);

    assert!(host.scan_startup_sources(false).is_err());
    assert!(host.set_startup_item_enabled("item", false).is_err());

    let acl = host.check_acl_status().unwrap();
    assert_eq!(acl.state, AclState::Unknown);
    assert!(!acl.backup_exists);
    assert!(host.grant_read_only_acl().is_err());
    assert!(host.restore_acl_from_backup().is_err());
}

#[test]
fn registry_and_integration_helpers_parse_cleanly() {
    assert_eq!(
        boottime_win::helpers::format_startup_run_command(
            r#"  "C:\Program Files\BootTime\BootTime.exe"  "#
        ),
        r#""C:\Program Files\BootTime\BootTime.exe" --post-boot"#
    );

    let reg_sz = "\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Run\n    BootTime    REG_SZ    \"C:\\Apps\\BootTime.exe\" --post-boot\n";
    assert_eq!(
        boottime_win::helpers::parse_reg_query_string_value(reg_sz, "BootTime").as_deref(),
        Some(r#""C:\Apps\BootTime.exe" --post-boot"#)
    );
    assert!(boottime_win::helpers::parse_reg_query_string_value(reg_sz, "Other").is_none());

    let reg_bin = "\nHKEY_CURRENT_USER\\...\\StartupApproved\\Run\n    BootTime    REG_BINARY    030000001122334455667788\n";
    let decoded = boottime_win::helpers::parse_reg_query_binary_hex(reg_bin, "BootTime").unwrap();
    assert_eq!(decoded.len(), 12);
    assert_eq!(decode_startup_approved(&decoded), StartupState::Disabled);

    let reg_dword = "\nHKEY_CURRENT_USER\\...\\Notifications\\Settings\\io.github.ugospa.boottime\n    Enabled    REG_DWORD    0x0\n";
    assert_eq!(
        boottime_win::helpers::parse_reg_query_dword_value(reg_dword, "Enabled"),
        Some(0)
    );
    let reg_dword_dec = "    ShowInSettings    REG_DWORD    1\n";
    assert_eq!(
        boottime_win::helpers::parse_reg_query_dword_value(reg_dword_dec, "ShowInSettings"),
        Some(1)
    );

    assert!(boottime_win::helpers::is_allowed_windows_settings_uri(
        "ms-settings:startupapps"
    ));
    assert!(boottime_win::helpers::is_allowed_windows_settings_uri(
        "MS-SETTINGS:notifications"
    ));
    assert!(!boottime_win::helpers::is_allowed_windows_settings_uri(
        "ms-settings:privacy"
    ));
    assert!(!boottime_win::helpers::is_allowed_windows_settings_uri(
        "https://example.com"
    ));

    let dir = std::env::temp_dir().join(format!("boottime-icon-test-{}", std::process::id()));
    let icon_path = dir.join("icons").join("boottime.png");
    let sample = b"png-bytes-v1";
    boottime_win::helpers::materialize_icon_png(&icon_path, sample).unwrap();
    assert_eq!(std::fs::read(&icon_path).unwrap(), sample);
    // Idempotent second call.
    boottime_win::helpers::materialize_icon_png(&icon_path, sample).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(not(windows))]
#[test]
fn windows_host_app_integration_degrades_gracefully_on_non_windows() {
    use boottime_core::{AppIntegrationHost, BootNotificationPayload, StartupRegistrationState};
    let host = WindowsHost::new();
    assert_eq!(
        host.query_startup_registration(),
        (StartupRegistrationState::NotRegistered, None)
    );
    assert!(host.set_startup_registration("BootTime.exe", true).is_err());
    assert!(host
        .ensure_windows_identity("BootTime.exe", "icon.png")
        .is_err());
    assert!(host.unregister_windows_integration().is_ok());
    assert_eq!(host.query_notification_integration(), (false, None));
    let payload = BootNotificationPayload {
        boot_id: "b1".to_string(),
        title: "t".to_string(),
        summary_line: "s".to_string(),
        detail_line: None,
        launch_uri: "boottime://boot/b1".to_string(),
        action_label: "Open".to_string(),
        attribution: "BootTime".to_string(),
    };
    assert!(host.send_boot_notification(&payload).is_err());
    assert!(host.open_windows_settings("https://evil.example").is_err());
    assert!(host
        .open_windows_settings("ms-settings:startupapps")
        .is_err());
    boottime_win::set_current_process_aumid("io.github.ugospa.boottime");
}

#[test]
fn update_swapper_scripts_and_non_windows_update_host() {
    use boottime_core::InstallEdition;

    let nsis_script =
        boottime_win::helpers::build_update_swapper_script(InstallEdition::FullInstalled);
    assert!(nsis_script.contains("BOOTTIME_ASSET_PATH"));
    assert!(nsis_script.contains("Start-Process"));

    let portable_script =
        boottime_win::helpers::build_update_swapper_script(InstallEdition::FullPortable);
    assert!(portable_script.contains("bin\\boottime.exe"));
    assert!(portable_script.contains("BootTime.exe"));
    assert!(portable_script.contains("BOOTTIME_RELAUNCH_GUI"));

    let cli_script = boottime_win::helpers::build_update_swapper_script(InstallEdition::CliOnly);
    assert!(cli_script.contains("boottime.exe"));
    assert!(!cli_script.contains("BootTime.exe"));

    #[cfg(not(windows))]
    {
        use boottime_core::UpdateHost;
        let host = WindowsHost::new();
        assert!(host.fetch_release(None).is_err());
        assert!(host.open_external_url("https://evil.example").is_err());
        assert!(host
            .open_external_url("https://github.com/uGoSPA/BootTime/releases")
            .is_err());
    }
}

#[test]
fn windows_11_system_accent_helpers_and_colors_uri() {
    use boottime_win::helpers::{
        build_system_appearance, dword_abgr_to_hex, dword_argb_to_hex,
        is_allowed_windows_settings_uri, is_windows_11_22h2_build, is_windows_11_build,
        parse_windows_accent_palette, parse_windows_build_number,
    };

    assert!(is_allowed_windows_settings_uri("ms-settings:colors"));
    assert!(is_allowed_windows_settings_uri("MS-SETTINGS:COLORS"));
    assert!(is_allowed_windows_settings_uri(
        "ms-settings:easeofaccess-visualeffects"
    ));
    assert!(is_allowed_windows_settings_uri(
        "MS-SETTINGS:EASEOFACCESS-VISUALEFFECTS"
    ));
    assert!(!is_allowed_windows_settings_uri("ms-settings:display"));

    assert_eq!(parse_windows_build_number("22631"), Some(22631));
    assert_eq!(parse_windows_build_number(" 19045 \r\n"), Some(19045));
    assert_eq!(parse_windows_build_number("invalid"), None);
    assert!(!is_windows_11_build(19045));
    assert!(!is_windows_11_build(21999));
    assert!(is_windows_11_build(22000));
    assert!(is_windows_11_build(26100));
    assert!(!is_windows_11_22h2_build(22000));
    assert!(!is_windows_11_22h2_build(22620));
    assert!(is_windows_11_22h2_build(22621));
    assert!(is_windows_11_22h2_build(26100));

    // ABGR 0xff_d4_78_00 => R=0x00, G=0x78, B=0xd4 => #0078d4
    assert_eq!(dword_abgr_to_hex(0xffd4_7800), "#0078d4");
    // ARGB 0xc4_6b_69_d6 => R=0x6b, G=0x69, B=0xd6 => #6b69d6
    assert_eq!(dword_argb_to_hex(0xc46b_69d6), "#6b69d6");

    // 8 RGBA quads (32 bytes)
    let palette: [u8; 32] = [
        0xc0, 0xc0, 0xff, 0xff, // idx 0
        0x9c, 0x9a, 0xff, 0xff, // idx 1 (dark-mode light2)
        0x82, 0x80, 0xe8, 0xff, // idx 2
        0x6b, 0x69, 0xd6, 0xff, // idx 3 (base)
        0x54, 0x52, 0xb8, 0xff, // idx 4 (light-mode dark1)
        0x3e, 0x3c, 0x94, 0xff, // idx 5
        0x2a, 0x28, 0x6e, 0xff, // idx 6
        0x19, 0x18, 0x45, 0xff, // idx 7
    ];
    let parsed = parse_windows_accent_palette(&palette).unwrap();
    assert_eq!(
        parsed,
        (
            "#6b69d6".to_string(),
            "#5452b8".to_string(),
            "#9c9aff".to_string()
        )
    );
    assert!(parse_windows_accent_palette(&palette[..24]).is_none());

    // Windows 10 hides accent & Mica while preserving visual-effects flags.
    let win10 = build_system_appearance(
        Some(19045),
        Some(0xffd4_7800),
        Some(0xffd4_7800),
        Some(&palette),
        Some(0xc46b_69d6),
        Some(true),
        Some(false),
    );
    assert!(!win10.supports_system_accent);
    assert!(!win10.supports_mica);
    assert_eq!(win10.windows_build, Some(19045));
    assert!(win10.accent_hex.is_none());
    assert_eq!(win10.transparency_enabled, Some(true));
    assert_eq!(win10.always_show_scrollbars, Some(false));

    // Windows 11 21H2 supports accent sync but not native Mica backdrop.
    let win11_21h2 = build_system_appearance(
        Some(22000),
        Some(0xffd4_7800),
        None,
        None,
        None,
        Some(false),
        Some(true),
    );
    assert!(win11_21h2.supports_system_accent);
    assert!(!win11_21h2.supports_mica);
    assert_eq!(win11_21h2.transparency_enabled, Some(false));
    assert_eq!(win11_21h2.always_show_scrollbars, Some(true));

    // Unknown build must also stay hidden.
    let unknown = build_system_appearance(None, Some(0xffd4_7800), None, None, None, None, None);
    assert!(!unknown.supports_system_accent);
    assert!(!unknown.supports_mica);

    // Windows 11 22H2+ prefers DWM AccentColor, enables Mica, and includes palette variants.
    let win11 = build_system_appearance(
        Some(22631),
        Some(0xffd4_7800),
        Some(0xff11_2233),
        Some(&palette),
        Some(0xc4aa_bbcc),
        Some(true),
        Some(false),
    );
    assert!(win11.supports_system_accent);
    assert!(win11.supports_mica);
    assert_eq!(win11.windows_build, Some(22631));
    assert_eq!(win11.accent_hex.as_deref(), Some("#0078d4"));
    assert_eq!(win11.accent_light_hex.as_deref(), Some("#5452b8"));
    assert_eq!(win11.accent_dark_hex.as_deref(), Some("#9c9aff"));
    assert_eq!(win11.transparency_enabled, Some(true));
    assert_eq!(win11.always_show_scrollbars, Some(false));

    // Windows 11 falls back to palette base then ColorizationColor.
    let win11_fallback =
        build_system_appearance(Some(22631), None, None, None, Some(0xc46b_69d6), None, None);
    assert!(win11_fallback.supports_system_accent);
    assert!(win11_fallback.supports_mica);
    assert_eq!(win11_fallback.accent_hex.as_deref(), Some("#6b69d6"));
    assert!(win11_fallback.accent_light_hex.is_none());

    #[cfg(not(windows))]
    {
        use boottime_core::AppIntegrationHost;
        let host = WindowsHost::new();
        let app = host.query_system_appearance();
        assert!(!app.supports_system_accent);
        assert!(app.accent_hex.is_none());
    }
}

#[test]
fn apply_window_mica_rejects_null_hwnd() {
    assert!(!boottime_win::apply_window_mica(0, true, true));
    assert!(!boottime_win::apply_window_mica(0, false, false));
}

#[test]
fn update_progress_line_and_percent_helpers() {
    use boottime_win::helpers::{compute_download_stage_percent, parse_update_progress_line};

    assert_eq!(
        parse_update_progress_line("PROGRESS:512:1024"),
        Some((512, Some(1024)))
    );
    assert_eq!(
        parse_update_progress_line("  PROGRESS:2048:0 \r\n"),
        Some((2048, None))
    );
    assert_eq!(parse_update_progress_line("SHA256:abcdef"), None);
    assert_eq!(parse_update_progress_line("PROGRESS:bad:100"), None);

    assert_eq!(compute_download_stage_percent(0, Some(1000)), 10);
    assert_eq!(compute_download_stage_percent(500, Some(1000)), 48);
    assert_eq!(compute_download_stage_percent(1000, Some(1000)), 85);
    assert_eq!(compute_download_stage_percent(1500, Some(1000)), 85);
    assert_eq!(compute_download_stage_percent(500, None), 10);
    assert_eq!(compute_download_stage_percent(500, Some(0)), 10);

    let installed = boottime_win::helpers::build_update_swapper_script(
        boottime_core::InstallEdition::FullInstalled,
    );
    assert!(installed.contains("-WindowStyle Normal"));
    assert!(installed.contains("boottime-update-error.log"));
}

#[test]
fn synthetic_notification_settings_stub_detection() {
    use boottime_win::helpers::{
        is_synthetic_notification_settings_stub, parse_reg_query_value_names,
    };

    let empty = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings\\io.github.ugospa.boottime\r\n";
    assert!(parse_reg_query_value_names(empty).is_empty());
    assert!(is_synthetic_notification_settings_stub(empty));

    let stub_only = r#"
HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\io.github.ugospa.boottime
    ShowInActionCenter    REG_DWORD    0x1
"#;
    assert_eq!(
        parse_reg_query_value_names(stub_only),
        vec!["ShowInActionCenter"]
    );
    assert!(is_synthetic_notification_settings_stub(stub_only));

    let stub_with_enabled_1 = r#"
HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\io.github.ugospa.boottime
    ShowInActionCenter    REG_DWORD    0x1
    Enabled    REG_DWORD    0x1
"#;
    assert!(is_synthetic_notification_settings_stub(stub_with_enabled_1));

    // User explicitly muted notifications — must NOT delete.
    let muted_with_stub = r#"
HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\io.github.ugospa.boottime
    ShowInActionCenter    REG_DWORD    0x1
    Enabled    REG_DWORD    0x0
"#;
    assert!(!is_synthetic_notification_settings_stub(muted_with_stub));

    // Only Enabled value — OS/user-owned key, must NOT delete.
    let enabled_only = r#"
HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\io.github.ugospa.boottime
    Enabled    REG_DWORD    0x1
"#;
    assert!(!is_synthetic_notification_settings_stub(enabled_only));

    // Real WPN-managed key containing Rank / LastNotificationAddedTime — must NOT delete.
    let wpn_managed = r#"
HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\io.github.ugospa.boottime
    ShowInActionCenter    REG_DWORD    0x1
    LastNotificationAddedTime    REG_QWORD    0x1db5a1234567890
"#;
    assert_eq!(
        parse_reg_query_value_names(wpn_managed),
        vec!["ShowInActionCenter", "LastNotificationAddedTime"]
    );
    assert!(!is_synthetic_notification_settings_stub(wpn_managed));
}

#[test]
fn build_runas_arguments_quotes_and_prevents_loop() {
    use boottime_win::helpers::build_runas_arguments;

    assert_eq!(build_runas_arguments(&[]), "--no-auto-elevate");

    let args = vec![
        "boottime://boot/latest".to_string(),
        "--no-auto-elevate".to_string(),
        "path with spaces\\".to_string(),
        "say \"hi\"".to_string(),
    ];
    assert_eq!(
        build_runas_arguments(&args),
        r#"boottime://boot/latest "path with spaces\\" "say \"hi\"" --no-auto-elevate"#
    );

    assert_eq!(
        build_runas_arguments(&["".to_string()]),
        "\"\" --no-auto-elevate"
    );
}

#[test]
fn parse_boot_events_with_kernel_types_resolves_real_event_100() {
    use boottime_core::BootType;
    use boottime_win::ps_decode::parse_boot_events_with_kernel_types;

    let boot_xml = r#"<Events>
<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
  <System><EventID>100</EventID><TimeCreated SystemTime="2026-12-31T15:18:00.000Z"/></System>
  <EventData>
    <Data Name="BootStartTime">2026-12-31T15:16:25.7154087Z</Data>
    <Data Name="BootIsDegradation">true</Data>
    <Data Name="BootSmssInitTime">16122</Data>
    <Data Name="MainPathBootTime">27774</Data>
    <Data Name="BootPostBootTime">43300</Data>
    <Data Name="BootTime">71074</Data>
  </EventData>
</Event>
<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
  <System><EventID>100</EventID><TimeCreated SystemTime="2026-12-30T14:08:00.000Z"/></System>
  <EventData>
    <Data Name="BootStartTime">2026-12-30T14:06:55.7134649Z</Data>
    <Data Name="BootIsDegradation">false</Data>
    <Data Name="MainPathBootTime">27873</Data>
    <Data Name="BootPostBootTime">36900</Data>
    <Data Name="BootTime">64773</Data>
  </EventData>
</Event>
<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
  <System><EventID>100</EventID><TimeCreated SystemTime="2026-12-29T16:15:30.000Z"/></System>
  <EventData>
    <Data Name="BootStartTime">2026-12-29T16:14:06.7129576Z</Data>
    <Data Name="MainPathBootTime">28447</Data>
    <Data Name="BootPostBootTime">44300</Data>
    <Data Name="BootTime">72747</Data>
  </EventData>
</Event>
</Events>"#;

    let kernel_boot_xml = r#"<Events>
<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
  <System>
    <Provider Name="Microsoft-Windows-Kernel-Boot"/>
    <EventID>27</EventID>
    <TimeCreated SystemTime="2026-12-31T15:16:28.500Z"/>
  </System>
  <EventData><Data Name="BootType">0</Data></EventData>
</Event>
<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
  <System>
    <Provider Name="Microsoft-Windows-Kernel-Boot"/>
    <EventID>27</EventID>
    <TimeCreated SystemTime="2026-12-30T14:06:58.200Z"/>
  </System>
  <EventData><Data Name="BootType">0x1</Data></EventData>
</Event>
<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
  <System>
    <Provider Name="Microsoft-Windows-Kernel-Boot"/>
    <EventID>27</EventID>
    <TimeCreated SystemTime="2026-12-29T16:14:09.100Z"/>
  </System>
  <EventData><Data Name="BootType">0x2</Data></EventData>
</Event>
</Events>"#;

    let read = parse_boot_events_with_kernel_types(boot_xml, Some(kernel_boot_xml), Some(2794));
    assert_eq!(read.status, ReadStatus::Ok);
    assert_eq!(read.items.len(), 3);
    assert_eq!(read.items[0].boot_type, BootType::Cold);
    assert!(read.items[0].is_degraded);
    assert_eq!(read.items[0].phases.smss_init_ms, Some(16122));
    assert_eq!(read.items[1].boot_type, BootType::FastStartup);
    assert!(!read.items[1].is_degraded);
    assert_eq!(read.items[2].boot_type, BootType::Hibernate);
}

#[test]
fn hibernate_resume_task_xml_and_query_parsing() {
    use boottime_core::StartupRegistrationState;
    use boottime_win::helpers::{
        build_hibernate_resume_task_xml, decode_schtasks_output, encode_utf16le_bom,
        format_hibernate_resume_task_command, parse_schtasks_query_xml_state,
    };

    let exe = r"C:\Program Files\Boot & Time\BootTime.exe";
    assert_eq!(
        format_hibernate_resume_task_command(exe),
        r#""C:\Program Files\Boot & Time\BootTime.exe" --post-resume"#
    );

    let xml = build_hibernate_resume_task_xml(exe);
    assert!(xml.contains("Microsoft-Windows-Power-Troubleshooter"));
    assert!(xml.contains("EffectiveState") && xml.contains("TargetState"));
    assert!(xml.contains("<Command>C:\\Program Files\\Boot &amp; Time\\BootTime.exe</Command>"));
    assert!(xml.contains("<Arguments>--post-resume</Arguments>"));
    assert!(xml.contains("<RunLevel>LeastPrivilege</RunLevel>"));

    // Round-trip UTF-16LE BOM encoding + decoding.
    let encoded = encode_utf16le_bom(&xml);
    assert_eq!(&encoded[..2], &[0xFF, 0xFE]);
    let decoded = decode_schtasks_output(&encoded);
    assert_eq!(decoded, xml);

    // Query XML parser: enabled task.
    let (state, cmd) = parse_schtasks_query_xml_state(&xml);
    assert_eq!(state, StartupRegistrationState::Enabled);
    assert_eq!(
        cmd.as_deref(),
        Some(r#""C:\Program Files\Boot & Time\BootTime.exe" --post-resume"#)
    );

    // Disabled in <Settings>
    let disabled_settings = xml.replace(
        "<Enabled>true</Enabled>\n    <Hidden>",
        "<Enabled>false</Enabled>\n    <Hidden>",
    );
    assert_ne!(disabled_settings, xml);
    let (state_dis, _) = parse_schtasks_query_xml_state(&disabled_settings);
    assert_eq!(state_dis, StartupRegistrationState::Disabled);

    // Disabled in <EventTrigger>
    let disabled_trigger = xml.replacen("<Enabled>true</Enabled>", "<Enabled>false</Enabled>", 1);
    let (state_trig_dis, _) = parse_schtasks_query_xml_state(&disabled_trigger);
    assert_eq!(state_trig_dis, StartupRegistrationState::Disabled);
}

#[test]
fn merge_boot_and_resume_events_and_effective_last_boot_utc() {
    use boottime_core::{BootType, KernelBootTypeEvent};
    use boottime_win::ps_decode::{merge_boot_and_resume_events, resolve_effective_last_boot_utc};
    use chrono::DateTime;

    let boot_100_xml = r#"<Events>
<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
  <System><EventID>100</EventID><TimeCreated SystemTime="2026-12-31T17:08:50.000Z"/></System>
  <EventData>
    <Data Name="BootStartTime">2026-12-31T17:07:36.715Z</Data>
    <Data Name="MainPathBootTime">22000</Data>
    <Data Name="BootPostBootTime">18000</Data>
    <Data Name="BootTime">40000</Data>
  </EventData>
</Event>
</Events>"#;

    let kb_xml = r#"<Events>
<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
  <System><EventID>27</EventID><TimeCreated SystemTime="2026-12-31T17:20:31.853Z"/></System>
  <EventData><Data Name="BootType">0x1</Data></EventData>
</Event>
<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
  <System><EventID>27</EventID><TimeCreated SystemTime="2026-12-31T17:07:39.000Z"/></System>
  <EventData><Data Name="BootType">0x0</Data></EventData>
</Event>
</Events>"#;

    let pt_xml = r#"<Events>
<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
  <System><EventID>1</EventID><TimeCreated SystemTime="2026-12-31T17:20:34.167Z"/></System>
  <EventData>
    <Data Name="WakeTime">2026-12-31T17:20:33.148Z</Data>
    <Data Name="WakeDuration">2648</Data>
    <Data Name="BiosInitDuration">2878</Data>
    <Data Name="HiberReadDuration">1465</Data>
    <Data Name="DriverInitDuration">1352</Data>
    <Data Name="TargetState">6</Data>
    <Data Name="EffectiveState">5</Data>
  </EventData>
</Event>
</Events>"#;

    let merged = merge_boot_and_resume_events(
        Some(boot_100_xml),
        Some(kb_xml),
        Some(pt_xml),
        None,
        Some(2875),
        10,
    );
    assert_eq!(merged.len(), 2);
    assert_eq!(merged[0].boot_type, BootType::FastStartup);
    assert_eq!(merged[1].boot_type, BootType::Cold);

    // resolve_effective_last_boot_utc prefers newer Fast Startup / Hibernate KB27 over stale WMI LastBootUpTime.
    let wmi_cold = DateTime::parse_from_rfc3339("2026-12-31T17:07:36.715Z")
        .unwrap()
        .with_timezone(&Utc);
    let fast_kb27 = KernelBootTypeEvent {
        time_created_utc: DateTime::parse_from_rfc3339("2026-12-31T17:20:31.853Z")
            .unwrap()
            .with_timezone(&Utc),
        boot_type: BootType::FastStartup,
    };
    let cold_kb27 = KernelBootTypeEvent {
        time_created_utc: DateTime::parse_from_rfc3339("2026-12-31T17:25:00.000Z")
            .unwrap()
            .with_timezone(&Utc),
        boot_type: BootType::Cold,
    };
    assert_eq!(
        resolve_effective_last_boot_utc(wmi_cold, Some(fast_kb27)),
        fast_kb27.time_created_utc
    );
    // Cold KB27 does NOT override WMI LastBootUpTime.
    assert_eq!(
        resolve_effective_last_boot_utc(wmi_cold, Some(cold_kb27)),
        wmi_cold
    );
}
