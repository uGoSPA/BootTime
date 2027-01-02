use std::io::Cursor;

use boottime_app::BootTimeApp;
use boottime_cli::cli::Cli;
use boottime_cli::i18n::Lang;
use boottime_cli::mcp::{run_mcp_server, READ_ONLY_TOOLS};
use boottime_cli::render::{display_width, render_table, Align};
use boottime_cli::{run_cli, AppContext};
use boottime_core::privacy::PrivacyContext;
use boottime_core::{
    AclState, AclStatus, BootEventRead, BootPhaseBreakdown, BootRecord, BootType,
    ControlCapability, CoverageStatus, CurrentBootInfo, InMemoryHost, LogonAnchor, RunKeyEvent,
    ShellCoreSnapshot, SlowdownItem, SlowdownKind, SlowdownPlacement, StartupInventory,
    StartupItem, StartupScope, StartupSourceKind, StartupSourceResult, StartupState, StartupTier,
    StartupTrigger,
};
use chrono::{DateTime, Duration, Utc};
use clap::Parser;
use serde_json::{json, Value};

const TEST_SID: &str = "S-1-5-21-1000-2000-3000-1001";

fn ts(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .expect("valid rfc3339")
        .with_timezone(&Utc)
}

fn privacy_ctx() -> PrivacyContext {
    PrivacyContext {
        user_profile: Some(r"C:\Users\Alice".to_string()),
        local_app_data: Some(r"C:\Users\Alice\AppData\Local".to_string()),
        app_data: Some(r"C:\Users\Alice\AppData\Roaming".to_string()),
    }
}

fn make_boot(
    start: &str,
    boot_type: BootType,
    firmware_ms: Option<u64>,
    main_ms: u64,
    post_ms: u64,
    apps: u32,
) -> BootRecord {
    let boot_start_utc = ts(start);
    let recorded_at_utc = boot_start_utc + Duration::milliseconds((main_ms + post_ms) as i64);
    let boot_start_raw = boot_start_utc.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
    BootRecord {
        boot_id: BootRecord::deterministic_id(true, boot_start_utc, recorded_at_utc),
        boot_start_utc,
        recorded_at_utc,
        start_known: true,
        boot_start_raw: Some(boot_start_raw),
        boot_type,
        is_degraded: main_ms > 20_000,
        degradation: None,
        firmware_ms,
        phases: BootPhaseBreakdown {
            firmware_ms,
            hiber_read_ms: None,
            kernel_init_ms: Some(2_000),
            driver_init_ms: Some(4_000),
            devices_init_ms: Some(1_500),
            prefetch_init_ms: Some(800),
            smss_init_ms: Some(1_200),
            winlogon_init_ms: Some(1_800),
            explorer_init_ms: Some(2_200),
            shell_startup_ms: Some(1_000),
            main_path_ms: main_ms,
            post_boot_ms: post_ms,
            total_ms: main_ms + post_ms,
            user_logon_wait_ms: 2_000,
        },
        startup_apps_count: apps,
    }
}

fn make_inventory() -> StartupInventory {
    let discord = StartupItem {
        id: "run:hkcu:discord".to_string(),
        name: "Discord".to_string(),
        source_kind: StartupSourceKind::RegistryRun,
        tier: StartupTier::Default,
        scope: StartupScope::CurrentUser,
        state: StartupState::Enabled,
        control_capability: ControlCapability::Toggleable,
        location: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run".to_string(),
        command: r#""C:\Users\Alice\AppData\Local\Discord\Update.exe" --processStart Discord.exe --token=secret123"#.to_string(),
        executable_path: Some(r"C:\Users\Alice\AppData\Local\Discord\Update.exe".to_string()),
        exists: Some(true),
        publisher: Some("Discord Inc.".to_string()),
        description: Some("Voice and chat client".to_string()),
        triggers: vec![StartupTrigger::Logon],
        requires_elevation: false,
        observed_delay_ms: None,
        observed_launch_ms: None,
    };

    let helper = StartupItem {
        id: "folder:user:backup".to_string(),
        name: "BackupHelper".to_string(),
        source_kind: StartupSourceKind::StartupFolder,
        tier: StartupTier::Default,
        scope: StartupScope::CurrentUser,
        state: StartupState::Disabled,
        control_capability: ControlCapability::Toggleable,
        location: r"C:\Users\Alice\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup\BackupHelper.lnk".to_string(),
        command: r#""\\corp-nas\tools\backup.exe" --profile C:\Users\Bob\data"#.to_string(),
        executable_path: Some(r"\\corp-nas\tools\backup.exe".to_string()),
        exists: Some(true),
        publisher: None,
        description: None,
        triggers: vec![StartupTrigger::Logon],
        requires_elevation: false,
        observed_delay_ms: None,
        observed_launch_ms: None,
    };

    let protected = StartupItem {
        id: "adv:winlogon:userinit".to_string(),
        name: "Winlogon Userinit".to_string(),
        source_kind: StartupSourceKind::AdvancedAutorun,
        tier: StartupTier::Advanced,
        scope: StartupScope::Machine,
        state: StartupState::Enabled,
        control_capability: ControlCapability::SystemProtected,
        location: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon".to_string(),
        command: r"C:\Windows\system32\userinit.exe".to_string(),
        executable_path: Some(r"C:\Windows\system32\userinit.exe".to_string()),
        exists: Some(true),
        publisher: Some("Microsoft".to_string()),
        description: None,
        triggers: vec![StartupTrigger::Logon],
        requires_elevation: true,
        observed_delay_ms: None,
        observed_launch_ms: None,
    };

    let policy = StartupItem {
        id: "policy:hkcu:agent".to_string(),
        name: "CorpAgent".to_string(),
        source_kind: StartupSourceKind::RegistryPolicyRun,
        tier: StartupTier::Default,
        scope: StartupScope::CurrentUser,
        state: StartupState::Enabled,
        control_capability: ControlCapability::PolicyManaged,
        location: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run"
            .to_string(),
        command: r"C:\Users\Bob\agent.exe --secret=abc".to_string(),
        executable_path: Some(r"C:\Users\Bob\agent.exe".to_string()),
        exists: Some(true),
        publisher: None,
        description: None,
        triggers: vec![StartupTrigger::Logon],
        requires_elevation: true,
        observed_delay_ms: None,
        observed_launch_ms: None,
    };

    StartupInventory {
        scanned_at_utc: ts("2026-12-29T10:00:00Z"),
        include_advanced: true,
        sources: vec![
            StartupSourceResult {
                source_id: "default-run".to_string(),
                source_kind: StartupSourceKind::RegistryRun,
                tier: StartupTier::Default,
                status: CoverageStatus::Complete,
                items: vec![discord.clone(), helper.clone(), policy.clone()],
                error_message: None,
            },
            StartupSourceResult {
                source_id: "adv-winlogon".to_string(),
                source_kind: StartupSourceKind::AdvancedAutorun,
                tier: StartupTier::Advanced,
                status: CoverageStatus::Complete,
                items: vec![protected.clone()],
                error_message: None,
            },
        ],
        items: vec![discord, helper, policy, protected],
    }
}

