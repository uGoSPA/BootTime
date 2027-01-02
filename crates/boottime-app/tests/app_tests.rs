use std::time::Duration as StdDuration;

use boottime_app::{
    build_mcp_config, export_logs_to_dir, should_auto_elevate, AppError, AppPaths, BootTimeApp,
    ConflictPolicy, PostRunConfig, PostRunMode, SyncPolicy, LATEST_ARCHIVE_FORMAT_VERSION,
};
use boottime_core::{
    AclState, AclStatus, AppIntegrationHost, BootEventRead, BootPhaseBreakdown, BootRecord,
    BootType, ControlCapability, CoverageStatus, CurrentBootInfo, InMemoryHost, InstallEdition,
    ReleaseAsset, ReleaseInfo, SlowdownItem, SlowdownKind, SlowdownPlacement, StartupInventory,
    StartupItem, StartupRegistrationState, StartupScope, StartupSourceKind, StartupSourceResult,
    StartupState, StartupTier, StartupTrigger, SystemAppearance, UpdateProgressStage,
};
use boottime_storage::HistoryStore;
use chrono::{DateTime, Duration, TimeZone, Utc};

fn make_boot(ts: DateTime<Utc>, boot_type: BootType, main_ms: u64, post_ms: u64) -> BootRecord {
    let total_ms = main_ms + post_ms;
    BootRecord {
        boot_id: BootRecord::deterministic_id(true, ts, ts),
        boot_start_utc: ts,
        recorded_at_utc: ts + Duration::seconds(60),
        start_known: true,
        boot_start_raw: Some(ts.to_rfc3339()),
        boot_type,
        is_degraded: post_ms > 20_000,
        degradation: None,
        firmware_ms: Some(4_200),
        phases: BootPhaseBreakdown {
            firmware_ms: Some(4_200),
            hiber_read_ms: None,
            kernel_init_ms: Some(1_100),
            driver_init_ms: Some(2_300),
            devices_init_ms: Some(900),
            prefetch_init_ms: Some(600),
            smss_init_ms: Some(700),
            winlogon_init_ms: Some(1_200),
            explorer_init_ms: Some(2_100),
            shell_startup_ms: Some(1_800),
            main_path_ms: main_ms,
            post_boot_ms: post_ms,
            total_ms,
            user_logon_wait_ms: 0,
        },
        startup_apps_count: 2,
    }
}

fn make_host() -> (InMemoryHost, BootRecord, BootRecord) {
    let t1 = Utc.with_ymd_and_hms(2026, 12, 20, 8, 0, 0).unwrap();
    let t2 = Utc.with_ymd_and_hms(2026, 12, 21, 8, 0, 0).unwrap();
    let b1 = make_boot(t1, BootType::Cold, 14_000, 18_000);
    let b2 = make_boot(t2, BootType::Cold, 13_500, 12_000);

    let slowdown = SlowdownItem {
        boot_start_raw: b1.boot_start_raw.clone().unwrap(),
        event_id: 101,
        kind: SlowdownKind::App,
        placement: SlowdownPlacement::Unknown,
        name: "ChatApp.exe".to_string(),
        friendly_name: Some("Chat App".to_string()),
        display_name: "Chat App (ChatApp.exe)".to_string(),
        total_ms: 4_500,
        degradation_ms: 3_100,
    };

    let toggleable = StartupItem {
        id: "run:chatapp".to_string(),
        name: "Chat App".to_string(),
        source_kind: StartupSourceKind::RegistryRun,
        tier: StartupTier::Default,
        scope: StartupScope::CurrentUser,
        state: StartupState::Enabled,
        control_capability: ControlCapability::Toggleable,
        location: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run".to_string(),
        command: r#""C:\Apps\ChatApp.exe" --minimized"#.to_string(),
        executable_path: Some(r"C:\Apps\ChatApp.exe".to_string()),
        exists: Some(true),
        publisher: Some("Example".to_string()),
        description: None,
        triggers: vec![StartupTrigger::Logon],
        requires_elevation: false,
        observed_delay_ms: None,
        observed_launch_ms: None,
    };

    let protected = StartupItem {
        id: "svc:defender".to_string(),
        name: "Security Service".to_string(),
        source_kind: StartupSourceKind::WindowsService,
        tier: StartupTier::Advanced,
        scope: StartupScope::Machine,
        state: StartupState::Enabled,
        control_capability: ControlCapability::SystemProtected,
        location: r"HKLM\SYSTEM\CurrentControlSet\Services\SecSvc".to_string(),
        command: r"C:\Windows\System32\secsvc.exe".to_string(),
        executable_path: Some(r"C:\Windows\System32\secsvc.exe".to_string()),
        exists: Some(true),
        publisher: Some("OS".to_string()),
        description: None,
        triggers: vec![StartupTrigger::Boot],
        requires_elevation: true,
        observed_delay_ms: None,
        observed_launch_ms: None,
    };

    let inventory = StartupInventory {
        scanned_at_utc: t1,
        include_advanced: true,
        sources: vec![
            StartupSourceResult {
                source_id: "registry_run".to_string(),
                source_kind: StartupSourceKind::RegistryRun,
                tier: StartupTier::Default,
                status: CoverageStatus::Complete,
                items: vec![toggleable.clone()],
                error_message: None,
            },
            StartupSourceResult {
                source_id: "windows_service".to_string(),
                source_kind: StartupSourceKind::WindowsService,
                tier: StartupTier::Advanced,
                status: CoverageStatus::Complete,
                items: vec![protected.clone()],
                error_message: None,
            },
        ],
        items: vec![toggleable, protected],
    };

    let host = InMemoryHost::new()
        .with_current_boot(CurrentBootInfo {
            last_boot_utc: t2 + Duration::hours(2),
            firmware_ms: Some(4_200),
            current_user_sid: "S-1-5-21-1001".to_string(),
        })
        .with_boot_events(BootEventRead::ok(vec![b1.clone(), b2.clone()]))
        .with_slowdowns(BootEventRead::ok(vec![slowdown]))
        .with_inventory(inventory)
        .with_acl_status(AclStatus {
            state: AclState::NotGranted,
            backup_exists: false,
            message: None,
        });

    (host, b1, b2)
}

