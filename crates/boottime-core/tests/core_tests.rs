use chrono::{DateTime, Duration, Utc};

use boottime_core::{
    build_boot_notification_payload, build_phase_waterfall, compare_baseline_window, compare_boots,
    correlate_startup_inventory, diff_startup_inventories, executable_basename,
    extract_executable_path, format_toast_xml, normalize_executable_key, normalize_startup_items,
    parse_boot_event_100, parse_boottime_launch_uri, parse_event_data, parse_shell_core_event,
    parse_slowdown_event, rank_slowdowns, redact_command_args, resolve_boot_startup,
    resolve_boot_startup_default, sanitize_path, AclManager, AclState, AclStatus,
    AppIntegrationHost, AttributionConfig, AttributionState, BootDegradationInfo, BootEventRead,
    BootPhaseBreakdown, BootRecord, BootTelemetryHost, BootType, ChangeBaseline, ControlCapability,
    CoverageStatus, CurrentBootInfo, InMemoryHost, LaunchTarget, LogonAnchor, ParsedShellEvent,
    PrivacyContext, ReadStatus, RunKeyEvent, ShellCoreSnapshot, SlowdownItem, SlowdownKind,
    SlowdownPlacement, StartupInventory, StartupInventoryHost, StartupItem,
    StartupRegistrationState, StartupScope, StartupSourceKind, StartupSourceResult, StartupState,
    StartupTier, StartupTrigger, WINDOWS_NOTIFICATIONS_SETTINGS_URI, WINDOWS_STARTUP_SETTINGS_URI,
};

fn ts(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .expect("valid test timestamp")
        .with_timezone(&Utc)
}

fn sample_boot(
    start: &str,
    main_path_ms: u64,
    post_boot_ms: u64,
    wait_ms: u64,
    firmware_ms: Option<u64>,
) -> BootRecord {
    let boot_start_utc = ts(start);
    let recorded_at_utc =
        boot_start_utc + Duration::milliseconds((main_path_ms + post_boot_ms) as i64);
    BootRecord {
        boot_id: BootRecord::deterministic_id(true, boot_start_utc, recorded_at_utc),
        boot_start_utc,
        recorded_at_utc,
        start_known: true,
        boot_start_raw: Some(start.to_string()),
        boot_type: BootType::Cold,
        is_degraded: false,
        degradation: None,
        firmware_ms,
        phases: BootPhaseBreakdown {
            firmware_ms,
            hiber_read_ms: None,
            kernel_init_ms: Some(1200),
            driver_init_ms: Some(2500),
            devices_init_ms: Some(800),
            prefetch_init_ms: Some(400),
            smss_init_ms: Some(600),
            winlogon_init_ms: Some(1100),
            explorer_init_ms: Some(1800),
            shell_startup_ms: Some(900),
            main_path_ms,
            post_boot_ms,
            total_ms: main_path_ms + post_boot_ms,
            user_logon_wait_ms: wait_ms,
        },
        startup_apps_count: 5,
    }
}

fn sample_startup_item(
    id: &str,
    name: &str,
    command: &str,
    state: StartupState,
    tier: StartupTier,
    capability: ControlCapability,
) -> StartupItem {
    StartupItem {
        id: id.to_string(),
        name: name.to_string(),
        source_kind: StartupSourceKind::RegistryRun,
        tier,
        scope: StartupScope::CurrentUser,
        state,
        control_capability: capability,
        location: "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run".to_string(),
        command: command.to_string(),
        executable_path: extract_executable_path(command),
        exists: Some(true),
        publisher: Some("Example Corp".to_string()),
        description: None,
        triggers: vec![StartupTrigger::Logon],
        requires_elevation: false,
        observed_delay_ms: None,
        observed_launch_ms: None,
    }
}