fn build_fixture_host() -> (InMemoryHost, BootRecord, BootRecord) {
    let boot_old = make_boot(
        "2026-12-28T08:00:00Z",
        BootType::Cold,
        Some(8_500),
        22_000,
        18_000,
        7,
    );
    let boot_new = make_boot(
        "2026-12-29T08:00:00Z",
        BootType::Cold,
        Some(7_200),
        16_000,
        12_000,
        5,
    );

    let slowdowns = vec![
        SlowdownItem {
            boot_start_raw: boot_new.boot_start_raw.clone().unwrap(),
            event_id: 102,
            kind: SlowdownKind::Driver,
            placement: SlowdownPlacement::BeforeDesktop,
            name: "nvlddmkm.sys".to_string(),
            friendly_name: Some("NVIDIA Driver".to_string()),
            display_name: "NVIDIA Driver (nvlddmkm.sys)".to_string(),
            total_ms: 4_200,
            degradation_ms: 1_800,
        },
        SlowdownItem {
            boot_start_raw: boot_new.boot_start_raw.clone().unwrap(),
            event_id: 101,
            kind: SlowdownKind::App,
            placement: SlowdownPlacement::Unknown,
            name: r"C:\Users\Alice\AppData\Local\Discord\Update.exe".to_string(),
            friendly_name: Some("Discord".to_string()),
            display_name: r"Discord (C:\Users\Alice\AppData\Local\Discord\Update.exe)".to_string(),
            total_ms: 3_100,
            degradation_ms: 1_500,
        },
        SlowdownItem {
            boot_start_raw: boot_old.boot_start_raw.clone().unwrap(),
            event_id: 102,
            kind: SlowdownKind::Driver,
            placement: SlowdownPlacement::BeforeDesktop,
            name: "nvlddmkm.sys".to_string(),
            friendly_name: Some("NVIDIA Driver".to_string()),
            display_name: "NVIDIA Driver (nvlddmkm.sys)".to_string(),
            total_ms: 5_000,
            degradation_ms: 2_600,
        },
    ];

    let shell = ShellCoreSnapshot::ok(
        Some(ts("2026-12-27T00:00:00Z")),
        vec![LogonAnchor {
            time_utc: ts("2026-12-29T08:00:17Z"),
            record_id: 10,
            process_id: 4000,
            user_sid: Some(TEST_SID.to_string()),
            task_name: "AllLogonTasks".to_string(),
        }],
        vec![
            RunKeyEvent {
                event_id: 9707,
                time_utc: ts("2026-12-29T08:00:19Z"),
                record_id: 11,
                process_id: 4000,
                user_sid: Some(TEST_SID.to_string()),
                command: r#""C:\Users\Alice\AppData\Local\Discord\Update.exe" --processStart Discord.exe --token=secret999"#.to_string(),
                key_name: Some("Discord".to_string()),
            },
            RunKeyEvent {
                event_id: 9708,
                time_utc: ts("2026-12-29T08:00:21.500Z"),
                record_id: 12,
                process_id: 4000,
                user_sid: Some(TEST_SID.to_string()),
                command: r#""C:\Users\Alice\AppData\Local\Discord\Update.exe" --processStart Discord.exe --token=secret999"#.to_string(),
                key_name: Some("Discord".to_string()),
            },
        ],
    );

    let host = InMemoryHost::new()
        .with_current_boot(CurrentBootInfo {
            last_boot_utc: ts("2026-12-29T09:00:00Z"),
            firmware_ms: Some(7_200),
            current_user_sid: TEST_SID.to_string(),
        })
        .with_boot_events(BootEventRead::ok(vec![boot_new.clone(), boot_old.clone()]))
        .with_slowdowns(BootEventRead::ok(slowdowns))
        .with_shell_core(shell)
        .with_inventory(make_inventory())
        .with_acl_status(AclStatus {
            state: AclState::Granted,
            backup_exists: true,
            message: Some(
                r"Backup saved at C:\Users\Alice\AppData\Local\BootTime\eventlog-acl-backup.txt"
                    .to_string(),
            ),
        });

    (host, boot_old, boot_new)
}