fn fast_post_config() -> PostRunConfig {
    PostRunConfig {
        initial_delay: StdDuration::ZERO,
        poll_interval: StdDuration::ZERO,
        max_attempts: 2,
        settle_duration: StdDuration::ZERO,
    }
}

#[test]
fn overview_detail_ranking_and_export_round_trip() {
    let (host, b1, b2) = make_host();
    let app = BootTimeApp::new(
        host,
        HistoryStore::open_in_memory().unwrap(),
        AppPaths {
            db_path: "/tmp/history.db".to_string(),
            ..AppPaths::default()
        },
    );

    let overview = app.get_boot_overview().unwrap();
    assert!(overview.pending_current_boot);
    assert_eq!(overview.firmware_ms, Some(4_200));
    assert_eq!(overview.stats.boot_count, 2);
    assert_eq!(overview.db_path, "/tmp/history.db");

    let boots = app.list_boots(Some(5), SyncPolicy::SyncBeforeRead).unwrap();
    assert_eq!(boots.len(), 2);
    assert_eq!(boots[0].boot_id, b2.boot_id);

    let detail = app
        .get_boot_detail(Some(&b1.boot_id), SyncPolicy::CacheFirst)
        .unwrap();
    assert_eq!(detail.slowdowns.len(), 1);
    assert!(detail.attribution.is_some());
    assert!(!detail.phases.is_empty());

    let ranking = app.get_slowdown_ranking(Some(10), Some(5)).unwrap();
    assert_eq!(ranking.len(), 1);
    assert_eq!(
        ranking[0].linked_startup_item_id.as_deref(),
        Some("run:chatapp")
    );

    let exported = app.export_history_json(SyncPolicy::CacheFirst).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&exported).unwrap();
    assert_eq!(parsed["stats"]["boot_count"], 2);
    assert_eq!(parsed["boots"].as_array().unwrap().len(), 2);
}

#[test]
fn toggle_refuses_protected_records_baseline_and_updates_cached_inventory() {
    let (host, b1, b2) = make_host();
    let app = BootTimeApp::in_memory(host).unwrap();

    // Sync telemetry first so toggle cache write-back also correlates observed slowdown delay.
    app.sync_telemetry(10).unwrap();

    let refused = app.toggle_startup_item("svc:defender", false, None);
    assert!(matches!(refused, Err(AppError::Refused(_))));

    let result = app
        .toggle_startup_item("run:chatapp", false, Some("test disable".to_string()))
        .unwrap();
    assert!(result.outcome.verified);
    assert_eq!(result.baseline.startup_item_id, "run:chatapp");
    assert_eq!(app.list_change_history(Some(10)).unwrap().len(), 1);

    // Cached dashboard immediately reflects the post-toggle inventory (fixes CLI cache drift).
    let cached = app.get_cached_dashboard().unwrap();
    let cached_chat = cached
        .inventory
        .as_ref()
        .unwrap()
        .items
        .iter()
        .find(|i| i.id == "run:chatapp")
        .unwrap();
    assert_eq!(cached_chat.state, StartupState::Disabled);
    assert_eq!(cached_chat.observed_delay_ms, Some(3_100));

    let cmp = app
        .compare_boots(
            Some(&b1.boot_id),
            Some(&b2.boot_id),
            None,
            None,
            SyncPolicy::CacheFirst,
        )
        .unwrap();
    assert_eq!(cmp.before_boot_count, 1);
    assert_eq!(cmp.after_boot_count, 1);
}

#[test]
fn sync_policy_distinguishes_cache_first_from_sync_before_read() {
    let t1 = Utc.with_ymd_and_hms(2026, 12, 20, 8, 0, 0).unwrap();
    let t2 = Utc.with_ymd_and_hms(2026, 12, 21, 8, 0, 0).unwrap();
    let b1 = make_boot(t1, BootType::Cold, 14_000, 12_000);
    let b2 = make_boot(t2, BootType::Cold, 13_000, 10_000);

    // Seed SQLite with only `b1`, while host has newer `b2`.
    let store = HistoryStore::open_in_memory().unwrap();
    store.upsert_boot(&b1).unwrap();
    let host =
        InMemoryHost::new().with_boot_events(BootEventRead::ok(vec![b1.clone(), b2.clone()]));
    let app = BootTimeApp::new(host, store, AppPaths::default());

    // CacheFirst returns archived `b1` without syncing `b2`.
    let cached_detail = app.get_boot_detail(None, SyncPolicy::CacheFirst).unwrap();
    assert_eq!(cached_detail.boot.boot_id, b1.boot_id);

    // SyncBeforeRead syncs host telemetry first and sees newer `b2`.
    let fresh_detail = app
        .get_boot_detail(None, SyncPolicy::SyncBeforeRead)
        .unwrap();
    assert_eq!(fresh_detail.boot.boot_id, b2.boot_id);
}