#[test]
fn xml_entity_unescaping_handles_text_and_attributes() {
    let xml = r#"<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
        <System>
            <EventID>9707</EventID>
            <TimeCreated SystemTime="2026-12-29T10:00:15.500Z"/>
            <EventRecordID>42</EventRecordID>
            <Execution ProcessID="1234"/>
            <Security UserID="S-1-5-21-111-222-333-1001"/>
        </System>
        <EventData>
            <Data Name="Command">&quot;C:\Program Files\Tom &amp; Jerry\app.exe&quot; --tag=&lt;prod&gt;</Data>
            <Data Name="KeyName">HKCU\Software\Microsoft\Windows\CurrentVersion\Run</Data>
            <Data Name="EmptyField"/>
        </EventData>
    </Event>"#;

    let data = parse_event_data(xml).expect("parse data");
    assert_eq!(
        data.get("Command").map(String::as_str),
        Some(r#""C:\Program Files\Tom & Jerry\app.exe" --tag=<prod>"#)
    );
    assert_eq!(data.get("EmptyField").map(String::as_str), Some(""));

    let shell = parse_shell_core_event(xml).expect("parse shell");
    match shell {
        ParsedShellEvent::RunKey(ev) => {
            assert_eq!(ev.event_id, 9707);
            assert_eq!(ev.record_id, 42);
            assert_eq!(ev.process_id, 1234);
            assert_eq!(ev.user_sid.as_deref(), Some("S-1-5-21-111-222-333-1001"));
            // Quotes MUST be preserved!
            assert_eq!(
                ev.command,
                r#""C:\Program Files\Tom & Jerry\app.exe" --tag=<prod>"#
            );
            assert_eq!(
                ev.key_name.as_deref(),
                Some("HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run")
            );
        }
        other => panic!("expected RunKey, got {other:?}"),
    }
}

#[test]
fn parse_event_100_all_phases_and_boot_types() {
    let make_xml = |boot_type: &str, degraded: &str| {
        format!(
            r#"<Event>
                <System>
                    <EventID>100</EventID>
                    <TimeCreated SystemTime="2026-12-29T10:01:00.000Z"/>
                </System>
                <EventData>
                    <Data Name="BootStartTime">2026-12-29T10:00:00.250Z</Data>
                    <Data Name="BootType">{boot_type}</Data>
                    <Data Name="BootIsDegraded">{degraded}</Data>
                    <Data Name="BootKernelInitTime">1100</Data>
                    <Data Name="BootDriverInitTime">2200</Data>
                    <Data Name="BootDevicesInitTime">700</Data>
                    <Data Name="BootPrefetchInitTime">300</Data>
                    <Data Name="BootSMSSInitTime">550</Data>
                    <Data Name="BootWinlogonInitTime">950</Data>
                    <Data Name="BootExplorerInitTime">1700</Data>
                    <Data Name="BootShellStartupTime">850</Data>
                    <Data Name="MainPathBootTime">12000</Data>
                    <Data Name="BootPostBootTime">18000</Data>
                    <Data Name="BootTime">30000</Data>
                    <Data Name="UserLogonWaitDuration">4000</Data>
                    <Data Name="BootNumStartupApps">9</Data>
                </EventData>
            </Event>"#
        )
    };

    let cold = parse_boot_event_100(&make_xml("0", "true"), None, Some(5400)).expect("cold boot");
    assert!(cold.start_known);
    assert_eq!(cold.boot_id, "2026-12-29T10:00:00.250Z");
    assert_eq!(cold.boot_type, BootType::Cold);
    assert!(cold.is_degraded);
    assert_eq!(cold.firmware_ms, Some(5400));
    assert_eq!(cold.phases.firmware_ms, Some(5400));
    assert_eq!(cold.phases.kernel_init_ms, Some(1100));
    assert_eq!(cold.phases.driver_init_ms, Some(2200));
    assert_eq!(cold.phases.devices_init_ms, Some(700));
    assert_eq!(cold.phases.prefetch_init_ms, Some(300));
    assert_eq!(cold.phases.smss_init_ms, Some(550));
    assert_eq!(cold.phases.winlogon_init_ms, Some(950));
    assert_eq!(cold.phases.explorer_init_ms, Some(1700));
    assert_eq!(cold.phases.shell_startup_ms, Some(850));
    assert_eq!(cold.phases.main_path_ms, 12000);
    assert_eq!(cold.phases.post_boot_ms, 18000);
    assert_eq!(cold.phases.total_ms, 30000);
    assert_eq!(cold.phases.user_logon_wait_ms, 4000);
    assert_eq!(cold.startup_apps_count, 9);

    let fast = parse_boot_event_100(&make_xml("1", "false"), None, None).expect("fast startup");
    assert_eq!(fast.boot_type, BootType::FastStartup);
    assert!(!fast.is_degraded);

    let unknown = parse_boot_event_100(&make_xml("9", "0"), None, None).expect("unknown boot type");
    assert_eq!(unknown.boot_type, BootType::Unknown);

    assert_eq!(BootType::from_raw(Some("2")), BootType::Hibernate);
    assert_eq!(BootType::from_raw(Some("0x0")), BootType::Cold);
    assert_eq!(BootType::from_raw(Some("0x1")), BootType::FastStartup);
    assert_eq!(BootType::from_raw(Some("0x2")), BootType::Hibernate);
    assert_eq!(BootType::from_raw(Some("0X2")), BootType::Hibernate);
    assert_eq!(BootType::from_raw(Some("   ")), BootType::Unknown);

    // Real Windows Diagnostics-Performance Event 100 omits `BootType` and uses
    // `BootIsDegradation` + `BootSmssInitTime`.
    let real_win_xml = r#"<Event>
        <System>
            <EventID>100</EventID>
            <TimeCreated SystemTime="2026-12-31T15:18:00.000Z"/>
        </System>
        <EventData>
            <Data Name="BootStartTime">2026-12-31T15:16:25.7154087Z</Data>
            <Data Name="BootIsDegradation">true</Data>
            <Data Name="BootSmssInitTime">16122</Data>
            <Data Name="MainPathBootTime">27774</Data>
            <Data Name="BootPostBootTime">43300</Data>
            <Data Name="BootTime">71074</Data>
        </EventData>
    </Event>"#;
    let real = parse_boot_event_100(real_win_xml, None, Some(2794)).expect("real win event 100");
    assert_eq!(real.boot_type, BootType::Unknown);
    assert!(real.is_degraded);
    assert_eq!(real.phases.smss_init_ms, Some(16122));
}

#[test]
fn parse_event_100_missing_or_garbage_boot_start_time_falls_back() {
    let missing_xml = r#"<Event>
        <System><EventID>100</EventID><TimeCreated SystemTime="2026-12-29T10:05:00.000Z"/></System>
        <EventData>
            <Data Name="MainPathBootTime">10000</Data>
            <Data Name="BootPostBootTime">5000</Data>
            <Data Name="BootTime">15000</Data>
        </EventData>
    </Event>"#;
    let rec = parse_boot_event_100(missing_xml, None, None).expect("missing start");
    assert!(!rec.start_known);
    assert_eq!(rec.boot_start_utc, ts("2026-12-29T10:05:00.000Z"));
    assert_eq!(rec.boot_start_raw, None);
    assert_eq!(rec.boot_id, "fallback:2026-12-29T10:05:00.000Z");

    let garbage_xml = r#"<Event>
        <System><EventID>100</EventID><TimeCreated SystemTime="2026-12-29T10:06:00.000Z"/></System>
        <EventData>
            <Data Name="BootStartTime">not-a-timestamp</Data>
            <Data Name="MainPathBootTime">10000</Data>
            <Data Name="BootPostBootTime">5000</Data>
            <Data Name="BootTime">15000</Data>
        </EventData>
    </Event>"#;
    let rec = parse_boot_event_100(garbage_xml, None, None).expect("garbage start");
    assert!(!rec.start_known);
    assert_eq!(rec.boot_start_utc, ts("2026-12-29T10:06:00.000Z"));
    assert_eq!(rec.boot_start_raw.as_deref(), Some("not-a-timestamp"));
    assert_eq!(rec.boot_id, "fallback:2026-12-29T10:06:00.000Z");
}

#[test]
fn parse_slowdown_events_placement_and_display_name() {
    let app_xml = r#"<Event>
        <System><EventID>101</EventID></System>
        <EventData>
            <Data Name="StartTime">2026-12-29T10:00:00.000Z</Data>
            <Data Name="Name">Discord.exe</Data>
            <Data Name="FriendlyName">Discord Desktop</Data>
            <Data Name="TotalTime">3200</Data>
            <Data Name="DegradationTime">1400</Data>
        </EventData>
    </Event>"#;
    let app = parse_slowdown_event(app_xml, None).expect("parse 101");
    assert_eq!(app.kind, SlowdownKind::App);
    assert_eq!(app.placement, SlowdownPlacement::Unknown);
    assert_eq!(app.display_name, "Discord Desktop (Discord.exe)");
    assert_eq!(app.total_ms, 3200);
    assert_eq!(app.degradation_ms, 1400);

    let bg_prefetch_xml = r#"<Event>
        <System><EventID>106</EventID></System>
        <EventData>
            <Data Name="StartTime">2026-12-29T10:00:00.000Z</Data>
            <Data Name="Name">BgPrefetch</Data>
            <Data Name="FriendlyName">BgPrefetch</Data>
            <Data Name="TotalTime">500</Data>
            <Data Name="DegradationTime">200</Data>
        </EventData>
    </Event>"#;
    let bg = parse_slowdown_event(bg_prefetch_xml, None).expect("parse 106");
    assert_eq!(bg.kind, SlowdownKind::BackgroundPrefetch);
    assert_eq!(bg.placement, SlowdownPlacement::Unknown);
    assert_eq!(bg.display_name, "BgPrefetch");

    let driver_xml = r#"<Event>
        <System><EventID>102</EventID></System>
        <EventData>
            <Data Name="StartTime">2026-12-29T10:00:00.000Z</Data>
            <Data Name="Name">nvlddmkm.sys</Data>
            <Data Name="TotalTime">2100</Data>
            <Data Name="DegradationTime">800</Data>
        </EventData>
    </Event>"#;
    let driver = parse_slowdown_event(driver_xml, None).expect("parse 102");
    assert_eq!(driver.kind, SlowdownKind::Driver);
    assert_eq!(driver.placement, SlowdownPlacement::BeforeDesktop);
    assert_eq!(driver.display_name, "nvlddmkm.sys");
}

#[test]
fn parse_shell_core_anchor_filters_non_all_logon_tasks() {
    let keep_xml = r#"<Event>
        <System>
            <EventID>62170</EventID>
            <TimeCreated SystemTime="2026-12-29T10:00:11.000Z"/>
            <EventRecordID>10</EventRecordID>
            <Execution ProcessID="500"/>
            <Security UserID="S-1-5-21-1"/>
        </System>
        <EventData><Data Name="TaskName">AllLogonTasks</Data></EventData>
    </Event>"#;
    assert!(matches!(
        parse_shell_core_event(keep_xml).expect("parse anchor"),
        ParsedShellEvent::Anchor(_)
    ));

    let ignore_xml = keep_xml.replace("AllLogonTasks", "OtherTask");
    assert!(matches!(
        parse_shell_core_event(&ignore_xml).expect("parse ignored"),
        ParsedShellEvent::Ignored { event_id: 62170 }
    ));
}

#[test]
fn attribution_covers_all_failure_states() {
    let me = "S-1-5-21-1000";
    let other = "S-1-5-21-2000";
    let record = sample_boot("2026-12-29T10:00:00.000Z", 10_000, 15_000, 2_000, None);
    let next_boot = ts("2026-12-29T12:00:00.000Z");

    // LogUnreadable
    let unreadable = ShellCoreSnapshot::unreadable(ReadStatus::AccessDenied, "denied");
    let res = resolve_boot_startup_default(&record, next_boot, &unreadable, me);
    assert_eq!(res.pre_desktop.state, AttributionState::LogUnreadable);
    assert_eq!(res.post_desktop.state, AttributionState::LogUnreadable);

    // NoBootStart
    let mut unknown_start = record.clone();
    unknown_start.start_known = false;
    let ok_snap = ShellCoreSnapshot::ok(Some(ts("2026-12-29T09:00:00.000Z")), vec![], vec![]);
    let res = resolve_boot_startup_default(&unknown_start, next_boot, &ok_snap, me);
    assert_eq!(res.pre_desktop.state, AttributionState::NoBootStart);
    assert_eq!(res.post_desktop.state, AttributionState::NoBootStart);

    // OutOfRange (oldest > boot start, and oldest == None)
    let newer_snap = ShellCoreSnapshot::ok(Some(ts("2026-12-29T10:00:01.000Z")), vec![], vec![]);
    let res = resolve_boot_startup_default(&record, next_boot, &newer_snap, me);
    assert_eq!(res.pre_desktop.state, AttributionState::OutOfRange);
    assert_eq!(res.post_desktop.state, AttributionState::OutOfRange);
    let none_oldest = ShellCoreSnapshot::ok(None, vec![], vec![]);
    assert_eq!(
        resolve_boot_startup_default(&record, next_boot, &none_oldest, me)
            .post_desktop
            .state,
        AttributionState::OutOfRange
    );

    // NoSession
    let res = resolve_boot_startup_default(&record, next_boot, &ok_snap, me);
    assert_eq!(res.pre_desktop.state, AttributionState::NoSession);
    assert_eq!(res.post_desktop.state, AttributionState::NoSession);

    // LateOnly (desktop = 10:00:10, wait = 2s, slack = 30s => latest = 10:00:42)
    let late_snap = ShellCoreSnapshot::ok(
        Some(ts("2026-12-29T09:00:00.000Z")),
        vec![LogonAnchor {
            time_utc: ts("2026-12-29T10:01:00.000Z"),
            record_id: 1,
            process_id: 100,
            user_sid: Some(me.to_string()),
            task_name: "AllLogonTasks".to_string(),
        }],
        vec![],
    );
    let res = resolve_boot_startup_default(&record, next_boot, &late_snap, me);
    assert_eq!(res.pre_desktop.state, AttributionState::NoSession);
    assert_eq!(res.post_desktop.state, AttributionState::LateOnly);
    assert_eq!(
        res.post_desktop.logon_at_utc,
        Some(ts("2026-12-29T10:01:00.000Z"))
    );

    // Ambiguous
    let ambig_snap = ShellCoreSnapshot::ok(
        Some(ts("2026-12-29T09:00:00.000Z")),
        vec![
            LogonAnchor {
                time_utc: ts("2026-12-29T10:00:11.000Z"),
                record_id: 1,
                process_id: 100,
                user_sid: Some(me.to_string()),
                task_name: "AllLogonTasks".to_string(),
            },
            LogonAnchor {
                time_utc: ts("2026-12-29T10:00:15.000Z"),
                record_id: 2,
                process_id: 200,
                user_sid: Some(me.to_string()),
                task_name: "AllLogonTasks".to_string(),
            },
        ],
        vec![],
    );
    let res = resolve_boot_startup_default(&record, next_boot, &ambig_snap, me);
    assert_eq!(res.pre_desktop.state, AttributionState::Ok);
    assert_eq!(res.post_desktop.state, AttributionState::Ambiguous);
    assert_eq!(res.post_desktop.ambiguous_times.len(), 2);

    // OtherUser
    let other_snap = ShellCoreSnapshot::ok(
        Some(ts("2026-12-29T09:00:00.000Z")),
        vec![LogonAnchor {
            time_utc: ts("2026-12-29T10:00:11.000Z"),
            record_id: 1,
            process_id: 100,
            user_sid: Some(other.to_string()),
            task_name: "AllLogonTasks".to_string(),
        }],
        vec![],
    );
    let res = resolve_boot_startup_default(&record, next_boot, &other_snap, me);
    assert_eq!(res.post_desktop.state, AttributionState::OtherUser);
    assert_eq!(
        res.post_desktop.logon_at_utc,
        Some(ts("2026-12-29T10:00:11.000Z"))
    );
}

#[test]
fn attribution_regression_32bit_helper_without_main_process_events() {
    let me = "S-1-5-21-1000";
    let record = sample_boot("2026-12-29T10:00:00.000Z", 10_000, 15_000, 2_000, None);
    let next_boot = ts("2026-12-29T12:00:00.000Z");

    // Unsorted inputs verify internal sorting by (time_utc, record_id).
    let snapshot = ShellCoreSnapshot::ok(
        Some(ts("2026-12-29T09:00:00.000Z")),
        vec![
            // Later sign-in by same user at 10:05:00 caps PID reuse & increments later_logon_count.
            LogonAnchor {
                time_utc: ts("2026-12-29T10:05:00.000Z"),
                record_id: 50,
                process_id: 900,
                user_sid: Some(me.to_string()),
                task_name: "AllLogonTasks".to_string(),
            },
            // Boot logon anchor by 64-bit Explorer PID 500 (writes ZERO Run-key events!).
            LogonAnchor {
                time_utc: ts("2026-12-29T10:00:11.000Z"),
                record_id: 10,
                process_id: 500,
                user_sid: Some(me.to_string()),
                task_name: "AllLogonTasks".to_string(),
            },
        ],
        vec![
            // Finish event falls AFTER grace window (10:00:41) yet before next logon: still paired!
            RunKeyEvent {
                event_id: 9708,
                time_utc: ts("2026-12-29T10:00:45.000Z"),
                record_id: 22,
                process_id: 777,
                user_sid: Some(me.to_string()),
                command: r#""C:\Program Files (x86)\Helper\helper.exe" /tray"#.to_string(),
                key_name: None,
            },
            // 32-bit helper (PID 777 != main Explorer PID 500) starts within [logon, logon + 30s].
            RunKeyEvent {
                event_id: 9707,
                time_utc: ts("2026-12-29T10:00:15.000Z"),
                record_id: 20,
                process_id: 777,
                user_sid: Some(me.to_string()),
                command: r#""C:\Program Files (x86)\Helper\helper.exe" /tray"#.to_string(),
                key_name: None,
            },
            // Event after grace window (10:00:50 > 10:00:11 + 30s) must be excluded.
            RunKeyEvent {
                event_id: 9707,
                time_utc: ts("2026-12-29T10:00:50.000Z"),
                record_id: 30,
                process_id: 777,
                user_sid: Some(me.to_string()),
                command: r#""C:\Late\late.exe""#.to_string(),
                key_name: None,
            },
            // Event from later logon at 10:05:10 must be excluded.
            RunKeyEvent {
                event_id: 9707,
                time_utc: ts("2026-12-29T10:05:10.000Z"),
                record_id: 60,
                process_id: 900,
                user_sid: Some(me.to_string()),
                command: r#""C:\LaterLogon\later.exe""#.to_string(),
                key_name: None,
            },
        ],
    );

    let res = resolve_boot_startup(
        &record,
        next_boot,
        &snapshot,
        me,
        &AttributionConfig {
            slack: Duration::seconds(30),
            grace: Duration::seconds(30),
        },
    );
    assert_eq!(res.post_desktop.state, AttributionState::Ok);
    assert_eq!(res.post_desktop.later_logon_count, 1);
    assert_eq!(res.post_desktop.commands.len(), 1);
    let cmd = &res.post_desktop.commands[0];
    assert_eq!(cmd.process_id, 777);
    assert_eq!(
        cmd.executable_path.as_deref(),
        Some(r"C:\Program Files (x86)\Helper\helper.exe")
    );
    assert_eq!(cmd.after_desktop_ms, 5_000);
    assert_eq!(cmd.launch_duration_ms, Some(30_000));
}

#[test]
fn startup_path_extraction_normalization_and_correlation() {
    assert_eq!(
        extract_executable_path(r#""C:\Program Files\My App\app.exe" --minimized"#),
        Some(r"C:\Program Files\My App\app.exe".to_string())
    );
    assert_eq!(
        extract_executable_path(r"C:\Program Files\No Quotes\tool.exe /silent"),
        Some(r"C:\Program Files\No Quotes\tool.exe".to_string())
    );
    assert_eq!(
        normalize_executable_key(r#"%localappdata%/Discord/Update.exe"#),
        r"%localappdata%\discord\update.exe"
    );
    assert_eq!(executable_basename(r"C:\Tools\MyApp.EXE"), "myapp.exe");

    let items = normalize_startup_items(vec![
        sample_startup_item(
            "run:discord",
            "Discord",
            r#""C:\Users\alice\AppData\Local\Discord\Update.exe" --processStart Discord.exe"#,
            StartupState::Unknown,
            StartupTier::Advanced,
            ControlCapability::Toggleable,
        ),
        sample_startup_item(
            "run:discord",
            "Discord",
            r#""C:\Users\alice\AppData\Local\Discord\Update.exe" --processStart Discord.exe"#,
            StartupState::Enabled,
            StartupTier::Default,
            ControlCapability::Toggleable,
        ),
    ]);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].state, StartupState::Enabled);
    assert_eq!(items[0].tier, StartupTier::Default);

    let mut inventory = StartupInventory {
        scanned_at_utc: ts("2026-12-29T10:10:00.000Z"),
        include_advanced: false,
        sources: vec![StartupSourceResult {
            source_id: "hkcu-run".to_string(),
            source_kind: StartupSourceKind::RegistryRun,
            tier: StartupTier::Default,
            status: CoverageStatus::Complete,
            items: items.clone(),
            error_message: None,
        }],
        items,
    };

    let cmds = vec![boottime_core::AttributedRunCommand {
        command: r#""C:\Users\alice\AppData\Local\Discord\Update.exe" --processStart Discord.exe"#
            .to_string(),
        executable_path: Some(r"C:\Users\alice\AppData\Local\Discord\Update.exe".to_string()),
        process_id: 4242,
        started_utc: ts("2026-12-29T10:00:12.000Z"),
        after_desktop_ms: 2000,
        launch_duration_ms: Some(750),
    }];
    let slowdowns = vec![SlowdownItem {
        boot_start_raw: "2026-12-29T10:00:00.000Z".to_string(),
        event_id: 101,
        kind: SlowdownKind::App,
        placement: SlowdownPlacement::Unknown,
        name: "Update.exe".to_string(),
        friendly_name: Some("Discord".to_string()),
        display_name: "Discord (Update.exe)".to_string(),
        total_ms: 3500,
        degradation_ms: 1200,
    }];

    correlate_startup_inventory(&mut inventory, &cmds, &slowdowns);
    assert_eq!(inventory.items[0].observed_launch_ms, Some(750));
    assert_eq!(inventory.items[0].observed_delay_ms, Some(1200));
    assert_eq!(inventory.sources[0].items[0].observed_launch_ms, Some(750));
    assert_eq!(inventory.sources[0].items[0].observed_delay_ms, Some(1200));
}

#[test]
fn diagnostics_waterfall_ranking_comparison_and_inventory_diff() {
    let b1 = sample_boot(
        "2026-12-28T09:00:00.000Z",
        15_000,
        20_000,
        2_000,
        Some(5_000),
    );
    let b2 = sample_boot(
        "2026-12-28T15:00:00.000Z",
        13_000,
        18_000,
        2_000,
        Some(5_000),
    );
    let b3 = sample_boot(
        "2026-12-29T09:00:00.000Z",
        10_000,
        12_000,
        1_500,
        Some(4_500),
    );
    let b4 = sample_boot(
        "2026-12-29T15:00:00.000Z",
        10_000,
        10_000,
        1_500,
        Some(4_500),
    );

    let waterfall = build_phase_waterfall(&b1);
    assert_eq!(waterfall[0].phase, "firmware_ms");
    assert!(waterfall[0].is_firmware);
    assert_eq!(waterfall.last().expect("last").phase, "total_ms");

    let item_a = sample_startup_item(
        "run:a",
        "AppA",
        r"C:\Apps\AppA.exe",
        StartupState::Enabled,
        StartupTier::Default,
        ControlCapability::Toggleable,
    );
    let item_b = sample_startup_item(
        "run:b",
        "AppB",
        r"C:\Apps\AppB.exe",
        StartupState::Enabled,
        StartupTier::Default,
        ControlCapability::Toggleable,
    );
    let item_b_disabled = sample_startup_item(
        "run:b",
        "AppB",
        r"C:\Apps\AppB.exe",
        StartupState::Disabled,
        StartupTier::Default,
        ControlCapability::Toggleable,
    );
    let item_c = sample_startup_item(
        "run:c",
        "AppC",
        r"C:\Apps\AppC.exe",
        StartupState::Enabled,
        StartupTier::Default,
        ControlCapability::Toggleable,
    );

    let before_inv = StartupInventory {
        scanned_at_utc: ts("2026-12-28T16:00:00.000Z"),
        include_advanced: false,
        sources: vec![],
        items: vec![item_a.clone(), item_b.clone()],
    };
    let after_inv = StartupInventory {
        scanned_at_utc: ts("2026-12-29T16:00:00.000Z"),
        include_advanced: false,
        sources: vec![],
        items: vec![item_b_disabled, item_c],
    };
    let diff = diff_startup_inventories(&before_inv, &after_inv);
    assert_eq!(diff.added.len(), 1);
    assert_eq!(diff.added[0].id, "run:c");
    assert_eq!(diff.removed.len(), 1);
    assert_eq!(diff.removed[0].id, "run:a");
    assert_eq!(diff.disabled.len(), 1);
    assert_eq!(diff.disabled[0].id, "run:b");
    assert!(diff.enabled.is_empty());
    assert_eq!(diff.unchanged_count, 0);

    // 1-vs-1 boot comparison
    let single = compare_boots(
        "Boot 1",
        std::slice::from_ref(&b1),
        "Boot 3",
        std::slice::from_ref(&b3),
        None,
    );
    assert_eq!(single.before_boot_count, 1);
    assert_eq!(single.after_boot_count, 1);
    let total_delta = single
        .phase_deltas
        .iter()
        .find(|d| d.phase == "total_ms")
        .expect("total_ms delta");
    assert_eq!(total_delta.before_ms, Some(35_000));
    assert_eq!(total_delta.after_ms, Some(22_000));
    assert_eq!(total_delta.delta_ms, -13_000);

    // Multi-boot baseline window comparison
    let baseline = ChangeBaseline {
        id: "base-1".to_string(),
        changed_at_utc: ts("2026-12-29T00:00:00.000Z"),
        startup_item_id: "run:b".to_string(),
        startup_item_name: "AppB".to_string(),
        source_kind: StartupSourceKind::RegistryRun,
        previous_state: StartupState::Enabled,
        new_state: StartupState::Disabled,
        note: Some("Disabled heavy updater".to_string()),
    };
    let window = compare_baseline_window(&baseline, &[b1, b2, b3, b4], Some(diff));
    assert_eq!(window.before_boot_count, 2);
    assert_eq!(window.after_boot_count, 2);
    let win_main = window
        .phase_deltas
        .iter()
        .find(|d| d.phase == "main_path_ms")
        .expect("main_path_ms delta");
    assert_eq!(win_main.before_ms, Some(14_000));
    assert_eq!(win_main.after_ms, Some(10_000));
    assert_eq!(win_main.delta_ms, -4_000);
    assert!(window.startup_diff.is_some());

    // Slowdown ranking
    let ranked = rank_slowdowns(
        &[
            SlowdownItem {
                boot_start_raw: "b1".to_string(),
                event_id: 101,
                kind: SlowdownKind::App,
                placement: SlowdownPlacement::Unknown,
                name: "AppA.exe".to_string(),
                friendly_name: Some("AppA".to_string()),
                display_name: "AppA (AppA.exe)".to_string(),
                total_ms: 4000,
                degradation_ms: 2000,
            },
            SlowdownItem {
                boot_start_raw: "b2".to_string(),
                event_id: 101,
                kind: SlowdownKind::App,
                placement: SlowdownPlacement::Unknown,
                name: "AppA.exe".to_string(),
                friendly_name: Some("AppA".to_string()),
                display_name: "AppA (AppA.exe)".to_string(),
                total_ms: 3000,
                degradation_ms: 1000,
            },
            SlowdownItem {
                boot_start_raw: "b1".to_string(),
                event_id: 102,
                kind: SlowdownKind::Driver,
                placement: SlowdownPlacement::BeforeDesktop,
                name: "drv.sys".to_string(),
                friendly_name: None,
                display_name: "drv.sys".to_string(),
                total_ms: 900,
                degradation_ms: 400,
            },
        ],
        2,
        &[item_a],
    );
    assert_eq!(ranked.len(), 2);
    assert_eq!(ranked[0].display_name, "AppA (AppA.exe)");
    assert_eq!(ranked[0].occurrences, 2);
    assert_eq!(ranked[0].total_boots_sampled, 2);
    assert_eq!(ranked[0].avg_degradation_ms, 1500.0);
    assert_eq!(ranked[0].max_degradation_ms, 2000);
    assert_eq!(ranked[0].linked_startup_item_id.as_deref(), Some("run:a"));
}

#[test]
fn privacy_sanitizer_and_command_redaction() {
    let ctx = PrivacyContext {
        user_profile: Some(r"C:\Users\Alice".to_string()),
        local_app_data: Some(r"C:\Users\Alice\AppData\Local".to_string()),
        app_data: Some(r"C:\Users\Alice\AppData\Roaming".to_string()),
    };

    assert_eq!(
        sanitize_path(r"c:\users\alice\appdata\local\Discord\app.exe", &ctx),
        r"%LOCALAPPDATA%\Discord\app.exe"
    );
    assert_eq!(
        sanitize_path(r"C:\Users\Alice\AppData\Roaming\Spotify\Spotify.exe", &ctx),
        r"%APPDATA%\Spotify\Spotify.exe"
    );
    assert_eq!(
        sanitize_path(r"C:\Users\Alice\Documents\startup.ps1", &ctx),
        r"%USERPROFILE%\Documents\startup.ps1"
    );
    // Segment boundary safety: alice2 must NOT match alice profile prefix.
    assert_eq!(
        sanitize_path(r"C:\Users\Alice2\App\run.exe", &ctx),
        r"C:\Users\<user>\App\run.exe"
    );
    assert_eq!(
        sanitize_path(r"C:\Users\Public\Desktop\tool.exe", &ctx),
        r"C:\Users\Public\Desktop\tool.exe"
    );
    assert_eq!(
        sanitize_path(r"\\fileserver01\share\agent\run.exe", &ctx),
        r"\\<host>\share\agent\run.exe"
    );
    assert_eq!(
        sanitize_path(r"\\?\C:\Windows\System32\cmd.exe", &ctx),
        r"\\?\C:\Windows\System32\cmd.exe"
    );
    assert_eq!(
        redact_command_args(
            r#""C:\Users\Alice\AppData\Local\Tool\tool.exe" --token=secret123"#,
            &ctx
        ),
        r"%LOCALAPPDATA%\Tool\tool.exe <args redacted>"
    );
}

#[test]
fn in_memory_host_implements_all_seams_and_serde_roundtrips() {
    let b1 = sample_boot(
        "2026-12-29T10:00:00.000Z",
        10_000,
        15_000,
        2_000,
        Some(4_000),
    );
    let default_item = sample_startup_item(
        "run:1",
        "One",
        r"C:\One.exe",
        StartupState::Enabled,
        StartupTier::Default,
        ControlCapability::Toggleable,
    );
    let adv_item = sample_startup_item(
        "adv:1",
        "PolicyItem",
        r"C:\Policy.exe",
        StartupState::Enabled,
        StartupTier::Advanced,
        ControlCapability::PolicyManaged,
    );
    let inv = StartupInventory {
        scanned_at_utc: ts("2026-12-29T10:15:00.000Z"),
        include_advanced: true,
        sources: vec![
            StartupSourceResult {
                source_id: "default".to_string(),
                source_kind: StartupSourceKind::RegistryRun,
                tier: StartupTier::Default,
                status: CoverageStatus::Complete,
                items: vec![default_item.clone()],
                error_message: None,
            },
            StartupSourceResult {
                source_id: "advanced".to_string(),
                source_kind: StartupSourceKind::AdvancedAutorun,
                tier: StartupTier::Advanced,
                status: CoverageStatus::Complete,
                items: vec![adv_item.clone()],
                error_message: None,
            },
        ],
        items: vec![default_item, adv_item],
    };

    let host = InMemoryHost::new()
        .with_boot_events(BootEventRead::ok(vec![b1.clone()]))
        .with_current_boot(CurrentBootInfo {
            last_boot_utc: ts("2026-12-29T10:00:00.000Z"),
            firmware_ms: Some(4_000),
            current_user_sid: "S-1-5-21-1".to_string(),
        })
        .with_inventory(inv)
        .with_acl_status(AclStatus {
            state: AclState::NotGranted,
            backup_exists: false,
            message: None,
        });

    assert_eq!(host.read_boot_events(5).items.len(), 1);
    assert_eq!(
        host.current_boot_info().expect("current").firmware_ms,
        Some(4_000)
    );

    let scanned_default = host.scan_startup_sources(false).expect("scan default");
    assert_eq!(scanned_default.items.len(), 1);
    let scanned_all = host.scan_startup_sources(true).expect("scan all");
    assert_eq!(scanned_all.items.len(), 2);

    let outcome = host
        .set_startup_item_enabled("run:1", false)
        .expect("toggle allowed");
    assert_eq!(outcome.previous_state, StartupState::Enabled);
    assert_eq!(outcome.new_state, StartupState::Disabled);
    assert!(outcome.verified);
    assert!(host.set_startup_item_enabled("adv:1", false).is_err());
    assert_eq!(host.toggle_calls().len(), 2);

    assert_eq!(
        host.check_acl_status().expect("acl").state,
        AclState::NotGranted
    );
    assert!(host.restore_acl_from_backup().is_err());
    let granted = host.grant_read_only_acl().expect("grant");
    assert_eq!(granted.state, AclState::Granted);
    assert!(granted.backup_exists);
    let restored = host.restore_acl_from_backup().expect("restore");
    assert_eq!(restored.state, AclState::NotGranted);

    // Serde JSON roundtrip
    let json = serde_json::to_string(&b1).expect("serialize");
    let decoded: BootRecord = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(decoded, b1);
}

#[test]
fn notification_payload_covers_deltas_languages_and_slowdowns() {
    let prev_cold = sample_boot(
        "2026-12-28T08:00:00.000Z",
        12_000,
        8_000,
        2_000,
        Some(5_000),
    );
    let mut fast_boot = sample_boot(
        "2026-12-29T08:00:00.000Z",
        10_000,
        6_000,
        1_500,
        Some(4_500),
    );
    fast_boot.boot_type = BootType::Cold;
    let slowdown = SlowdownItem {
        event_id: 101,
        kind: SlowdownKind::App,
        name: "MyApp<Helper>&\"Test\"".to_string(),
        friendly_name: Some("MyApp<Helper>&\"Test\"".to_string()),
        display_name: "MyApp<Helper>&\"Test\"".to_string(),
        total_ms: 4_200,
        degradation_ms: 2_300,
        boot_start_raw: "2026-12-29T08:00:00.000Z".to_string(),
        placement: SlowdownPlacement::Unknown,
    };

    let en_faster = build_boot_notification_payload(
        &fast_boot,
        Some(&prev_cold),
        Some(&slowdown),
        boottime_core::Locale::EnUs,
    );
    assert!(en_faster.title.contains("16.0 s"));
    assert!(en_faster.summary_line.contains("Firmware 4.5 s"));
    assert_eq!(
        en_faster.launch_uri,
        format!("boottime://boot/{}", fast_boot.boot_id)
    );
    let detail = en_faster.detail_line.as_deref().expect("detail line");
    assert!(detail.contains("-4.0 s faster"));
    assert!(detail.contains("Top delay: MyApp<Helper>&\"Test\" (+2.3 s)"));

    let zh_slower = build_boot_notification_payload(
        &prev_cold,
        Some(&fast_boot),
        None,
        boottime_core::Locale::ZhCn,
    );
    assert!(zh_slower.title.contains("开机完成"));
    assert!(zh_slower
        .detail_line
        .as_deref()
        .expect("zh detail")
        .contains("比上次冷启动慢 4.0 秒"));

    let zh_same = build_boot_notification_payload(
        &prev_cold,
        Some(&prev_cold),
        None,
        boottime_core::Locale::ZhCn,
    );
    assert!(zh_same
        .detail_line
        .as_deref()
        .expect("same detail")
        .contains("耗时相同"));

    let en_no_prev =
        build_boot_notification_payload(&fast_boot, None, None, boottime_core::Locale::EnUs);
    assert!(en_no_prev.detail_line.is_none());

    let xml = format_toast_xml(&en_faster);
    assert!(xml.contains("&lt;Helper&gt;&amp;&quot;Test&quot;"));
    assert!(xml.contains(r#"activationType="protocol""#));
    assert!(xml.contains(r#"<audio src="ms-winsoundevent:Notification.Default" />"#));
}

#[test]
fn parse_boottime_launch_uri_validates_routes_and_ids() {
    assert_eq!(
        parse_boottime_launch_uri("boottime://boot/boot_2026-12-29:01"),
        Some(LaunchTarget {
            page: "waterfall".to_string(),
            boot_id: Some("boot_2026-12-29:01".to_string()),
        })
    );
    assert_eq!(
        parse_boottime_launch_uri("BOOTTIME://settings/"),
        Some(LaunchTarget {
            page: "settings".to_string(),
            boot_id: None,
        })
    );
    assert_eq!(
        parse_boottime_launch_uri("boottime://overview"),
        Some(LaunchTarget {
            page: "overview".to_string(),
            boot_id: None,
        })
    );
    assert!(parse_boottime_launch_uri("http://boot/abc").is_none());
    assert!(parse_boottime_launch_uri("boottime://boot/../etc").is_none());
    assert!(parse_boottime_launch_uri("boottime://boot/bad id").is_none());
    assert!(parse_boottime_launch_uri("boottime://unknown").is_none());
    assert!(parse_boottime_launch_uri("boottime://").is_none());
}

#[test]
fn in_memory_host_tracks_app_integration_state() {
    let host = InMemoryHost::new()
        .with_startup_registration(StartupRegistrationState::NotRegistered, None)
        .with_windows_identity(false, None);

    assert_eq!(
        host.query_startup_registration(),
        (StartupRegistrationState::NotRegistered, None)
    );
    assert_eq!(host.query_notification_integration(), (false, None));

    let (state, cmd) = host
        .set_startup_registration(r"C:\Apps\BootTime.exe", true)
        .expect("enable startup");
    assert_eq!(state, StartupRegistrationState::Enabled);
    assert_eq!(
        cmd.as_deref(),
        Some(r#""C:\Apps\BootTime.exe" --post-boot"#)
    );

    let (state, _) = host
        .set_startup_registration(r"C:\Apps\BootTime.exe", false)
        .expect("disable startup");
    assert_eq!(state, StartupRegistrationState::Disabled);

    host.ensure_windows_identity(r"C:\Apps\BootTime.exe", r"C:\Apps\boottime.png")
        .expect("ensure identity");
    assert_eq!(host.query_notification_integration(), (true, Some(true)));

    let boot = sample_boot("2026-12-29T08:00:00.000Z", 9_000, 3_000, 1_000, None);
    let payload = build_boot_notification_payload(&boot, None, None, boottime_core::Locale::EnUs);
    host.send_boot_notification(&payload).expect("send toast");
    assert_eq!(host.sent_notifications(), vec![payload]);

    host.open_windows_settings(WINDOWS_STARTUP_SETTINGS_URI)
        .expect("open startup");
    host.open_windows_settings(WINDOWS_NOTIFICATIONS_SETTINGS_URI)
        .expect("open notifications");
    assert!(host.open_windows_settings("https://example.com").is_err());
    assert_eq!(
        host.opened_settings_uris(),
        vec![
            WINDOWS_STARTUP_SETTINGS_URI.to_string(),
            WINDOWS_NOTIFICATIONS_SETTINGS_URI.to_string(),
        ]
    );

    host.unregister_windows_integration().expect("unregister");
    assert!(host.was_unregistered());
    assert_eq!(
        host.query_startup_registration(),
        (StartupRegistrationState::NotRegistered, None)
    );
    assert!(!host.query_notification_integration().0);
}

#[test]
fn update_semver_release_json_sha256_edition_and_url_allowlist() {
    use boottime_core::{update::*, UpdateHost};
    assert_eq!(normalize_version("  v3.4.0  "), "3.4.0");
    assert_eq!(
        parse_semver("v3.4.0-rc.1+build.7"),
        Some((3, 4, 0, Some("rc.1".to_string())))
    );
    assert!(is_newer_version("3.3.0", "3.4.0"));
    assert!(is_newer_version("3.3.0", "v4.0.0"));
    assert!(is_newer_version("3.4.0-beta.1", "3.4.0"));
    assert!(is_newer_version("3.4.0-beta.2", "3.4.0-beta.10"));
    assert!(!is_newer_version("3.4.0", "3.4.0"));
    assert!(!is_newer_version("3.4.0", "3.3.9"));
    assert!(!is_newer_version("3.4.0", "3.4.0-rc.1"));
    assert!(!is_newer_version("3.4.0", "not-a-version"));

    let raw_json = r###"{
        "tag_name": "v3.5.0",
        "name": "BootTime 3.5.0",
        "body": "## Highlights\r\n- Faster scan\r\n- Better charts",
        "html_url": "https://github.com/uGoSPA/BootTime/releases/tag/v3.5.0",
        "published_at": "2026-12-30T10:00:00Z",
        "prerelease": false,
        "assets": [
            {
                "name": "BootTime_3.5.0_x64-setup.exe",
                "browser_download_url": "https://github.com/uGoSPA/BootTime/releases/download/v3.5.0/BootTime_3.5.0_x64-setup.exe",
                "size": 9000000
            },
            {
                "name": "BootTime_3.5.0_x64-cli.zip",
                "browser_download_url": "https://github.com/uGoSPA/BootTime/releases/download/v3.5.0/BootTime_3.5.0_x64-cli.zip",
                "size": 1800000
            },
            {
                "name": "SHA256SUMS.txt",
                "browser_download_url": "https://github.com/uGoSPA/BootTime/releases/download/v3.5.0/SHA256SUMS.txt",
                "size": 512
            }
        ]
    }"###;
    let rel = parse_github_release_json(raw_json).expect("parse release json");
    assert_eq!(rel.version, "3.5.0");
    assert!(!rel.body.contains('\r'));
    assert_eq!(
        select_update_asset_name("v3.5.0", InstallEdition::FullInstalled, UpdateArch::X64),
        "BootTime_3.5.0_x64-setup.exe"
    );
    assert_eq!(
        select_update_asset_name("3.5.0", InstallEdition::FullPortable, UpdateArch::Arm64),
        "BootTime_3.5.0_arm64-portable.zip"
    );
    assert_eq!(
        select_update_asset_name("3.5.0", InstallEdition::CliOnly, UpdateArch::X64),
        "BootTime_3.5.0_x64-cli.zip"
    );

    let h1 = "a".repeat(64);
    let h2 = "b".repeat(64);
    let sums = format!(
        "# comment\n{h1} *./BootTime_3.5.0_x64-setup.exe\n{h2}  BootTime_3.5.0_x64-cli.zip\n"
    );
    assert_eq!(
        parse_sha256_sums_for_asset(&sums, "BootTime_3.5.0_x64-setup.exe").unwrap(),
        h1
    );
    assert_eq!(
        parse_sha256_sums_for_asset(&sums, "boottime_3.5.0_x64-cli.zip").unwrap(),
        h2
    );
    assert!(parse_sha256_sums_for_asset(&sums, "missing.zip").is_err());
    let conflict = format!("{h1}  app.zip\n{h2}  app.zip\n");
    assert!(parse_sha256_sums_for_asset(&conflict, "app.zip").is_err());

    // Edition detection across all 3 real disk layouts without NTFS collision.
    let tmp = std::env::temp_dir().join(format!(
        "boottime-edition-test-{}-{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    let nsis_dir = tmp.join("nsis");
    let nsis_bin = nsis_dir.join("bin");
    std::fs::create_dir_all(&nsis_bin).unwrap();
    std::fs::write(nsis_dir.join("BootTime.exe"), b"gui").unwrap();
    std::fs::write(nsis_dir.join("uninstall.exe"), b"uninst").unwrap();
    std::fs::write(nsis_bin.join("boottime.exe"), b"cli").unwrap();
    assert_eq!(
        detect_install_edition_from_paths(&nsis_dir.join("BootTime.exe"), true),
        (InstallEdition::FullInstalled, nsis_dir.clone())
    );
    assert_eq!(
        detect_install_edition_from_paths(&nsis_bin.join("boottime.exe"), false),
        (InstallEdition::FullInstalled, nsis_dir.clone())
    );

    let portable_dir = tmp.join("portable");
    let portable_bin = portable_dir.join("bin");
    std::fs::create_dir_all(&portable_bin).unwrap();
    std::fs::write(portable_dir.join("BootTime.exe"), b"gui").unwrap();
    std::fs::write(portable_bin.join("boottime.exe"), b"cli").unwrap();
    assert_eq!(
        detect_install_edition_from_paths(&portable_dir.join("BootTime.exe"), true),
        (InstallEdition::FullPortable, portable_dir.clone())
    );
    assert_eq!(
        detect_install_edition_from_paths(&portable_bin.join("boottime.exe"), false),
        (InstallEdition::FullPortable, portable_dir.clone())
    );

    let cli_dir = tmp.join("cli-only").join("bin");
    std::fs::create_dir_all(&cli_dir).unwrap();
    std::fs::write(cli_dir.join("boottime.exe"), b"cli").unwrap();
    assert_eq!(
        detect_install_edition_from_paths(&cli_dir.join("boottime.exe"), false),
        (InstallEdition::CliOnly, cli_dir.clone())
    );
    assert_eq!(
        resolve_gui_exe_from_cli_path(&cli_dir.join("boottime.exe")),
        None
    );
    let _ = std::fs::remove_dir_all(&tmp);

    // Check evaluation & skip logic.
    let now = ts("2026-12-30T07:00:00Z");
    let notify = evaluate_update_check(
        "3.4.0",
        InstallEdition::FullInstalled,
        UpdateArch::X64,
        Some(rel.clone()),
        None,
        now,
    );
    assert!(notify.update_available);
    assert!(!notify.is_skipped);
    assert!(notify.should_notify);

    let skipped = evaluate_update_check(
        "3.4.0",
        InstallEdition::FullInstalled,
        UpdateArch::X64,
        Some(rel.clone()),
        Some("v3.5.0"),
        now,
    );
    assert!(skipped.update_available);
    assert!(skipped.is_skipped);
    assert!(!skipped.should_notify);

    let req = build_update_apply_request(
        &rel,
        InstallEdition::CliOnly,
        UpdateArch::X64,
        &cli_dir,
        42,
        false,
    )
    .expect("build request");
    assert_eq!(req.asset_name, "BootTime_3.5.0_x64-cli.zip");

    assert!(is_allowed_external_url(
        "https://github.com/uGoSPA/BootTime"
    ));
    assert!(is_allowed_external_url(
        "https://github.com/uGoSPA/BootTime/releases/tag/v3.5.0"
    ));
    assert!(!is_allowed_external_url(
        "https://github.com/uGoSPA/BootTime-evil/releases"
    ));
    assert!(!is_allowed_external_url("https://example.com"));

    let host = InMemoryHost::new().with_latest_release(rel);
    assert_eq!(host.fetch_release(None).unwrap().version, "3.5.0");
    assert!(host.apply_update(&req).unwrap().requires_restart);
    assert_eq!(host.applied_updates().len(), 1);
    assert_eq!(host.fetched_tags(), vec![None]);
    assert!(host
        .open_external_url("https://github.com/uGoSPA/BootTime/issues")
        .is_ok());
    assert!(host.open_external_url("https://evil.example").is_err());
    assert_eq!(host.opened_external_urls().len(), 1);
}

#[test]
fn parse_github_releases_list_filters_drafts_and_prereleases_by_semver() {
    use boottime_core::parse_github_releases_list_json;

    let payload = r#"[
        {"tag_name":"v5.0.0-alpha1","draft":true,"prerelease":true},
        {"tag_name":"v4.0.0-beta1","draft":false,"prerelease":true},
        {"tag_name":"v4.0.0-beta2","draft":false,"prerelease":true},
        {"tag_name":"v3.10.1","draft":false,"prerelease":false},
        {"tag_name":"not-a-semver","draft":false,"prerelease":false}
    ]"#;

    let stable = parse_github_releases_list_json(payload, false).unwrap();
    assert_eq!(stable.version, "3.10.1");
    assert!(!stable.prerelease);

    let with_pre = parse_github_releases_list_json(payload, true).unwrap();
    assert_eq!(with_pre.version, "4.0.0-beta2");
    assert!(with_pre.prerelease);

    let with_ga = r#"[
        {"tag_name":"v4.0.0-beta2","draft":false,"prerelease":true},
        {"tag_name":"v4.0.0","draft":false,"prerelease":false},
        {"tag_name":"v3.10.1","draft":false,"prerelease":false}
    ]"#;
    let ga = parse_github_releases_list_json(with_ga, true).unwrap();
    assert_eq!(ga.version, "4.0.0");
    assert!(!ga.prerelease);

    let draft_only = r#"[{"tag_name":"v4.0.0-beta9","draft":true,"prerelease":true}]"#;
    assert!(matches!(
        parse_github_releases_list_json(draft_only, true),
        Err(boottime_core::CoreError::NotFound(_))
    ));
}

#[test]
fn sha256_nist_vectors_and_file_helper() {
    use boottime_core::{sha256_bytes, sha256_file};

    assert_eq!(
        sha256_bytes(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_bytes(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_bytes(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    let million_a = vec![b'a'; 1_000_000];
    assert_eq!(
        sha256_bytes(&million_a),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );

    let tmp_path = std::env::temp_dir().join(format!(
        "boottime-sha256-test-{}-{}.bin",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    std::fs::write(&tmp_path, b"abc").unwrap();
    let file_hash = sha256_file(&tmp_path).expect("sha256_file");
    let _ = std::fs::remove_file(&tmp_path);
    assert_eq!(
        file_hash,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn select_localized_release_notes_filters_languages_and_meta() {
    use boottime_core::{extract_localized_release_notes, select_localized_release_notes, Locale};

    let v350 = "\
## Highlights\n\
- Added 8 palettes.\n\
\n\
## 中文说明\n\
- 新增 8 套主题色系。\n\
\n\
## Assets\n\
- BootTime_3.5.0_x64-setup.exe\n\
\n\
**Full Changelog**: https://github.com/uGoSPA/BootTime/compare/v3.4.1...v3.5.0";
    assert_eq!(
        select_localized_release_notes(v350, Locale::EnUs),
        "- Added 8 palettes."
    );
    assert_eq!(
        select_localized_release_notes(v350, Locale::ZhCn),
        "- 新增 8 套主题色系。"
    );

    let notes_map = extract_localized_release_notes(v350);
    assert_eq!(
        notes_map.get("en-US").map(String::as_str),
        Some("- Added 8 palettes.")
    );
    assert_eq!(
        notes_map.get("zh-CN").map(String::as_str),
        Some("- 新增 8 套主题色系。")
    );

    let v341 = "\
## Highlights\n\
- Added refresh timestamp.\n\
\n\
## 更新说明（中文）\n\
- 新增刷新时间小字。\n\
\n\
## Verification\n\
- All 7 assets checksummed.";
    assert_eq!(
        select_localized_release_notes(v341, Locale::EnUs),
        "- Added refresh timestamp."
    );
    assert_eq!(
        select_localized_release_notes(v341, Locale::ZhCn),
        "- 新增刷新时间小字。"
    );

    // English-only release falls back cleanly to English in ZH mode while stripping Verification.
    let v340 = "\
## Highlights\n\
- Added Software Updates.\n\
\n\
## Verification & Checksums\n\
- SHA256SUMS.txt included.";
    assert_eq!(
        select_localized_release_notes(v340, Locale::ZhCn),
        "- Added Software Updates."
    );
    assert_eq!(
        select_localized_release_notes(v340, Locale::EnUs),
        "- Added Software Updates."
    );

    // Level-3 headings preserved when no level 1-2 headings exist.
    let v320 = "\
### Changed\n\
- Streamlined footer.\n\
\n\
### Added\n\
- Added About page.\n\
\n\
### Fixed\n\
- Fixed spacing.";
    assert_eq!(
        select_localized_release_notes(v320, Locale::EnUs),
        "### Changed\n- Streamlined footer.\n\n### Added\n- Added About page.\n\n### Fixed\n- Fixed spacing."
    );

    // Plain bullets & empty input.
    assert_eq!(
        select_localized_release_notes("- Simple bullet", Locale::ZhCn),
        "- Simple bullet"
    );
    assert_eq!(
        select_localized_release_notes("   \r\n  ", Locale::EnUs),
        ""
    );
}

#[test]
fn locale_catalog_parsing_fallback_and_release_notes_map() {
    use boottime_core::{parse_github_release_json, Locale, TextDirection, SUPPORTED_LOCALES};

    assert_eq!(SUPPORTED_LOCALES.len(), 2);
    assert_eq!(Locale::parse("en"), Some(Locale::EnUs));
    assert_eq!(Locale::parse("en-US"), Some(Locale::EnUs));
    assert_eq!(Locale::parse("en_GB.UTF-8"), Some(Locale::EnUs));
    assert_eq!(Locale::parse("zh"), Some(Locale::ZhCn));
    assert_eq!(Locale::parse("zh-CN"), Some(Locale::ZhCn));
    assert_eq!(Locale::parse("zh_CN.UTF-8"), Some(Locale::ZhCn));
    assert_eq!(Locale::parse("C.UTF-8"), None);
    assert_eq!(Locale::parse("POSIX"), None);
    assert_eq!(Locale::parse("fr-FR"), None);
    assert_eq!(Locale::from_tag_or_default("fr-FR"), Locale::EnUs);

    assert_eq!("zh-CN".parse::<Locale>().unwrap(), Locale::ZhCn);
    assert!("fr-FR".parse::<Locale>().is_err());
    assert_eq!(Locale::EnUs.to_string(), "en-US");
    assert_eq!(Locale::ZhCn.to_string(), "zh-CN");
    assert_eq!(Locale::EnUs.direction(), TextDirection::Ltr);
    assert_eq!(Locale::ZhCn.fallback_chain(), &[Locale::ZhCn, Locale::EnUs]);
    assert_eq!(Locale::EnUs.format_seconds(12_340), "12.3 s");
    assert_eq!(Locale::ZhCn.format_seconds(12_340), "12.3 秒");

    // Env detection skips C/POSIX and respects LC_ALL > LC_MESSAGES > LANG precedence.
    let detected = Locale::detect_from_env_vars(|k| match k {
        "LC_ALL" => Some("C.UTF-8".to_string()),
        "LANG" => Some("zh_CN.UTF-8".to_string()),
        _ => None,
    });
    assert_eq!(detected, Locale::ZhCn);

    let fallback_env = Locale::detect_from_env_vars(|k| match k {
        "LC_ALL" => Some("de_DE.UTF-8".to_string()),
        "LANG" => Some("zh_CN.UTF-8".to_string()),
        _ => None,
    });
    assert_eq!(fallback_env, Locale::EnUs);

    // parse_github_release_json pre-populates localized_notes for all supported locales.
    let raw = r###"{
        "tag_name": "v3.9.0",
        "body": "## Highlights\n- Unified locale\n\n## 中文说明\n- 统一语言目录\n\n## Assets\n- sha",
        "assets": []
    }"###;
    let rel = parse_github_release_json(raw).expect("parse release");
    assert_eq!(
        rel.localized_notes.get("en-US").map(String::as_str),
        Some("- Unified locale")
    );
    assert_eq!(
        rel.localized_notes.get("zh-CN").map(String::as_str),
        Some("- 统一语言目录")
    );
    assert_eq!(rel.localized_notes_for(Locale::ZhCn), "- 统一语言目录");
    assert_eq!(rel.localized_notes_for(Locale::EnUs), "- Unified locale");
}

#[test]
fn correlate_kernel_boot_event_27_sets_cold_fast_hibernate_and_ignores_stale() {
    use boottime_core::{apply_kernel_boot_types, parse_kernel_boot_type_event};

    let make_event_100 = |start: &str, recorded: &str, boot_type_tag: &str| {
        format!(
            r#"<Event>
                <System>
                    <EventID>100</EventID>
                    <TimeCreated SystemTime="{recorded}"/>
                </System>
                <EventData>
                    <Data Name="BootStartTime">{start}</Data>
                    {boot_type_tag}
                    <Data Name="MainPathBootTime">15000</Data>
                    <Data Name="BootPostBootTime">20000</Data>
                    <Data Name="BootTime">35000</Data>
                </EventData>
            </Event>"#
        )
    };
    let make_event_27 = |time: &str, boot_type: &str| {
        format!(
            r#"<Event>
                <System>
                    <Provider Name="Microsoft-Windows-Kernel-Boot"/>
                    <EventID>27</EventID>
                    <TimeCreated SystemTime="{time}"/>
                </System>
                <EventData>
                    <Data Name="BootType">{boot_type}</Data>
                </EventData>
            </Event>"#
        )
    };

    let mut records = vec![
        parse_boot_event_100(
            &make_event_100("2026-12-31T10:00:00.000Z", "2026-12-31T10:01:00.000Z", ""),
            None,
            None,
        )
        .unwrap(),
        parse_boot_event_100(
            &make_event_100("2026-12-31T11:00:00.000Z", "2026-12-31T11:01:00.000Z", ""),
            None,
            None,
        )
        .unwrap(),
        parse_boot_event_100(
            &make_event_100("2026-12-31T12:00:00.000Z", "2026-12-31T12:01:00.000Z", ""),
            None,
            None,
        )
        .unwrap(),
        parse_boot_event_100(
            &make_event_100("2026-12-31T13:00:00.000Z", "2026-12-31T13:01:00.000Z", ""),
            None,
            None,
        )
        .unwrap(),
        parse_boot_event_100(
            &make_event_100(
                "2026-12-31T14:00:00.000Z",
                "2026-12-31T14:01:00.000Z",
                r#"<Data Name="BootType">0</Data>"#,
            ),
            None,
            None,
        )
        .unwrap(),
    ];

    let kernel_events = vec![
        parse_kernel_boot_type_event(&make_event_27("2026-12-31T10:00:04.000Z", "0x0")).unwrap(),
        parse_kernel_boot_type_event(&make_event_27("2026-12-31T11:00:02.000Z", "1")).unwrap(),
        parse_kernel_boot_type_event(&make_event_27("2026-12-31T12:00:03.000Z", "2")).unwrap(),
        // Too far away (> 120s) for 13:00 boot.
        parse_kernel_boot_type_event(&make_event_27("2026-12-31T13:05:00.000Z", "0")).unwrap(),
        // Would conflict with already-known Cold on 14:00 boot; must not overwrite.
        parse_kernel_boot_type_event(&make_event_27("2026-12-31T14:00:01.000Z", "1")).unwrap(),
    ];

    apply_kernel_boot_types(&mut records, &kernel_events);

    assert_eq!(records[0].boot_type, BootType::Cold);
    assert_eq!(records[1].boot_type, BootType::FastStartup);
    assert_eq!(records[2].boot_type, BootType::Hibernate);
    assert_eq!(records[3].boot_type, BootType::Unknown);
    assert_eq!(records[4].boot_type, BootType::Cold);
}

#[test]
fn synthesize_resume_records_handles_fast_startup_hibernate_sleep_and_dedup() {
    use boottime_core::{
        parse_kernel_boot_firmware_event, parse_kernel_boot_type_event,
        parse_power_troubleshooter_event, parse_standby_resume_event_300,
        synthesize_resume_boot_records,
    };

    // Cold boot at 17:07:36Z whose Event 100 was written at 17:08:50Z (within 60s of Hibernate #1!)
    let cold_100 = parse_boot_event_100(
        r#"<Event>
            <System><EventID>100</EventID><TimeCreated SystemTime="2026-12-31T17:08:50.000Z"/></System>
            <EventData>
                <Data Name="BootStartTime">2026-12-31T17:07:36.715Z</Data>
                <Data Name="BootType">0</Data>
                <Data Name="MainPathBootTime">22000</Data>
                <Data Name="BootPostBootTime">18000</Data>
                <Data Name="BootTime">40000</Data>
            </EventData>
        </Event>"#,
        None,
        Some(2880),
    )
    .unwrap();

    // Real Win11 26H2 Power-Troubleshooter Event 1 samples:
    // 1. Fast Startup (TargetState=6, EffectiveState=5)
    // 2. Hibernate #1 right after Cold Boot (TargetState=5, EffectiveState=5)
    // 3. Normal S0ix/S3 Sleep wake (TargetState=4, EffectiveState=4) -> MUST be excluded!
    let pt_fast = parse_power_troubleshooter_event(
        r#"<Event>
            <System>
                <Provider Name="Microsoft-Windows-Power-Troubleshooter"/>
                <EventID>1</EventID>
                <TimeCreated SystemTime="2026-12-31T17:20:34.167Z"/>
            </System>
            <EventData>
                <Data Name="SleepTime">2026-12-31T17:20:00.000Z</Data>
                <Data Name="WakeTime">2026-12-31T17:20:33.148Z</Data>
                <Data Name="WakeDuration">2648</Data>
                <Data Name="BiosInitDuration">2878</Data>
                <Data Name="HiberReadDuration">1465</Data>
                <Data Name="DriverInitDuration">1352</Data>
                <Data Name="TargetState">6</Data>
                <Data Name="EffectiveState">5</Data>
            </EventData>
        </Event>"#,
    )
    .unwrap();
    let pt_hib = parse_power_troubleshooter_event(
        r#"<Event>
            <System>
                <Provider Name="Microsoft-Windows-Power-Troubleshooter"/>
                <EventID>1</EventID>
                <TimeCreated SystemTime="2026-12-31T17:09:51.404Z"/>
            </System>
            <EventData>
                <Data Name="WakeTime">2026-12-31T17:09:49.500Z</Data>
                <Data Name="WakeDuration">2873</Data>
                <Data Name="BiosInitDuration">0</Data>
                <Data Name="HiberReadDuration">2997</Data>
                <Data Name="DriverInitDuration">1378</Data>
                <Data Name="TargetState">5</Data>
                <Data Name="EffectiveState">5</Data>
            </EventData>
        </Event>"#,
    )
    .unwrap();
    let pt_sleep = parse_power_troubleshooter_event(
        r#"<Event>
            <System>
                <Provider Name="Microsoft-Windows-Power-Troubleshooter"/>
                <EventID>1</EventID>
                <TimeCreated SystemTime="2026-12-31T17:30:05.000Z"/>
            </System>
            <EventData>
                <Data Name="WakeTime">2026-12-31T17:30:04.000Z</Data>
                <Data Name="WakeDuration">450</Data>
                <Data Name="BiosInitDuration">0</Data>
                <Data Name="HiberReadDuration">0</Data>
                <Data Name="DriverInitDuration">200</Data>
                <Data Name="TargetState">4</Data>
                <Data Name="EffectiveState">4</Data>
            </EventData>
        </Event>"#,
    )
    .unwrap();

    let kb27_fast = parse_kernel_boot_type_event(
        r#"<Event>
            <System><EventID>27</EventID><TimeCreated SystemTime="2026-12-31T17:20:31.853Z"/></System>
            <EventData><Data Name="BootType">0x1</Data></EventData>
        </Event>"#,
    )
    .unwrap();
    let kb27_hib = parse_kernel_boot_type_event(
        r#"<Event>
            <System><EventID>27</EventID><TimeCreated SystemTime="2026-12-31T17:09:48.879Z"/></System>
            <EventData><Data Name="BootType">0x2</Data></EventData>
        </Event>"#,
    )
    .unwrap();
    // Standalone KB27 Hibernate with Event 300 only (no Power-Troubleshooter Event 1)
    let kb27_e300_only = parse_kernel_boot_type_event(
        r#"<Event>
            <System><EventID>27</EventID><TimeCreated SystemTime="2026-12-31T18:00:02.000Z"/></System>
            <EventData><Data Name="BootType">2</Data></EventData>
        </Event>"#,
    )
    .unwrap();
    let kb30_hib = parse_kernel_boot_firmware_event(
        r#"<Event>
            <System><EventID>30</EventID><TimeCreated SystemTime="2026-12-31T17:09:49.000Z"/></System>
            <EventData><Data Name="StartOSImageStart">2886</Data></EventData>
        </Event>"#,
    )
    .unwrap();
    let e300_hib = parse_standby_resume_event_300(
        r#"<Event>
            <System><EventID>300</EventID><TimeCreated SystemTime="2026-12-31T18:00:12.000Z"/></System>
            <EventData>
                <Data Name="ResumeStartTime">2026-12-31T18:00:00.000Z</Data>
                <Data Name="StandbyResumeTotal">5200</Data>
                <Data Name="StandbyResumeHibernateRead">2100</Data>
                <Data Name="StandbyResumeDevicesInit">900</Data>
                <Data Name="ResumeIsDegradation">true</Data>
            </EventData>
        </Event>"#,
    )
    .unwrap();

    let synthesized = synthesize_resume_boot_records(
        &[cold_100],
        &[kb27_fast, kb27_hib, kb27_e300_only],
        &[pt_fast, pt_hib, pt_sleep],
        &[kb30_hib],
        &[e300_hib],
    );

    // Normal sleep wake MUST be excluded; all 3 real resumes preserved (incl. Hibernate #1 right after Cold Boot).
    assert_eq!(synthesized.len(), 3);

    let fast = synthesized
        .iter()
        .find(|r| r.boot_type == BootType::FastStartup)
        .expect("fast startup record");
    assert_eq!(fast.firmware_ms, Some(2878));
    assert_eq!(fast.phases.hiber_read_ms, Some(1465));
    assert_eq!(fast.phases.driver_init_ms, Some(1352));
    assert_eq!(fast.phases.total_ms, 1465 + 2648);
    assert_eq!(fast.phases.main_path_ms, 1465 + 2648);

    // Waterfall for resume record omits Cold-Boot-only null phases and includes hiber_read_ms.
    let wf = build_phase_waterfall(fast);
    let wf_phases: Vec<&str> = wf.iter().map(|e| e.phase.as_str()).collect();
    assert_eq!(
        wf_phases,
        vec![
            "firmware_ms",
            "hiber_read_ms",
            "driver_init_ms",
            "main_path_ms",
            "total_ms"
        ]
    );

    // Hibernate #1 picks up KB30 firmware time when PT BiosInitDuration is 0.
    let hib1 = synthesized
        .iter()
        .find(|r| r.boot_type == BootType::Hibernate && r.phases.hiber_read_ms == Some(2997))
        .expect("hibernate #1");
    assert_eq!(hib1.firmware_ms, Some(2886));
    assert_eq!(hib1.phases.total_ms, 2997 + 2873);

    // Event 300-only Hibernate fallback works when paired with KB27.
    let hib_e300 = synthesized
        .iter()
        .find(|r| r.boot_type == BootType::Hibernate && r.phases.hiber_read_ms == Some(2100))
        .expect("event 300 hibernate");
    assert_eq!(hib_e300.phases.devices_init_ms, Some(900));
    assert_eq!(hib_e300.phases.total_ms, 5200);
    assert!(hib_e300.is_degraded);

    // Notification payloads tailor copy for Fast Startup and Hibernate in EN and ZH.
    let fast_zh = build_boot_notification_payload(fast, None, None, boottime_core::Locale::ZhCn);
    assert!(fast_zh.title.contains("快速启动"));
    assert!(fast_zh.summary_line.contains("休眠读取"));
    let hib_en = build_boot_notification_payload(hib1, None, None, boottime_core::Locale::EnUs);
    assert!(hib_en.title.contains("Hibernate resume"));
    assert!(hib_en.summary_line.contains("Hiber read"));

    // compare_boots includes hiber_read_ms when comparing resume records.
    let cmp = compare_boots(
        "Fast",
        std::slice::from_ref(fast),
        "Hib",
        std::slice::from_ref(hib1),
        None,
    );
    let hiber_delta = cmp
        .phase_deltas
        .iter()
        .find(|d| d.phase == "hiber_read_ms")
        .expect("hiber_read_ms delta");
    assert_eq!(hiber_delta.before_ms, Some(1465));
    assert_eq!(hiber_delta.after_ms, Some(2997));
    assert_eq!(hiber_delta.delta_ms, 1532);
}

#[test]
fn parse_event_100_degradation_details_and_legacy_compat() {
    // Real Windows Event 100 degraded payload (step degradation with +20.05s delta).
    let step_xml = r#"<Event>
        <System>
            <EventID>100</EventID>
            <TimeCreated SystemTime="2026-12-24T00:49:35.9022209Z"/>
        </System>
        <EventData>
            <Data Name="BootStartTime">2026-12-24T00:47:32.7138439Z</Data>
            <Data Name="BootTime">72787</Data>
            <Data Name="MainPathBootTime">29987</Data>
            <Data Name="BootPostBootTime">42800</Data>
            <Data Name="BootIsDegradation">true</Data>
            <Data Name="BootIsStepDegradation">true</Data>
            <Data Name="BootIsGradualDegradation">false</Data>
            <Data Name="BootDegradationDelta">20051</Data>
            <Data Name="BootIsRootCauseIdentified">true</Data>
            <Data Name="BootNumStartupApps">6</Data>
        </EventData>
    </Event>"#;

    let step_boot = parse_boot_event_100(step_xml, None, None).expect("step degraded boot");
    assert!(step_boot.is_degraded);
    assert_eq!(
        step_boot.degradation,
        Some(BootDegradationInfo {
            delta_ms: Some(20_051),
            is_step: true,
            is_gradual: false,
            root_cause_identified: true,
        })
    );

    // Gradual degradation without root cause identified.
    let gradual_xml = r#"<Event>
        <System>
            <EventID>100</EventID>
            <TimeCreated SystemTime="2026-12-25T00:49:35.000Z"/>
        </System>
        <EventData>
            <Data Name="BootStartTime">2026-12-25T00:47:32.000Z</Data>
            <Data Name="BootTime">65000</Data>
            <Data Name="MainPathBootTime">28000</Data>
            <Data Name="BootPostBootTime">37000</Data>
            <Data Name="BootIsDegradation">true</Data>
            <Data Name="BootIsStepDegradation">false</Data>
            <Data Name="BootIsGradualDegradation">true</Data>
            <Data Name="BootDegradationDelta">8500</Data>
            <Data Name="BootIsRootCauseIdentified">false</Data>
        </EventData>
    </Event>"#;
    let gradual_boot =
        parse_boot_event_100(gradual_xml, None, None).expect("gradual degraded boot");
    assert!(gradual_boot.is_degraded);
    assert_eq!(
        gradual_boot.degradation,
        Some(BootDegradationInfo {
            delta_ms: Some(8_500),
            is_step: false,
            is_gradual: true,
            root_cause_identified: false,
        })
    );

    // Degraded flag set with delta=0 and no sub-flags produces degradation=None (UI shows fallback).
    let minimal_xml = r#"<Event>
        <System>
            <EventID>100</EventID>
            <TimeCreated SystemTime="2026-12-26T00:49:35.000Z"/>
        </System>
        <EventData>
            <Data Name="BootStartTime">2026-12-26T00:47:32.000Z</Data>
            <Data Name="BootTime">60000</Data>
            <Data Name="MainPathBootTime">25000</Data>
            <Data Name="BootPostBootTime">35000</Data>
            <Data Name="BootIsDegradation">true</Data>
            <Data Name="BootDegradationDelta">0</Data>
        </EventData>
    </Event>"#;
    let minimal_boot = parse_boot_event_100(minimal_xml, None, None).expect("minimal degraded");
    assert!(minimal_boot.is_degraded);
    assert_eq!(minimal_boot.degradation, None);

    // Non-degraded boot omits degradation even if stray delta is present.
    let healthy_xml = r#"<Event>
        <System>
            <EventID>100</EventID>
            <TimeCreated SystemTime="2026-12-27T00:49:35.000Z"/>
        </System>
        <EventData>
            <Data Name="BootStartTime">2026-12-27T00:47:32.000Z</Data>
            <Data Name="BootTime">48000</Data>
            <Data Name="MainPathBootTime">24000</Data>
            <Data Name="BootPostBootTime">24000</Data>
            <Data Name="BootIsDegradation">false</Data>
            <Data Name="BootDegradationDelta">0</Data>
        </EventData>
    </Event>"#;
    let healthy_boot = parse_boot_event_100(healthy_xml, None, None).expect("healthy boot");
    assert!(!healthy_boot.is_degraded);
    assert_eq!(healthy_boot.degradation, None);

    // Legacy JSON without the `degradation` field deserializes cleanly with `None`.
    let mut legacy_val = serde_json::to_value(&step_boot).expect("serialize");
    legacy_val.as_object_mut().unwrap().remove("degradation");
    let decoded: BootRecord = serde_json::from_value(legacy_val).expect("legacy deserialize");
    assert!(decoded.is_degraded);
    assert_eq!(decoded.degradation, None);

    // Zero delta alone does not count as populated details.
    let zero_only = BootDegradationInfo {
        delta_ms: Some(0),
        is_step: false,
        is_gradual: false,
        root_cause_identified: false,
    };
    assert!(!zero_only.has_details());

    // Negative or malformed BootDegradationDelta must not drop the entire Event 100 record.
    let negative_delta_xml = r#"<Event>
        <System>
            <EventID>100</EventID>
            <TimeCreated SystemTime="2026-12-28T00:49:35.000Z"/>
        </System>
        <EventData>
            <Data Name="BootStartTime">2026-12-28T00:47:32.000Z</Data>
            <Data Name="BootTime">61000</Data>
            <Data Name="MainPathBootTime">26000</Data>
            <Data Name="BootPostBootTime">35000</Data>
            <Data Name="BootIsDegradation">true</Data>
            <Data Name="BootIsStepDegradation">true</Data>
            <Data Name="BootDegradationDelta">-1</Data>
        </EventData>
    </Event>"#;
    let neg_boot =
        parse_boot_event_100(negative_delta_xml, None, None).expect("negative delta tolerated");
    assert!(neg_boot.is_degraded);
    assert_eq!(
        neg_boot.degradation,
        Some(BootDegradationInfo {
            delta_ms: None,
            is_step: true,
            is_gradual: false,
            root_cause_identified: false,
        })
    );

    // Event 300 falls through zero/negative primary delta fields to secondary positive delta fields.
    let e300_xml = r#"<Event>
        <System>
            <EventID>300</EventID>
            <TimeCreated SystemTime="2026-12-28T02:00:00.000Z"/>
        </System>
        <EventData>
            <Data Name="ResumeTime">5500</Data>
            <Data Name="ResumeIsDegradation">true</Data>
            <Data Name="ResumeDegradationDelta">0</Data>
            <Data Name="StandbyDegradationDelta">-5</Data>
            <Data Name="DegradationDelta">4200</Data>
            <Data Name="ResumeIsGradualDegradation">true</Data>
        </EventData>
    </Event>"#;
    let e300 = boottime_core::parse_standby_resume_event_300(e300_xml)
        .expect("event 300 degradation fallback");
    assert!(e300.is_degraded);
    assert_eq!(
        e300.degradation,
        Some(BootDegradationInfo {
            delta_ms: Some(4_200),
            is_step: false,
            is_gradual: true,
            root_cause_identified: false,
        })
    );
}

#[test]
fn parses_win11_event_100_v2_winlogon_and_omits_absent_shell_startup() {
    // Real Windows 11 Event 100 v2 omits BootWinlogonInitTime & BootShellStartupTime and
    // instead emits BootUserProfileProcessingTime / BootMachineProfileProcessingTime /
    // OtherLogonInitActivityDuration plus WinLogonStartTimeMS.
    let win11_xml = r#"<Event>
        <System>
            <EventID>100</EventID>
            <TimeCreated SystemTime="2026-12-30T14:09:00.000Z"/>
        </System>
        <EventData>
            <Data Name="BootStartTime">2026-12-30T14:06:55.713Z</Data>
            <Data Name="BootType">0</Data>
            <Data Name="BootTime">64773</Data>
            <Data Name="MainPathBootTime">28829</Data>
            <Data Name="BootPostBootTime">35944</Data>
            <Data Name="BootKernelInitTime">49</Data>
            <Data Name="BootDriverInitTime">7097</Data>
            <Data Name="BootDevicesInitTime">2208</Data>
            <Data Name="BootPrefetchInitTime">0</Data>
            <Data Name="BootSmssInitTime">14186</Data>
            <Data Name="WinLogonStartTimeMS">24026</Data>
            <Data Name="BootUserProfileProcessingTime">420</Data>
            <Data Name="BootMachineProfileProcessingTime">39</Data>
            <Data Name="OtherLogonInitActivityDuration">628</Data>
            <Data Name="BootExplorerInitTime">3715</Data>
            <Data Name="UserLogonWaitDuration">2164</Data>
            <Data Name="BootNumStartupApps">9</Data>
        </EventData>
    </Event>"#;

    let boot = parse_boot_event_100(win11_xml, None, Some(2815)).expect("win11 event 100");
    assert_eq!(boot.phases.smss_init_ms, Some(14_186));
    assert_eq!(boot.phases.winlogon_init_ms, Some(420 + 39 + 628));
    assert_eq!(boot.phases.explorer_init_ms, Some(3_715));
    assert_eq!(boot.phases.shell_startup_ms, None);

    let waterfall = build_phase_waterfall(&boot);
    assert!(waterfall
        .iter()
        .any(|e| e.phase == "winlogon_init_ms" && e.duration_ms == Some(1_087)));
    assert!(!waterfall.iter().any(|e| e.phase == "shell_startup_ms"));

    // Residual fallback when profile fields are absent but WinLogonStartTimeMS is present.
    let residual_xml = r#"<Event>
        <System>
            <EventID>100</EventID>
            <TimeCreated SystemTime="2026-12-30T15:09:00.000Z"/>
        </System>
        <EventData>
            <Data Name="BootStartTime">2026-12-30T15:06:55.000Z</Data>
            <Data Name="MainPathBootTime">28000</Data>
            <Data Name="BootPostBootTime">10000</Data>
            <Data Name="WinLogonStartTimeMS">23000</Data>
            <Data Name="BootExplorerInitTime">3500</Data>
        </EventData>
    </Event>"#;
    let residual_boot = parse_boot_event_100(residual_xml, None, None).expect("residual event 100");
    assert_eq!(residual_boot.phases.winlogon_init_ms, Some(1_500));

    // A/B Compare also omits shell_startup_ms when neither side reports it.
    let cmp = compare_boots("Before", &[boot], "After", &[residual_boot], None);
    assert!(!cmp
        .phase_deltas
        .iter()
        .any(|d| d.phase == "shell_startup_ms"));
}

#[test]
fn correlates_startup_inventory_across_multiple_boots_without_losing_basename_match() {
    let mut inv = StartupInventory {
        scanned_at_utc: ts("2026-12-30T15:00:00.000Z"),
        include_advanced: true,
        sources: Vec::new(),
        items: vec![
            sample_startup_item(
                "run:sec",
                "SecurityHealth",
                r"C:\Windows\System32\SecurityHealthSystray.exe",
                StartupState::Enabled,
                StartupTier::Default,
                ControlCapability::Toggleable,
            ),
            sample_startup_item(
                "task:cliprenew",
                "ClipRenew",
                r"C:\Windows\System32\ClipRenew.exe",
                StartupState::Enabled,
                StartupTier::Advanced,
                ControlCapability::ElevationRequired,
            ),
        ],
    };

    // Commands ordered newest-first across 2 boots:
    // Boot 1 has an incomplete launch (None) with a slightly different env-style path;
    // Boot 2 has the paired 9707+9708 launch duration (420 ms) for the same executable.
    let commands = vec![
        boottime_core::AttributedRunCommand {
            command: r"%WINDIR%\System32\SecurityHealthSystray.exe".to_string(),
            executable_path: Some(r"%WINDIR%\System32\SecurityHealthSystray.exe".to_string()),
            process_id: 4001,
            started_utc: ts("2026-12-30T14:07:20.000Z"),
            after_desktop_ms: 1_000,
            launch_duration_ms: None,
        },
        boottime_core::AttributedRunCommand {
            command: r"%WINDIR%\System32\SecurityHealthSystray.exe".to_string(),
            executable_path: Some(r"%WINDIR%\System32\SecurityHealthSystray.exe".to_string()),
            process_id: 3900,
            started_utc: ts("2026-12-29T16:14:30.000Z"),
            after_desktop_ms: 900,
            launch_duration_ms: Some(420),
        },
    ];

    // Slowdowns aggregated across recent boots (ClipRenew appeared on an earlier boot).
    let slowdowns = vec![
        SlowdownItem {
            boot_start_raw: "2026-12-28T19:57:58.712Z".to_string(),
            event_id: 101,
            kind: SlowdownKind::App,
            placement: SlowdownPlacement::Unknown,
            name: "ClipRenew.exe".to_string(),
            friendly_name: Some("Acquire License From Store".to_string()),
            display_name: "Acquire License From Store (ClipRenew.exe)".to_string(),
            total_ms: 25_400,
            degradation_ms: 20_400,
        },
        SlowdownItem {
            boot_start_raw: "2026-12-26T12:00:00.000Z".to_string(),
            event_id: 101,
            kind: SlowdownKind::App,
            placement: SlowdownPlacement::Unknown,
            name: "ClipRenew.exe".to_string(),
            friendly_name: Some("Acquire License From Store".to_string()),
            display_name: "Acquire License From Store (ClipRenew.exe)".to_string(),
            total_ms: 15_000,
            degradation_ms: 9_000,
        },
    ];

    correlate_startup_inventory(&mut inv, &commands, &slowdowns);

    let sec = inv.items.iter().find(|i| i.id == "run:sec").unwrap();
    assert_eq!(sec.observed_launch_ms, Some(420));

    let clip = inv.items.iter().find(|i| i.id == "task:cliprenew").unwrap();
    assert_eq!(clip.observed_delay_ms, Some(20_400));
}