fn make_ctx(app: &BootTimeApp<InMemoryHost>) -> AppContext<'_, InMemoryHost> {
    AppContext {
        app,
        privacy: privacy_ctx(),
        use_color: false,
        lang_override: Some(Lang::EnUs),
    }
}

fn run_args(args: &[&str], ctx: &AppContext<'_, InMemoryHost>) -> String {
    let cli = Cli::try_parse_from(args).expect("parse cli args");
    let mut out = Vec::new();
    run_cli(cli, ctx, &mut out).expect("run cli");
    String::from_utf8(out).expect("utf8 output")
}

#[test]
fn cjk_display_width_and_alignment() {
    assert_eq!(display_width("abc"), 3);
    assert_eq!(display_width("开机时刻"), 8);
    assert_eq!(display_width("平均（最近 2 次）"), 17);

    let table = render_table(
        &["开机时刻".to_string(), "总计(秒)".to_string()],
        &[Align::Left, Align::Right],
        &[
            vec!["2026-12-29 08:00".to_string(), "28.0".to_string()],
            vec!["平均（最近 2 次）".to_string(), "34.0".to_string()],
        ],
    );
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(lines.len(), 4);
    assert_eq!(display_width(lines[0]), display_width(lines[1]));
    assert_eq!(display_width(lines[1]), display_width(lines[2]));
    assert_eq!(display_width(lines[2]), display_width(lines[3]));
}

#[test]
fn cli_root_legacy_flags_verbose_json_and_zh() {
    let (host, _, _) = build_fixture_host();
    let app = BootTimeApp::in_memory(host).expect("in-memory app");
    let ctx = make_ctx(&app);

    // -c 2 -a 5 -v (triggers too-few notice, BIOS time, pending note, verbose sections)
    let out = run_args(&["boottime", "-c", "2", "-a", "5", "-v"], &ctx);
    assert!(out.contains("Last BIOS time: 7.2 s"));
    assert!(out.contains("not been written yet"));
    assert!(out.contains("Only 2 record(s) found"));
    assert!(out.contains("Average (last 2)"));
    assert!(out.contains("[Before the desktop appeared]"));
    assert!(out.contains("[After the desktop appeared]"));
    assert!(out.contains("[Cannot tell before or after]"));
    assert!(out.contains("nvlddmkm.sys"));
    assert!(out.contains("Discord"));

    // zh-CN mode
    let zh = run_args(&["boottime", "-c", "1", "-a", "2", "--lang", "zh"], &ctx);
    assert!(zh.contains("本次 BIOS 用时：7.2 秒"));
    assert!(zh.contains("平均（最近 2 次）"));
    assert!(zh.contains("冷启动"));

    // --json mode
    let json_text = run_args(&["boottime", "-c", "2", "-a", "2", "-v", "--json"], &ctx);
    let parsed: Value = serde_json::from_str(&json_text).expect("valid json");
    assert_eq!(parsed["boots"].as_array().unwrap().len(), 2);
    assert_eq!(parsed["current_boot_pending"], true);
    assert_eq!(parsed["average"]["sample_count"], 2);
    assert_eq!(parsed["details"].as_array().unwrap().len(), 2);
}

#[test]
fn cli_graceful_access_denied_degradation() {
    let host = InMemoryHost::new()
        .with_boot_events(BootEventRead::access_denied("UnauthorizedAccessException"))
        .with_inventory(make_inventory());
    let app = BootTimeApp::in_memory(host).expect("in-memory app");
    let ctx = make_ctx(&app);

    let out = run_args(&["boottime"], &ctx);
    assert!(out.contains("boottime setup-acl"));

    // Startup inventory still works when event log ACL is missing!
    let startup_json = run_args(&["boottime", "startup", "--json"], &ctx);
    let parsed: Value = serde_json::from_str(&startup_json).expect("valid json");
    assert!(!parsed["items"].as_array().unwrap().is_empty());
}