#[test]
fn acl_and_mcp_config_work_offline() {
    let (host, _, _) = make_host();
    let app = BootTimeApp::in_memory(host).unwrap();

    assert_eq!(app.get_acl_status().unwrap().state, AclState::NotGranted);
    assert_eq!(app.grant_acl().unwrap().state, AclState::Granted);
    assert_eq!(
        app.get_cached_dashboard()
            .unwrap()
            .overview
            .acl
            .unwrap()
            .state,
        AclState::Granted
    );
    assert_eq!(app.restore_acl().unwrap().state, AclState::NotGranted);
    assert_eq!(
        app.get_cached_dashboard()
            .unwrap()
            .overview
            .acl
            .unwrap()
            .state,
        AclState::NotGranted
    );

    let cfg = build_mcp_config(None).unwrap();
    assert_eq!(cfg.command, "boottime");
    assert_eq!(cfg.args, vec!["--mcp"]);
    assert_eq!(cfg.tools.len(), 7);
    let parsed: serde_json::Value = serde_json::from_str(&cfg.json_config).unwrap();
    assert_eq!(parsed["mcpServers"]["boottime"]["command"], "boottime");

    // Ensure root BootTime.exe alone falls back to "boottime", while bin/boottime.exe is resolved.
    let tmp = std::env::temp_dir().join(format!(
        "boottime-app-mcp-cfg-test-{}-{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(tmp.join("BootTime.exe"), b"gui").unwrap();
    let cfg_root_only = build_mcp_config(Some(&tmp)).unwrap();
    assert_eq!(cfg_root_only.command, "boottime");

    let bin_dir = tmp.join("bin");
    std::fs::create_dir_all(&bin_dir).unwrap();
    let cli_path = bin_dir.join("boottime.exe");
    std::fs::write(&cli_path, b"cli").unwrap();
    let cfg_with_bin = build_mcp_config(Some(&tmp)).unwrap();
    assert_eq!(cfg_with_bin.command, cli_path.to_string_lossy().as_ref());
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn background_settings_notifications_identity_and_uri_guard_work_offline() {
    let (host, _, _) = make_host();
    let app = BootTimeApp::new(
        host,
        HistoryStore::open_in_memory().unwrap(),
        AppPaths {
            exe_path: r"C:\Apps\BootTime.exe".to_string(),
            ..AppPaths::default()
        },
    );

    let initial = app.get_background_settings().unwrap();
    assert!(!initial.startup_task_enabled);
    assert!(initial.post_boot_notify_enabled);
    assert!(!initial.effective_post_boot_notify);

    let enabled = app.set_startup_task_enabled(true).unwrap();
    assert!(enabled.startup_task_enabled);
    assert!(enabled.effective_post_boot_notify);
    assert!(enabled.windows_app_identity_registered);

    let notify_off = app.set_post_boot_notify_enabled(false).unwrap();
    assert!(notify_off.startup_task_enabled);
    assert!(!notify_off.post_boot_notify_enabled);
    assert!(!notify_off.effective_post_boot_notify);

    app.set_post_boot_notify_enabled(true).unwrap();
    let hib_on = app.set_hibernate_notify_enabled(true).unwrap();
    assert!(hib_on.hibernate_notify_enabled);
    assert!(hib_on.effective_hibernate_notify);
    assert_eq!(
        hib_on.hibernate_task_registration,
        StartupRegistrationState::Enabled
    );

    let parent_off = app.set_startup_task_enabled(false).unwrap();
    assert!(!parent_off.startup_task_enabled);
    assert!(parent_off.post_boot_notify_enabled);
    assert!(!parent_off.effective_post_boot_notify);
    assert!(parent_off.hibernate_notify_enabled);
    assert!(!parent_off.effective_hibernate_notify);
    assert_eq!(
        parent_off.hibernate_task_registration,
        StartupRegistrationState::NotRegistered
    );

    // Re-enabling parent restores the scheduled task automatically when preference is true.
    let parent_restored = app.set_startup_task_enabled(true).unwrap();
    assert!(parent_restored.effective_hibernate_notify);
    let hib_off = app.set_hibernate_notify_enabled(false).unwrap();
    assert!(!hib_off.hibernate_notify_enabled);
    assert!(!hib_off.effective_hibernate_notify);
    assert_eq!(
        hib_off.hibernate_task_registration,
        StartupRegistrationState::NotRegistered
    );
    let _ = app.set_startup_task_enabled(false).unwrap();

    assert!(app.set_preferred_language("   ").is_err());
    app.set_preferred_language("zh-CN").unwrap();

    let repaired = app.repair_windows_identity().unwrap();
    assert!(repaired.windows_app_identity_registered);

    // Test notification with real boots from host.
    app.send_test_boot_notification(None, true).unwrap();
    assert_eq!(app.host().sent_notifications().len(), 1);
    assert!(app.host().sent_notifications()[0]
        .title
        .contains("开机完成"));

    // Test notification with empty store falls back to sample record when enabled (GUI)
    // and returns NotFound when disabled (CLI).
    let empty_app = BootTimeApp::in_memory(InMemoryHost::new()).unwrap();
    assert!(matches!(
        empty_app.send_test_boot_notification(Some("en-US"), false),
        Err(AppError::NotFound(_))
    ));
    empty_app
        .send_test_boot_notification(Some("en-US"), true)
        .unwrap();
    assert_eq!(empty_app.host().sent_notifications().len(), 1);
    assert!(empty_app.host().sent_notifications()[0]
        .title
        .contains("Boot complete"));

    // URI allowlist.
    assert!(app.open_windows_settings("ms-settings:startupapps").is_ok());
    assert!(app
        .open_windows_settings("ms-settings:notifications")
        .is_ok());
    assert!(app.open_windows_settings("ms-settings:colors").is_ok());
    assert!(app
        .open_windows_settings("ms-settings:easeofaccess-visualeffects")
        .is_ok());
    assert!(app.open_windows_settings("https://example.com").is_err());
    assert_eq!(app.host().opened_settings_uris().len(), 4);

    // System appearance (Windows 10 hidden vs Windows 11 synced).
    assert!(!app.get_system_appearance().supports_system_accent);
    let win11_app = BootTimeApp::in_memory(InMemoryHost::new().with_system_appearance(
        SystemAppearance {
            supports_system_accent: true,
            supports_mica: true,
            windows_build: Some(22631),
            accent_hex: Some("#6b69d6".to_string()),
            accent_light_hex: Some("#5452b8".to_string()),
            accent_dark_hex: Some("#9c9aff".to_string()),
            transparency_enabled: Some(true),
            always_show_scrollbars: Some(false),
        },
    ))
    .unwrap();
    let win11 = win11_app.get_system_appearance();
    assert!(win11.supports_system_accent);
    assert!(win11.supports_mica);
    assert_eq!(win11.accent_hex.as_deref(), Some("#6b69d6"));
    assert_eq!(win11.transparency_enabled, Some(true));
    assert_eq!(win11.always_show_scrollbars, Some(false));
}

#[test]
fn update_workflows_and_external_url_allowlist_work_offline() {
    let release = ReleaseInfo {
        tag_name: "v3.5.0".to_string(),
        version: "3.5.0".to_string(),
        name: "BootTime 3.5.0".to_string(),
        body: "## Highlights\n- New updater".to_string(),
        localized_notes: Default::default(),
        html_url: "https://github.com/uGoSPA/BootTime/releases/tag/v3.5.0".to_string(),
        published_at: Some("2026-12-30T08:00:00Z".to_string()),
        prerelease: false,
        assets: vec![
            ReleaseAsset {
                name: "BootTime_3.5.0_x64-setup.exe".to_string(),
                download_url: "https://github.com/uGoSPA/BootTime/releases/download/v3.5.0/BootTime_3.5.0_x64-setup.exe".to_string(),
                size: 9_000_000,
            },
            ReleaseAsset {
                name: "BootTime_3.5.0_x64-portable.zip".to_string(),
                download_url: "https://github.com/uGoSPA/BootTime/releases/download/v3.5.0/BootTime_3.5.0_x64-portable.zip".to_string(),
                size: 8_000_000,
            },
            ReleaseAsset {
                name: "BootTime_3.5.0_arm64-setup.exe".to_string(),
                download_url: "https://github.com/uGoSPA/BootTime/releases/download/v3.5.0/BootTime_3.5.0_arm64-setup.exe".to_string(),
                size: 9_000_000,
            },
            ReleaseAsset {
                name: "BootTime_3.5.0_arm64-portable.zip".to_string(),
                download_url: "https://github.com/uGoSPA/BootTime/releases/download/v3.5.0/BootTime_3.5.0_arm64-portable.zip".to_string(),
                size: 8_000_000,
            },
            ReleaseAsset {
                name: "SHA256SUMS.txt".to_string(),
                download_url: "https://github.com/uGoSPA/BootTime/releases/download/v3.5.0/SHA256SUMS.txt".to_string(),
                size: 512,
            },
        ],
    };

    let tmp = std::env::temp_dir().join(format!(
        "boottime-app-upd-{}-{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    std::fs::create_dir_all(&tmp).unwrap();
    let gui_exe = tmp.join("BootTime.exe");
    std::fs::write(&gui_exe, b"gui").unwrap();

    let app = BootTimeApp::new(
        InMemoryHost::new().with_latest_release(release.clone()),
        HistoryStore::open_in_memory().unwrap(),
        AppPaths {
            exe_path: gui_exe.to_string_lossy().into_owned(),
            app_version: "3.4.0".to_string(),
            ..AppPaths::default()
        },
    );

    let s_portable = app.get_update_settings(true).unwrap();
    assert_eq!(s_portable.edition, InstallEdition::FullPortable);
    assert!(s_portable.auto_check_updates);
    assert!(!s_portable.include_prereleases);

    std::fs::write(tmp.join("uninstall.exe"), b"u").unwrap();
    let s_nsis = app.get_update_settings(true).unwrap();
    assert_eq!(s_nsis.edition, InstallEdition::FullInstalled);

    let check = app.check_for_updates(true, None, None).unwrap();
    assert!(check.update_available);
    assert!(check.should_notify);
    assert!(app
        .get_update_settings(true)
        .unwrap()
        .last_checked_utc
        .is_some());

    let skipped = app
        .skip_update_version(true, Some("v3.5.0".to_string()))
        .unwrap();
    assert_eq!(skipped.skipped_version.as_deref(), Some("3.5.0"));
    let check_skipped = app.check_for_updates(true, None, None).unwrap();
    assert!(check_skipped.is_skipped);
    assert!(!check_skipped.should_notify);

    let off = app.set_auto_check_updates(true, false).unwrap();
    assert!(!off.auto_check_updates);

    let beta_rel = ReleaseInfo {
        tag_name: "v4.0.0-beta2".to_string(),
        version: "4.0.0-beta2".to_string(),
        name: "BootTime 4.0.0-beta2".to_string(),
        prerelease: true,
        ..release.clone()
    };
    let beta_app = BootTimeApp::new(
        InMemoryHost::new()
            .with_latest_release(release.clone())
            .with_prerelease_release(beta_rel),
        HistoryStore::open_in_memory().unwrap(),
        AppPaths {
            exe_path: gui_exe.to_string_lossy().into_owned(),
            app_version: "3.4.0".to_string(),
            ..AppPaths::default()
        },
    );
    let default_check = beta_app.check_for_updates(true, None, None).unwrap();
    assert_eq!(
        default_check.latest.as_ref().map(|r| r.version.as_str()),
        Some("3.5.0")
    );
    assert_eq!(beta_app.host().fetched_include_prereleases(), vec![false]);

    let beta_on = beta_app.set_include_prereleases(true, true).unwrap();
    assert!(beta_on.include_prereleases);
    let beta_check = beta_app.check_for_updates(true, None, None).unwrap();
    assert_eq!(
        beta_check.latest.as_ref().map(|r| r.version.as_str()),
        Some("4.0.0-beta2")
    );
    assert_eq!(beta_check.latest.as_ref().map(|r| r.prerelease), Some(true));
    assert_eq!(
        beta_app.host().fetched_include_prereleases(),
        vec![false, true]
    );

    let beta_off = beta_app.set_include_prereleases(true, false).unwrap();
    assert!(!beta_off.include_prereleases);
    let back_to_stable = beta_app.check_for_updates(true, None, None).unwrap();
    assert_eq!(
        back_to_stable.latest.as_ref().map(|r| r.version.as_str()),
        Some("3.5.0")
    );

    let mut stages = Vec::new();
    let outcome = app
        .apply_update_with_progress(true, &release, None, &mut |p| {
            stages.push(p.stage);
        })
        .unwrap();
    assert!(outcome.requires_restart);
    assert_eq!(outcome.applied_version, "3.5.0");
    assert_eq!(app.host().applied_updates().len(), 1);
    assert_eq!(stages.first(), Some(&UpdateProgressStage::Preparing));
    assert_eq!(stages.last(), Some(&UpdateProgressStage::Completed));
    assert!(stages.contains(&UpdateProgressStage::DownloadingAsset));
    assert!(stages.contains(&UpdateProgressStage::Launching));

    assert!(app
        .open_external_url("https://github.com/uGoSPA/BootTime/releases")
        .is_ok());
    assert!(app.open_external_url("https://example.com").is_err());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn admin_launch_and_wpn_repair_work_offline() {
    let app = BootTimeApp::new(
        InMemoryHost::new(),
        HistoryStore::open_in_memory().unwrap(),
        AppPaths {
            exe_path: r"C:\Apps\BootTime.exe".to_string(),
            ..AppPaths::default()
        },
    );

    let s_default = app.get_background_settings().unwrap();
    assert!(!s_default.is_elevated);
    assert!(!s_default.always_run_as_admin);

    let s_enabled = app.set_always_run_as_admin(true).unwrap();
    assert!(s_enabled.always_run_as_admin);

    let s_repaired = app.repair_windows_identity().unwrap();
    assert!(s_repaired.windows_app_identity_registered);
    assert_eq!(app.host().wpn_prime_count(), 1);

    let launched = app.relaunch_as_admin().unwrap();
    assert!(launched);
    assert_eq!(
        app.host().relaunch_admin_calls(),
        vec![(r"C:\Apps\BootTime.exe".to_string(), Vec::new())]
    );

    let elevated_app = BootTimeApp::in_memory(InMemoryHost::new().with_elevated(true)).unwrap();
    assert!(!elevated_app.relaunch_as_admin().unwrap());
    assert!(elevated_app.host().relaunch_admin_calls().is_empty());

    let cancelled_app =
        BootTimeApp::in_memory(InMemoryHost::new().with_relaunch_admin_error("UAC cancelled"))
            .unwrap();
    let err = cancelled_app.relaunch_as_admin().unwrap_err();
    assert!(err.to_string().contains("UAC cancelled"));
}

#[test]
fn cached_and_live_dashboard_round_trip_without_polluting_snapshots() {
    let b1 = make_boot(
        Utc.with_ymd_and_hms(2026, 12, 30, 8, 0, 0).unwrap(),
        BootType::Cold,
        12_000,
        10_000,
    );
    let inv = StartupInventory {
        scanned_at_utc: b1.recorded_at_utc,
        include_advanced: true,
        sources: Vec::new(),
        items: Vec::new(),
    };
    let host = InMemoryHost::new()
        .with_boot_events(BootEventRead::ok(vec![b1]))
        .with_inventory(inv);
    let app = BootTimeApp::new(
        host,
        HistoryStore::open_in_memory().unwrap(),
        AppPaths {
            db_path: "test.db".to_string(),
            ..AppPaths::default()
        },
    );

    let empty = app.get_cached_dashboard().unwrap();
    assert!(empty.from_cache);
    assert!(!empty.has_cached_data);
    assert!(empty.boots.is_empty());

    let mut stages = Vec::new();
    let live = app
        .refresh_live_dashboard(&mut |p| {
            stages.push(p.stage);
        })
        .unwrap();
    assert_eq!(
        stages,
        vec![
            "opening_db",
            "checking_access",
            "reading_telemetry",
            "scanning_startup",
            "correlating",
            "ready",
        ]
    );
    assert!(!live.from_cache);
    assert!(live.has_cached_data);
    assert_eq!(live.boots.len(), 1);
    assert_eq!(live.overview.stats.snapshot_count, 0);
    assert!(live.inventory.as_ref().is_some_and(|i| i.include_advanced));

    let cached = app.get_cached_dashboard().unwrap();
    assert!(cached.from_cache);
    assert!(cached.has_cached_data);
    assert_eq!(cached.boots.len(), 1);
    assert!(cached
        .inventory
        .as_ref()
        .is_some_and(|i| i.include_advanced));
}

#[test]
fn export_history_and_logs_write_valid_files_and_avoid_overwrite() {
    let (host, _, _) = make_host();
    let app = BootTimeApp::in_memory(host).unwrap();
    let dir = std::env::temp_dir().join(format!(
        "boottime-app-export-test-{}-{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let first = app
        .export_history_to_dir(
            SyncPolicy::CacheFirst,
            &dir,
            "boottime-history-20261230-120000",
        )
        .unwrap();
    assert_eq!(first.file_name, "boottime-history-20261230-120000.json");
    assert_eq!(first.boot_count, 2);
    let content = std::fs::read_to_string(&first.path).unwrap();
    assert_eq!(content.len(), first.bytes);
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert_eq!(
        parsed["format_version"].as_u64(),
        Some(u64::from(LATEST_ARCHIVE_FORMAT_VERSION))
    );
    assert_eq!(parsed["boots"].as_array().unwrap().len(), 2);
    assert!(parsed["attributions_by_boot"].is_object());
    assert!(parsed["startup_snapshots"].is_array());

    let second = app
        .export_history_to_dir(
            SyncPolicy::CacheFirst,
            &dir,
            "boottime-history-20261230-120000",
        )
        .unwrap();
    assert_eq!(second.file_name, "boottime-history-20261230-120000-2.json");
    assert_ne!(first.path, second.path);

    assert!(app.reveal_exported_file(&first.path).is_ok());
    assert!(app
        .reveal_exported_file(&dir.join("evil.txt").to_string_lossy())
        .is_err());

    let log_path = dir.join("boottime.log");
    boottime_storage::append_log_to(&log_path, "info", "test", "hello diagnostic");
    let exported_log = export_logs_to_dir(
        &log_path,
        &dir,
        "boottime-logs-20261230-120000",
        "3.8.0",
        false,
    )
    .unwrap();
    assert_eq!(exported_log.file_name, "boottime-logs-20261230-120000.log");
    assert!(exported_log.bytes > 0);
    assert!(exported_log.line_count >= 6);
    let log_content = std::fs::read_to_string(&exported_log.path).unwrap();
    assert!(log_content.contains("Version: v3.8.0"));
    assert!(log_content.contains("hello diagnostic"));
    assert!(app.reveal_exported_file(&exported_log.path).is_ok());
    assert_eq!(
        app.host().revealed_files(),
        vec![first.path.clone(), exported_log.path.clone()]
    );

    let picked = app
        .host()
        .pick_history_import_file(None, "Import", "JSON")
        .unwrap();
    assert!(picked.is_none());

    let bounded = app.read_history_import_file_bounded(std::path::Path::new(&first.path));
    assert!(bounded.is_ok());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn startup_items_correlate_slowdowns_from_recent_older_boots_matching_ranking() {
    let older_boot = make_boot(
        Utc.with_ymd_and_hms(2026, 12, 28, 19, 57, 58).unwrap(),
        BootType::Cold,
        25_000,
        30_000,
    );
    let latest_boot = make_boot(
        Utc.with_ymd_and_hms(2026, 12, 30, 14, 6, 55).unwrap(),
        BootType::Cold,
        20_000,
        18_000,
    );

    let clip_slowdown = SlowdownItem {
        boot_start_raw: older_boot.boot_start_raw.clone().unwrap(),
        event_id: 101,
        kind: SlowdownKind::App,
        placement: SlowdownPlacement::Unknown,
        name: "ClipRenew.exe".to_string(),
        friendly_name: Some("Acquire License From Store".to_string()),
        display_name: "Acquire License From Store (ClipRenew.exe)".to_string(),
        total_ms: 25_400,
        degradation_ms: 20_400,
    };

    let clip_item = StartupItem {
        id: "task:cliprenew".to_string(),
        name: "ClipRenew".to_string(),
        publisher: Some("Microsoft".to_string()),
        description: None,
        source_kind: StartupSourceKind::ScheduledTask,
        location: r"\Microsoft\Windows\Clip\ClipRenew".to_string(),
        scope: StartupScope::Machine,
        tier: StartupTier::Advanced,
        state: StartupState::Enabled,
        triggers: vec![StartupTrigger::Logon],
        command: r"C:\Windows\System32\ClipRenew.exe".to_string(),
        executable_path: Some(r"C:\Windows\System32\ClipRenew.exe".to_string()),
        exists: Some(true),
        control_capability: ControlCapability::ElevationRequired,
        requires_elevation: true,
        observed_delay_ms: None,
        observed_launch_ms: None,
    };

    let inv = StartupInventory {
        scanned_at_utc: latest_boot.recorded_at_utc,
        include_advanced: true,
        sources: Vec::new(),
        items: vec![clip_item],
    };

    let host = InMemoryHost::new()
        .with_boot_events(BootEventRead::ok(vec![latest_boot, older_boot]))
        .with_slowdowns(BootEventRead::ok(vec![clip_slowdown]))
        .with_inventory(inv);
    let app = BootTimeApp::in_memory(host).unwrap();

    let live = app.refresh_live_dashboard(&mut |_| {}).unwrap();
    assert_eq!(live.ranking.len(), 1);
    assert_eq!(
        live.ranking[0].linked_startup_item_id.as_deref(),
        Some("task:cliprenew")
    );
    let live_clip = live
        .inventory
        .as_ref()
        .unwrap()
        .items
        .iter()
        .find(|i| i.id == "task:cliprenew")
        .unwrap();
    assert_eq!(live_clip.observed_delay_ms, Some(20_400));

    let listed = app.list_startup_items(true).unwrap();
    let listed_clip = listed
        .items
        .iter()
        .find(|i| i.id == "task:cliprenew")
        .unwrap();
    assert_eq!(listed_clip.observed_delay_ms, Some(20_400));

    let cached = app.get_cached_dashboard().unwrap();
    let cached_clip = cached
        .inventory
        .as_ref()
        .unwrap()
        .items
        .iter()
        .find(|i| i.id == "task:cliprenew")
        .unwrap();
    assert_eq!(cached_clip.observed_delay_ms, Some(20_400));
}

#[test]
fn register_defaults_enables_fresh_and_preserves_disabled_on_upgrade() {
    let fresh = BootTimeApp::in_memory(InMemoryHost::new()).unwrap();
    fresh.register_defaults().unwrap();
    assert_eq!(
        fresh.host().query_startup_registration().0,
        StartupRegistrationState::Enabled
    );
    assert!(fresh.host().query_notification_integration().0);
    assert_eq!(fresh.host().wpn_prime_count(), 1);

    let disabled_host = InMemoryHost::new().with_startup_registration(
        StartupRegistrationState::Disabled,
        Some(r#""C:\Old\BootTime.exe" --post-boot"#.to_string()),
    );
    let disabled = BootTimeApp::in_memory(disabled_host).unwrap();
    disabled.register_defaults().unwrap();
    assert_eq!(
        disabled.host().query_startup_registration().0,
        StartupRegistrationState::Disabled
    );
    assert!(disabled.host().query_notification_integration().0);
}

#[test]
fn post_boot_worker_sends_once_deduplicates_and_respects_preferences() {
    let b1 = make_boot(
        Utc.with_ymd_and_hms(2026, 12, 29, 8, 0, 0).unwrap(),
        BootType::Cold,
        15_000,
        5_000,
    );
    let b2 = make_boot(
        Utc.with_ymd_and_hms(2026, 12, 29, 10, 0, 0).unwrap(),
        BootType::Cold,
        11_000,
        5_000,
    );
    let host = InMemoryHost::new()
        .with_boot_events(BootEventRead::ok(vec![b1, b2.clone()]))
        .with_current_boot(CurrentBootInfo {
            last_boot_utc: b2.boot_start_utc,
            firmware_ms: Some(4_000),
            current_user_sid: "S-1-5-21-1".to_string(),
        });
    let app = BootTimeApp::in_memory(host).unwrap();
    app.set_preferred_language("zh-CN").unwrap();

    let sent = app
        .run_post_run_worker(PostRunMode::Boot, fast_post_config())
        .unwrap();
    assert!(sent);
    assert_eq!(app.host().sent_notifications().len(), 1);
    assert!(app.host().sent_notifications()[0]
        .title
        .contains("开机完成"));
    assert_eq!(
        app.get_background_settings()
            .unwrap()
            .last_notified_boot_id
            .as_deref(),
        Some(b2.boot_id.as_str())
    );

    // Second run for the same boot_id must NOT re-send.
    assert!(!app
        .run_post_run_worker(PostRunMode::Boot, fast_post_config())
        .unwrap());
    assert_eq!(app.host().sent_notifications().len(), 1);

    // When notify preference is disabled, new boot records are synced but not toasted.
    let b3 = make_boot(
        Utc.with_ymd_and_hms(2026, 12, 29, 12, 0, 0).unwrap(),
        BootType::Cold,
        10_000,
        5_000,
    );
    let host_b3 = InMemoryHost::new()
        .with_boot_events(BootEventRead::ok(vec![b3.clone()]))
        .with_current_boot(CurrentBootInfo {
            last_boot_utc: b3.boot_start_utc,
            firmware_ms: Some(4_000),
            current_user_sid: "S-1-5-21-1".to_string(),
        });
    let app_b3 = BootTimeApp::in_memory(host_b3).unwrap();
    app_b3.set_post_boot_notify_enabled(false).unwrap();
    assert!(!app_b3
        .run_post_run_worker(PostRunMode::Boot, fast_post_config())
        .unwrap());
    assert!(app_b3.host().sent_notifications().is_empty());
    assert_eq!(app_b3.get_cached_dashboard().unwrap().boots.len(), 1);
}

#[test]
fn post_boot_worker_exits_early_on_access_denied() {
    let host = InMemoryHost::new().with_boot_events(BootEventRead::access_denied("denied"));
    let app = BootTimeApp::in_memory(host).unwrap();
    assert!(!app
        .run_post_run_worker(PostRunMode::Boot, fast_post_config())
        .unwrap());
    assert!(app
        .get_background_settings()
        .unwrap()
        .last_post_boot_run_utc
        .is_some());
}

#[test]
fn post_resume_worker_notifies_hibernate_and_respects_parent_and_opt_in() {
    let mut hib = make_boot(
        Utc.with_ymd_and_hms(2026, 12, 29, 14, 0, 0).unwrap(),
        BootType::Hibernate,
        5_300,
        0,
    );
    hib.phases.hiber_read_ms = Some(2_600);

    let host = InMemoryHost::new()
        .with_startup_registration(
            StartupRegistrationState::Enabled,
            Some(r#""C:\Apps\BootTime.exe" --post-boot"#.to_string()),
        )
        .with_boot_events(BootEventRead::ok(vec![hib.clone()]))
        .with_current_boot(CurrentBootInfo {
            last_boot_utc: hib.boot_start_utc + Duration::seconds(2),
            firmware_ms: Some(2_880),
            current_user_sid: "S-1-5-21-1".to_string(),
        });
    let app = BootTimeApp::in_memory(host).unwrap();
    app.set_preferred_language("zh-CN").unwrap();

    // Opt-in is false by default -> does not send.
    assert!(!app
        .run_post_run_worker(PostRunMode::HibernateResume, fast_post_config())
        .unwrap());
    assert!(app.host().sent_notifications().is_empty());

    // Enable opt-in -> sends Hibernate resume Toast once, then deduplicates.
    app.set_hibernate_notify_enabled(true).unwrap();
    assert!(app
        .run_post_run_worker(PostRunMode::HibernateResume, fast_post_config())
        .unwrap());
    assert_eq!(app.host().sent_notifications().len(), 1);
    assert!(app.host().sent_notifications()[0]
        .title
        .contains("休眠恢复完成"));
    assert!(app.host().sent_notifications()[0]
        .summary_line
        .contains("休眠读取"));

    // Second invocation deduplicates.
    assert!(!app
        .run_post_run_worker(PostRunMode::HibernateResume, fast_post_config())
        .unwrap());
    assert_eq!(app.host().sent_notifications().len(), 1);

    // Parent disabled -> exits early even if opt-in is true.
    let paused_host = InMemoryHost::new()
        .with_startup_registration(StartupRegistrationState::Disabled, None)
        .with_boot_events(BootEventRead::ok(vec![make_boot(
            Utc.with_ymd_and_hms(2026, 12, 29, 15, 0, 0).unwrap(),
            BootType::Hibernate,
            4_800,
            0,
        )]));
    let paused_app = BootTimeApp::in_memory(paused_host).unwrap();
    paused_app.set_hibernate_notify_enabled(true).unwrap();
    assert!(!paused_app
        .run_post_run_worker(PostRunMode::HibernateResume, fast_post_config())
        .unwrap());
    assert!(paused_app.host().sent_notifications().is_empty());
}

#[test]
fn should_auto_elevate_respects_flags_and_elevation_state() {
    assert!(should_auto_elevate(true, false, &[]));
    assert!(should_auto_elevate(
        true,
        false,
        &["boottime://boot/latest".to_string()]
    ));
    assert!(!should_auto_elevate(false, false, &[]));
    assert!(!should_auto_elevate(true, true, &[]));
    assert!(!should_auto_elevate(
        true,
        false,
        &["--no-auto-elevate".to_string()]
    ));
    assert!(!should_auto_elevate(
        true,
        false,
        &["--post-boot".to_string()]
    ));
    assert!(!should_auto_elevate(
        true,
        false,
        &["--post-resume".to_string()]
    ));
    assert!(!should_auto_elevate(
        true,
        false,
        &["--register-defaults".to_string()]
    ));
    assert!(!should_auto_elevate(
        true,
        false,
        &["--unregister-app".to_string()]
    ));
}

#[test]
fn export_plan_and_apply_history_import_round_trip_across_apps() {
    let (host1, b1, b2) = make_host();
    let app1 = BootTimeApp::in_memory(host1).unwrap();
    // Toggle a startup item so app1 holds boots, slowdowns, attributions, baselines, and 2 snapshots.
    let toggle = app1
        .toggle_startup_item("run:chatapp", false, Some("disable for test".into()))
        .unwrap();

    let dir = std::env::temp_dir().join(format!(
        "boottime-app-import-test-{}-{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let exported = app1
        .export_history_to_dir(
            SyncPolicy::SyncBeforeRead,
            &dir,
            "boottime-history-roundtrip",
        )
        .unwrap();
    assert_eq!(exported.boot_count, 2);

    // Prepare app2 with one modified conflicting copy of b1 and one local-only boot b3.
    let mut b1_local = b1.clone();
    b1_local.phases.main_path_ms = 99_999;
    let b3_local = make_boot(
        Utc.with_ymd_and_hms(2026, 12, 22, 8, 0, 0).unwrap(),
        BootType::Cold,
        15_000,
        7_000,
    );
    let host2 = InMemoryHost::new()
        .with_boot_events(BootEventRead::ok(vec![b1_local.clone(), b3_local.clone()]));
    let app2 = BootTimeApp::in_memory(host2).unwrap();
    app2.sync_telemetry(10).unwrap();

    let export_path = std::path::Path::new(&exported.path);
    let plan = app2.plan_history_import_file(export_path).unwrap();
    assert_eq!(plan.archive_format_version, LATEST_ARCHIVE_FORMAT_VERSION);
    assert_eq!(plan.new_boots, 1);
    assert_eq!(plan.conflicting_boot_ids, vec![b1.boot_id.clone()]);
    assert_eq!(plan.new_baselines, 1);
    assert_eq!(plan.new_snapshots, 2);
    assert!(plan.has_conflicts());

    // KeepLocal inserts b2, baseline, and snapshots while leaving b1_local and b3_local intact.
    let keep = app2
        .apply_history_import_file(export_path, ConflictPolicy::KeepLocal)
        .unwrap();
    assert_eq!(keep.boots_inserted, 1);
    assert_eq!(keep.boots_skipped, 1);
    assert_eq!(keep.baselines_inserted, 1);
    assert_eq!(keep.snapshots_inserted, 2);

    let b1_after_keep = app2
        .get_boot_detail(Some(&b1.boot_id), SyncPolicy::CacheFirst)
        .unwrap();
    assert_eq!(b1_after_keep.boot.phases.main_path_ms, 99_999);
    let b2_after_keep = app2
        .get_boot_detail(Some(&b2.boot_id), SyncPolicy::CacheFirst)
        .unwrap();
    assert_eq!(b2_after_keep.boot.boot_id, b2.boot_id);
    assert_eq!(
        app2.list_change_history(Some(10)).unwrap()[0].id,
        toggle.baseline.id
    );

    // OverwriteWithImported replaces b1_local with app1's b1 and keeps b3_local untouched.
    let overwrite = app2
        .apply_history_import_file(export_path, ConflictPolicy::OverwriteWithImported)
        .unwrap();
    assert_eq!(overwrite.boots_overwritten, 1);
    assert_eq!(overwrite.boots_skipped, 1);
    assert_eq!(
        app2.get_boot_detail(Some(&b1.boot_id), SyncPolicy::CacheFirst)
            .unwrap()
            .boot
            .phases
            .main_path_ms,
        b1.phases.main_path_ms
    );
    assert_eq!(
        app2.get_boot_detail(Some(&b3_local.boot_id), SyncPolicy::CacheFirst)
            .unwrap()
            .boot
            .boot_id,
        b3_local.boot_id
    );

    let final_plan = app2.plan_history_import_file(export_path).unwrap();
    assert_eq!(final_plan.total_new(), 0);
    assert_eq!(final_plan.total_conflicts(), 0);

    let _ = std::fs::remove_dir_all(&dir);
}