#[test]
fn cli_subcommands_phases_startup_toggle_compare_history_acl() {
    let (host, boot_old, boot_new) = build_fixture_host();
    let app = BootTimeApp::in_memory(host).expect("in-memory app");
    let ctx = make_ctx(&app);

    // phases
    let phases_out = run_args(&["boottime", "phases", "--boot", &boot_new.boot_id], &ctx);
    assert!(phases_out.contains("[Cold]"));
    assert!(phases_out.contains("Firmware (BIOS/UEFI POST)"));

    // startup default excludes advanced item, --all includes it, correlation fills delay & launch
    let default_startup: Value =
        serde_json::from_str(&run_args(&["boottime", "startup", "--json"], &ctx)).unwrap();
    let def_items = default_startup["items"].as_array().unwrap();
    assert!(!def_items.iter().any(|i| i["id"] == "adv:winlogon:userinit"));
    let discord = def_items
        .iter()
        .find(|i| i["id"] == "run:hkcu:discord")
        .expect("discord present");
    assert_eq!(discord["observed_delay_ms"], 1500);
    assert_eq!(discord["observed_launch_ms"], 2500);

    let all_startup: Value = serde_json::from_str(&run_args(
        &[
            "boottime", "startup", "--all", "--state", "enabled", "--json",
        ],
        &ctx,
    ))
    .unwrap();
    assert!(all_startup["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["id"] == "adv:winlogon:userinit"));

    // Refuse protected / policy-managed items
    let err_protected = run_cli(
        Cli::try_parse_from(["boottime", "disable", "adv:winlogon:userinit"]).unwrap(),
        &ctx,
        &mut Vec::new(),
    )
    .expect_err("must refuse protected item");
    assert!(err_protected.to_string().contains("SystemProtected"));

    let err_policy = run_cli(
        Cli::try_parse_from(["boottime", "disable", "policy:hkcu:agent"]).unwrap(),
        &ctx,
        &mut Vec::new(),
    )
    .expect_err("must refuse policy item");
    assert!(err_policy.to_string().contains("PolicyManaged"));

    // Disable toggleable item -> records ChangeBaseline + snapshots
    let disable_json: Value = serde_json::from_str(&run_args(
        &[
            "boottime",
            "disable",
            "run:hkcu:discord",
            "--note",
            "testing impact",
            "--json",
        ],
        &ctx,
    ))
    .unwrap();
    let baseline_id = disable_json["baseline"]["id"]
        .as_str()
        .expect("baseline id")
        .to_string();
    assert_eq!(disable_json["outcome"]["previous_state"], "enabled");
    assert_eq!(disable_json["outcome"]["new_state"], "disabled");

    // Re-enable works too
    let enable_out = run_args(&["boottime", "enable", "folder:user:backup"], &ctx);
    assert!(enable_out.contains("BackupHelper"));
    assert!(enable_out.contains("Baseline recorded:"));

    // history lists both baselines
    let hist: Value = serde_json::from_str(&run_args(
        &["boottime", "history", "--limit", "10", "--json"],
        &ctx,
    ))
    .unwrap();
    assert_eq!(hist.as_array().unwrap().len(), 2);

    // compare 1-vs-1
    let cmp_pair = run_args(
        &[
            "boottime",
            "compare",
            "--before",
            &boot_old.boot_id,
            "--after",
            &boot_new.boot_id,
        ],
        &ctx,
    );
    assert!(cmp_pair.contains("-6.0"));

    // compare --baseline --window
    let cmp_base: Value = serde_json::from_str(&run_args(
        &[
            "boottime",
            "compare",
            "--baseline",
            &baseline_id,
            "--window",
            "2",
            "--json",
        ],
        &ctx,
    ))
    .unwrap();
    assert_eq!(cmp_base["before_boot_count"], 2);
    assert_eq!(cmp_base["after_boot_count"], 0);
    assert!(cmp_base["startup_diff"]["disabled"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["id"] == "run:hkcu:discord"));

    // setup-acl --status / --restore / grant
    let acl_status = run_args(&["boottime", "setup-acl", "--status"], &ctx);
    assert!(acl_status.contains("Granted"));
    let acl_restore = run_args(&["boottime", "setup-acl", "--restore"], &ctx);
    assert!(acl_restore.contains("Not granted"));
    let acl_grant = run_args(&["boottime", "setup-acl"], &ctx);
    assert!(acl_grant.contains("Granted"));
}

#[test]
fn mcp_stdio_protocol_all_seven_tools_privacy_and_readonly() {
    let (host, boot_old, boot_new) = build_fixture_host();
    let app = BootTimeApp::in_memory(host).expect("in-memory app");
    let ctx = make_ctx(&app);

    // Seed a change baseline via BootTimeApp so compare_boots(baseline) and list_change_history have data.
    let baseline = app
        .toggle_startup_item(
            "run:hkcu:discord",
            false,
            Some("disable discord".to_string()),
        )
        .expect("seed baseline")
        .baseline;

    let requests = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "test", "version": "1.0"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "ping"}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"}),
        json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "get_boot_overview", "arguments": {}}}),
        json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "list_boots", "arguments": {"limit": 5}}}),
        json!({"jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": {"name": "get_boot_detail", "arguments": {"boot_id": boot_new.boot_id}}}),
        json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {"name": "compare_boots", "arguments": {"before_boot_id": boot_old.boot_id, "after_boot_id": boot_new.boot_id}}}),
        json!({"jsonrpc": "2.0", "id": 8, "method": "tools/call", "params": {"name": "compare_boots", "arguments": {"baseline_id": baseline.id, "window": 2}}}),
        json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": {"name": "get_slowdown_ranking", "arguments": {"limit_boots": 10, "top": 5}}}),
        json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "list_startup_items", "arguments": {"include_advanced": true}}}),
        json!({"jsonrpc": "2.0", "id": 11, "method": "tools/call", "params": {"name": "list_change_history", "arguments": {"limit": 10}}}),
        json!({"jsonrpc": "2.0", "id": 12, "method": "tools/call", "params": {"name": "disable_startup_item", "arguments": {"id": "run:hkcu:discord"}}}),
        json!({"jsonrpc": "2.0", "id": 13, "method": "unknown/method"}),
    ];

    let mut input = String::new();
    for r in &requests {
        input.push_str(&serde_json::to_string(r).unwrap());
        input.push('\n');
    }

    let mut output = Vec::new();
    run_mcp_server(Cursor::new(input.as_bytes()), &mut output, &ctx).expect("mcp run");

    let output_str = String::from_utf8(output).expect("utf8 mcp output");
    let lines: Vec<Value> = output_str
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).expect("strict json-rpc line"))
        .collect();

    // 14 requests minus 1 notification = 13 responses.
    assert_eq!(lines.len(), 13);

    // id 1: initialize
    assert_eq!(lines[0]["id"], 1);
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "boottime");
    assert!(lines[0]["result"]["capabilities"]["tools"].is_object());

    // id 2: ping
    assert_eq!(lines[1]["id"], 2);
    assert_eq!(lines[1]["result"], json!({}));

    // id 3: tools/list exact 7 tools
    let tools = lines[2]["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names.as_slice(), READ_ONLY_TOOLS);
    assert_eq!(names.len(), 7);

    // id 4: get_boot_overview
    assert_eq!(lines[3]["result"]["isError"], false);
    assert_eq!(
        lines[3]["result"]["structuredContent"]["current_boot_pending"],
        true
    );

    // id 5: list_boots
    assert_eq!(lines[4]["result"]["isError"], false);
    assert_eq!(
        lines[4]["result"]["structuredContent"]["boots"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    // id 6: get_boot_detail with privacy redaction & arg omission
    let detail_text = lines[5]["result"]["content"][0]["text"].as_str().unwrap();
    assert_eq!(lines[5]["result"]["isError"], false);
    assert!(detail_text.contains("%LOCALAPPDATA%"));
    assert!(detail_text.contains("<args redacted>"));
    assert!(!detail_text.contains("Alice"));
    assert!(!detail_text.contains("secret999"));

    // id 7 & 8: compare_boots (1-vs-1 and baseline)
    assert_eq!(lines[6]["result"]["isError"], false);
    assert_eq!(lines[7]["result"]["isError"], false);
    let cmp_base_text = lines[7]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(!cmp_base_text.contains("secret123"));

    // id 9: get_slowdown_ranking
    assert_eq!(lines[8]["result"]["isError"], false);
    assert!(!lines[8]["result"]["structuredContent"]["entries"]
        .as_array()
        .unwrap()
        .is_empty());

    // id 10: list_startup_items with full Argus-style sanitization
    let startup_text = lines[9]["result"]["content"][0]["text"].as_str().unwrap();
    assert_eq!(lines[9]["result"]["isError"], false);
    assert!(startup_text.contains("%LOCALAPPDATA%"));
    assert!(startup_text.contains("%APPDATA%"));
    assert!(startup_text.contains("<user>"));
    assert!(startup_text.contains("<host>"));
    assert!(startup_text.contains("<args redacted>"));
    assert!(!startup_text.contains("Alice"));
    assert!(!startup_text.contains("Bob"));
    assert!(!startup_text.contains("corp-nas"));
    assert!(!startup_text.contains("secret123"));
    assert!(!startup_text.contains("secret=abc"));

    // id 11: list_change_history
    assert_eq!(lines[10]["result"]["isError"], false);
    assert_eq!(
        lines[10]["result"]["structuredContent"]["baselines"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // id 12: write tool rejected with isError: true
    assert_eq!(lines[11]["result"]["isError"], true);
    assert!(lines[11]["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("read-only"));

    // id 13: unknown RPC method -> JSON-RPC -32601
    assert_eq!(lines[12]["error"]["code"], -32601);
}

#[test]
fn cli_background_subcommand_manages_startup_notify_and_identity() {
    let (host, _, _) = build_fixture_host();
    let app = BootTimeApp::in_memory(host).expect("in-memory app");
    let ctx = make_ctx(&app);

    // Default status (fresh install: notify pref defaults to true, hibernate notify defaults to false, startup not yet registered)
    let status_json = run_args(&["boottime", "background", "--json"], &ctx);
    let parsed: Value = serde_json::from_str(&status_json).expect("valid json");
    assert_eq!(parsed["post_boot_notify_enabled"], true);
    assert_eq!(parsed["hibernate_notify_enabled"], false);
    assert_eq!(parsed["hibernate_task_registration"], "not_registered");
    assert_eq!(parsed["effective_hibernate_notify"], false);
    assert_eq!(parsed["startup_task_enabled"], false);
    assert_eq!(parsed["effective_post_boot_notify"], false);

    // Enable startup
    let en_json = run_args(
        &["boottime", "background", "enable-startup", "--json"],
        &ctx,
    );
    let parsed: Value = serde_json::from_str(&en_json).expect("valid json");
    assert_eq!(parsed["startup_task_enabled"], true);
    assert_eq!(parsed["effective_post_boot_notify"], true);
    assert_eq!(parsed["effective_hibernate_notify"], false);

    // Enable hibernate notify while parent is enabled -> registers scheduled task
    let en_hib = run_args(
        &[
            "boottime",
            "background",
            "enable-hibernate-notify",
            "--json",
        ],
        &ctx,
    );
    let parsed: Value = serde_json::from_str(&en_hib).expect("valid json");
    assert_eq!(parsed["hibernate_notify_enabled"], true);
    assert_eq!(parsed["hibernate_task_registration"], "enabled");
    assert_eq!(parsed["effective_hibernate_notify"], true);

    // Disable notify (parent remains enabled)
    let dis_n = run_args(
        &["boottime", "background", "disable-notify", "--json"],
        &ctx,
    );
    let parsed: Value = serde_json::from_str(&dis_n).expect("valid json");
    assert_eq!(parsed["startup_task_enabled"], true);
    assert_eq!(parsed["post_boot_notify_enabled"], false);
    assert_eq!(parsed["effective_post_boot_notify"], false);

    // Enable notify & disable startup -> both child prefs stay true, scheduled task paused/removed
    run_args(&["boottime", "background", "enable-notify"], &ctx);
    let dis_s = run_args(
        &["boottime", "background", "disable-startup", "--json"],
        &ctx,
    );
    let parsed: Value = serde_json::from_str(&dis_s).expect("valid json");
    assert_eq!(parsed["startup_task_enabled"], false);
    assert_eq!(parsed["post_boot_notify_enabled"], true);
    assert_eq!(parsed["effective_post_boot_notify"], false);
    assert_eq!(parsed["hibernate_notify_enabled"], true);
    assert_eq!(parsed["hibernate_task_registration"], "not_registered");
    assert_eq!(parsed["effective_hibernate_notify"], false);

    // Re-enabling startup automatically restores the hibernate scheduled task; disabling removes it.
    let re_s = run_args(
        &["boottime", "background", "enable-startup", "--json"],
        &ctx,
    );
    let parsed: Value = serde_json::from_str(&re_s).expect("valid json");
    assert_eq!(parsed["effective_hibernate_notify"], true);
    let dis_hib = run_args(
        &[
            "boottime",
            "background",
            "disable-hibernate-notify",
            "--json",
        ],
        &ctx,
    );
    let parsed: Value = serde_json::from_str(&dis_hib).expect("valid json");
    assert_eq!(parsed["hibernate_notify_enabled"], false);
    assert_eq!(parsed["hibernate_task_registration"], "not_registered");
    assert_eq!(parsed["effective_hibernate_notify"], false);

    // Repair identity & send test notification
    let rep = run_args(
        &["boottime", "background", "repair-identity", "--json"],
        &ctx,
    );
    let parsed: Value = serde_json::from_str(&rep).expect("valid json");
    assert_eq!(parsed["windows_app_identity_registered"], true);

    let test_out = run_args(&["boottime", "background", "test-notify"], &ctx);
    assert!(test_out.contains("Sent test"));
    assert_eq!(app.host().sent_notifications().len(), 1);
}

#[test]
fn cli_update_subcommand_checks_and_applies_by_edition() {
    use boottime_core::{ReleaseAsset, ReleaseInfo};

    let release = ReleaseInfo {
        tag_name: "v9.9.0".to_string(),
        version: "9.9.0".to_string(),
        name: "BootTime 9.9.0".to_string(),
        body: "## Highlights\n- Edition-aware CLI update\n\n## 中文说明\n- 支持识别安装版本的 CLI 更新\n\n## Assets\n- BootTime_9.9.0_x64-setup.exe".to_string(),
        localized_notes: Default::default(),
        html_url: "https://github.com/uGoSPA/BootTime/releases/tag/v9.9.0".to_string(),
        published_at: Some("2026-12-30T08:00:00Z".to_string()),
        prerelease: false,
        assets: vec![
            ReleaseAsset {
                name: "BootTime_9.9.0_x64-setup.exe".to_string(),
                download_url: "https://github.com/uGoSPA/BootTime/releases/download/v9.9.0/BootTime_9.9.0_x64-setup.exe".to_string(),
                size: 9_000_000,
            },
            ReleaseAsset {
                name: "BootTime_9.9.0_x64-portable.zip".to_string(),
                download_url: "https://github.com/uGoSPA/BootTime/releases/download/v9.9.0/BootTime_9.9.0_x64-portable.zip".to_string(),
                size: 8_000_000,
            },
            ReleaseAsset {
                name: "BootTime_9.9.0_x64-cli.zip".to_string(),
                download_url: "https://github.com/uGoSPA/BootTime/releases/download/v9.9.0/BootTime_9.9.0_x64-cli.zip".to_string(),
                size: 1_800_000,
            },
            ReleaseAsset {
                name: "BootTime_9.9.0_arm64-setup.exe".to_string(),
                download_url: "https://github.com/uGoSPA/BootTime/releases/download/v9.9.0/BootTime_9.9.0_arm64-setup.exe".to_string(),
                size: 9_000_000,
            },
            ReleaseAsset {
                name: "BootTime_9.9.0_arm64-portable.zip".to_string(),
                download_url: "https://github.com/uGoSPA/BootTime/releases/download/v9.9.0/BootTime_9.9.0_arm64-portable.zip".to_string(),
                size: 8_000_000,
            },
            ReleaseAsset {
                name: "BootTime_9.9.0_arm64-cli.zip".to_string(),
                download_url: "https://github.com/uGoSPA/BootTime/releases/download/v9.9.0/BootTime_9.9.0_arm64-cli.zip".to_string(),
                size: 1_800_000,
            },
            ReleaseAsset {
                name: "SHA256SUMS.txt".to_string(),
                download_url: "https://github.com/uGoSPA/BootTime/releases/download/v9.9.0/SHA256SUMS.txt".to_string(),
                size: 512,
            },
        ],
    };

    let (base_host, _, _) = build_fixture_host();
    let host = base_host.with_latest_release(release);
    let app = BootTimeApp::in_memory(host).expect("in-memory app");
    let ctx = make_ctx(&app);

    // Human-readable --check shows only the selected language and omits Assets.
    let check_en = run_args(&["boottime", "update", "--check"], &ctx);
    assert!(check_en.contains("Edition-aware CLI update"));
    assert!(!check_en.contains("支持识别安装版本的 CLI 更新"));
    assert!(!check_en.contains("## Assets"));

    let check_zh = run_args(&["boottime", "--lang", "zh", "update", "--check"], &ctx);
    assert!(check_zh.contains("支持识别安装版本的 CLI 更新"));
    assert!(!check_zh.contains("Edition-aware CLI update"));
    assert!(!check_zh.contains("## Assets"));

    let check_zh_bcp47 = run_args(&["boottime", "--lang", "zh-CN", "update", "--check"], &ctx);
    assert!(check_zh_bcp47.contains("支持识别安装版本的 CLI 更新"));

    // --check defaults to cli_only in test runner binary location
    let check_json = run_args(&["boottime", "update", "--check", "--json"], &ctx);
    let parsed: Value = serde_json::from_str(&check_json).expect("valid json");
    assert_eq!(parsed["update_available"], true);
    assert_eq!(parsed["edition"], "cli_only");
    assert!(parsed["asset_name"].as_str().unwrap().ends_with("-cli.zip"));
    assert!(app.host().applied_updates().is_empty());

    // --edition full picks setup.exe
    let full_apply = run_args(
        &["boottime", "update", "--edition", "full", "--yes", "--json"],
        &ctx,
    );
    let parsed: Value = serde_json::from_str(&full_apply).expect("valid json");
    assert_eq!(parsed["edition"], "full_installed");
    assert!(parsed["asset_name"]
        .as_str()
        .unwrap()
        .ends_with("-setup.exe"));

    // --edition portable picks portable.zip with --version tag forwarding
    let portable_apply = run_args(
        &[
            "boottime",
            "update",
            "--edition",
            "portable",
            "--version",
            "v9.9.0",
            "--yes",
            "--json",
        ],
        &ctx,
    );
    let parsed: Value = serde_json::from_str(&portable_apply).expect("valid json");
    assert_eq!(parsed["edition"], "full_portable");
    assert!(parsed["asset_name"]
        .as_str()
        .unwrap()
        .ends_with("-portable.zip"));

    assert_eq!(app.host().applied_updates().len(), 2);
    assert_eq!(
        app.host().fetched_tags().last(),
        Some(&Some("v9.9.0".to_string()))
    );

    // MCP stays strictly 7 read-only tools.
    assert_eq!(READ_ONLY_TOOLS.len(), 7);
}

#[test]
fn cli_update_prerelease_flag_selects_beta_release() {
    use boottime_core::{ReleaseAsset, ReleaseInfo};
    use std::collections::BTreeMap;

    let stable = ReleaseInfo {
        tag_name: "v3.10.1".to_string(),
        version: "3.10.1".to_string(),
        name: "BootTime 3.10.1".to_string(),
        body: "## Highlights\n- Stable release".to_string(),
        localized_notes: BTreeMap::new(),
        html_url: "https://github.com/uGoSPA/BootTime/releases/tag/v3.10.1".to_string(),
        published_at: Some("2027-01-01T12:00:00Z".to_string()),
        prerelease: false,
        assets: vec![ReleaseAsset {
            name: "BootTime_3.10.1_x64-setup.exe".to_string(),
            download_url: "https://github.com/uGoSPA/BootTime/releases/download/v3.10.1/BootTime_3.10.1_x64-setup.exe".to_string(),
            size: 100,
        }],
    };
    let beta = ReleaseInfo {
        tag_name: "v4.0.0-beta2".to_string(),
        version: "4.0.0-beta2".to_string(),
        name: "BootTime 4.0.0-beta2".to_string(),
        body: "## Highlights\n- Beta release".to_string(),
        localized_notes: BTreeMap::new(),
        html_url: "https://github.com/uGoSPA/BootTime/releases/tag/v4.0.0-beta2".to_string(),
        published_at: Some("2027-01-02T12:00:00Z".to_string()),
        prerelease: true,
        assets: vec![ReleaseAsset {
            name: "BootTime_4.0.0-beta2_x64-setup.exe".to_string(),
            download_url: "https://github.com/uGoSPA/BootTime/releases/download/v4.0.0-beta2/BootTime_4.0.0-beta2_x64-setup.exe".to_string(),
            size: 120,
        }],
    };

    let host = InMemoryHost::new()
        .with_latest_release(stable)
        .with_prerelease_release(beta);
    let app = BootTimeApp::in_memory(host).expect("in-memory app");
    let ctx = make_ctx(&app);

    let default_json = run_args(&["boottime", "update", "--check", "--json"], &ctx);
    let default_parsed: Value = serde_json::from_str(&default_json).expect("valid json");
    assert_eq!(default_parsed["latest"]["version"], "3.10.1");
    assert_eq!(default_parsed["latest"]["prerelease"], false);

    let beta_json = run_args(
        &["boottime", "update", "--check", "--prerelease", "--json"],
        &ctx,
    );
    let beta_parsed: Value = serde_json::from_str(&beta_json).expect("valid json");
    assert_eq!(beta_parsed["latest"]["version"], "4.0.0-beta2");
    assert_eq!(beta_parsed["latest"]["prerelease"], true);
}

#[test]
fn cli_phases_and_mcp_expose_supplementary_degradation_reason() {
    let mut boot = make_boot(
        "2026-12-24T00:47:32.000Z",
        BootType::Cold,
        Some(4_900),
        29_987,
        42_800,
        6,
    );
    boot.is_degraded = true;
    boot.degradation = Some(boottime_core::BootDegradationInfo {
        delta_ms: Some(20_051),
        is_step: true,
        is_gradual: false,
        root_cause_identified: true,
    });

    let host = InMemoryHost::new().with_boot_events(BootEventRead::ok(vec![boot]));
    let app = BootTimeApp::in_memory(host).expect("in-memory app");
    let ctx = make_ctx(&app);

    let en_phases = run_args(&["boottime", "--lang", "en", "phases"], &ctx);
    assert!(en_phases.contains("Degraded"));
    assert!(en_phases.contains("step increase"));
    assert!(en_phases.contains("+20.1s vs Windows baseline"));
    assert!(en_phases.contains("root cause flagged"));

    let zh_phases = run_args(&["boottime", "--lang", "zh", "phases"], &ctx);
    assert!(zh_phases.contains("偏慢异常"));
    assert!(zh_phases.contains("突发变慢"));
    assert!(zh_phases.contains("较基线 +20.1 秒"));
    assert!(zh_phases.contains("系统已识别根因"));

    // Zero delta must not render "+0.0s" and falls back cleanly when no other flags are set.
    let zero_only = boottime_core::BootDegradationInfo {
        delta_ms: Some(0),
        is_step: false,
        is_gradual: false,
        root_cause_identified: false,
    };
    let en_zero = boottime_cli::i18n::Text::new(Lang::EnUs).degradation_note(Some(&zero_only));
    assert!(!en_zero.contains("+0.0s"));
    assert!(en_zero.contains("rolling baseline"));

    let json_phases = run_args(&["boottime", "phases", "--json"], &ctx);
    let parsed: Value = serde_json::from_str(&json_phases).expect("valid json");
    assert_eq!(parsed["record"]["degradation"]["delta_ms"], 20_051);
    assert_eq!(parsed["record"]["degradation"]["is_step"], true);
    assert_eq!(
        parsed["record"]["degradation"]["root_cause_identified"],
        true
    );
}

#[test]
fn cli_import_supports_dry_run_conflict_fail_closed_keep_and_overwrite() {
    let (source_host, _old_boot, mut new_boot) = build_fixture_host();
    let source_app = BootTimeApp::in_memory(source_host).expect("source app");
    let _ = source_app
        .list_boots(Some(10), boottime_app::SyncPolicy::SyncBeforeRead)
        .expect("sync source");
    let _ = source_app
        .toggle_startup_item("run:hkcu:discord", false, Some("source note".to_string()))
        .expect("seed baseline");
    let archive_json = source_app
        .export_history_json(boottime_app::SyncPolicy::CacheFirst)
        .expect("export archive");

    // Write archive to an isolated temp file
    let temp_file = std::env::temp_dir().join(format!(
        "boottime-cli-import-test-{}.json",
        std::process::id()
    ));
    std::fs::write(&temp_file, &archive_json).expect("write temp archive");
    let file_arg = temp_file.to_string_lossy().into_owned();

    // 1. Fresh target DB: dry-run reports 2 new boots and 0 conflicts, then direct import succeeds
    let empty_app = BootTimeApp::in_memory(InMemoryHost::new()).expect("empty target");
    let empty_ctx = make_ctx(&empty_app);

    let dry_json: Value = serde_json::from_str(&run_args(
        &["boottime", "import", &file_arg, "--dry-run", "--json"],
        &empty_ctx,
    ))
    .expect("dry-run json");
    assert_eq!(dry_json["new_boots"], 2);
    assert_eq!(
        dry_json["conflicting_boot_ids"].as_array().unwrap().len(),
        0
    );
    assert_eq!(
        empty_app
            .list_boots(Some(10), boottime_app::SyncPolicy::CacheFirst)
            .unwrap()
            .len(),
        0
    );

    let imported_json: Value = serde_json::from_str(&run_args(
        &["boottime", "import", &file_arg, "--json"],
        &empty_ctx,
    ))
    .expect("clean import json");
    assert_eq!(imported_json["report"]["boots_inserted"], 2);
    assert_eq!(imported_json["report"]["baselines_inserted"], 1);
    assert_eq!(
        empty_app
            .list_boots(Some(10), boottime_app::SyncPolicy::CacheFirst)
            .unwrap()
            .len(),
        2
    );

    // 2. Target DB with a conflicting boot_id (different total_ms)
    new_boot.phases.total_ms = 99_999;
    let conflict_host =
        InMemoryHost::new().with_boot_events(BootEventRead::ok(vec![new_boot.clone()]));
    let conflict_app = BootTimeApp::in_memory(conflict_host).expect("conflict app");
    let _ = conflict_app
        .list_boots(Some(10), boottime_app::SyncPolicy::SyncBeforeRead)
        .expect("seed local conflicting boot");
    let conflict_ctx = make_ctx(&conflict_app);

    // Without --on-conflict, CLI must fail closed with actionable guidance
    let parsed_cli =
        Cli::try_parse_from(["boottime", "--lang", "en", "import", &file_arg]).unwrap();
    let mut err_buf = Vec::new();
    let err = run_cli(parsed_cli, &conflict_ctx, &mut err_buf)
        .expect_err("conflicting import without --on-conflict must fail closed");
    assert!(err.to_string().contains("--on-conflict keep"));

    // With --on-conflict keep: inserts non-conflicting boot, preserves local 99_999ms boot
    let keep_out: Value = serde_json::from_str(&run_args(
        &[
            "boottime",
            "import",
            &file_arg,
            "--on-conflict",
            "keep",
            "--json",
        ],
        &conflict_ctx,
    ))
    .expect("keep import json");
    assert_eq!(keep_out["report"]["boots_inserted"], 1);
    assert_eq!(keep_out["report"]["boots_skipped"], 1);
    assert_eq!(keep_out["report"]["boots_overwritten"], 0);
    let kept_boot = conflict_app
        .get_boot_detail(
            Some(&new_boot.boot_id),
            boottime_app::SyncPolicy::CacheFirst,
        )
        .unwrap()
        .boot;
    assert_eq!(kept_boot.phases.total_ms, 99_999);

    // With --on-conflict overwrite: replaces conflicting boot with archive value
    let overwrite_out: Value = serde_json::from_str(&run_args(
        &[
            "boottime",
            "import",
            &file_arg,
            "--on-conflict",
            "overwrite",
            "--json",
        ],
        &conflict_ctx,
    ))
    .expect("overwrite import json");
    assert_eq!(overwrite_out["report"]["boots_overwritten"], 1);
    let overwritten_boot = conflict_app
        .get_boot_detail(
            Some(&new_boot.boot_id),
            boottime_app::SyncPolicy::CacheFirst,
        )
        .unwrap()
        .boot;
    assert_ne!(overwritten_boot.phases.total_ms, 99_999);

    let _ = std::fs::remove_file(&temp_file);
}
