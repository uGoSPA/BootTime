use boottime_core::{
    AttributedRunCommand, AttributionPart, AttributionState, BootDegradationInfo,
    BootPhaseBreakdown, BootRecord, BootType, ChangeBaseline, ControlCapability, CoverageStatus,
    SlowdownItem, SlowdownKind, SlowdownPlacement, StartupAttribution, StartupInventory,
    StartupItem, StartupScope, StartupSourceKind, StartupSourceResult, StartupState, StartupTier,
    StartupTrigger,
};
use boottime_storage::{
    default_db_path, BatchIngestReport, BootTelemetryEntry, ConflictPolicy, HistoryArchive,
    HistoryStats, HistoryStore, SnapshotConflictKey, StorageError, LATEST_ARCHIVE_FORMAT_VERSION,
};
use chrono::{DateTime, Utc};
use tempfile::tempdir;

fn ts(rfc3339: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(rfc3339)
        .expect("valid RFC3339 timestamp")
        .with_timezone(&Utc)
}

fn sample_boot(boot_start: &str, recorded: &str, boot_type: BootType, main_ms: u64) -> BootRecord {
    let start = ts(boot_start);
    let rec = ts(recorded);
    BootRecord {
        boot_id: BootRecord::deterministic_id(true, start, rec),
        boot_start_utc: start,
        recorded_at_utc: rec,
        start_known: true,
        boot_start_raw: Some(boot_start.to_string()),
        boot_type,
        is_degraded: main_ms > 20_000,
        degradation: None,
        firmware_ms: Some(4_200),
        phases: BootPhaseBreakdown {
            firmware_ms: Some(4_200),
            hiber_read_ms: None,
            kernel_init_ms: Some(1_100),
            driver_init_ms: Some(900),
            devices_init_ms: Some(700),
            prefetch_init_ms: Some(400),
            smss_init_ms: Some(600),
            winlogon_init_ms: Some(800),
            explorer_init_ms: Some(2_300),
            shell_startup_ms: Some(1_500),
            main_path_ms: main_ms,
            post_boot_ms: 8_000,
            total_ms: main_ms + 8_000,
            user_logon_wait_ms: 300,
        },
        startup_apps_count: 5,
    }
}

fn sample_slowdown(
    boot_start_raw: &str,
    event_id: u32,
    name: &str,
    degradation_ms: u64,
    total_ms: u64,
) -> SlowdownItem {
    let kind = SlowdownKind::from_event_id(event_id).expect("valid slowdown event id");
    SlowdownItem {
        boot_start_raw: boot_start_raw.to_string(),
        event_id,
        kind,
        placement: kind.default_placement(),
        name: name.to_string(),
        friendly_name: Some(format!("Friendly {name}")),
        display_name: format!("Friendly {name} ({name})"),
        total_ms,
        degradation_ms,
    }
}

fn sample_attribution(logon: &str) -> StartupAttribution {
    let logon_at = ts(logon);
    StartupAttribution {
        pre_desktop: AttributionPart {
            state: AttributionState::Ok,
            commands: vec![AttributedRunCommand {
                command: r#""C:\Program Files\App One\app.exe" --minimized"#.to_string(),
                executable_path: Some(r"C:\Program Files\App One\app.exe".to_string()),
                process_id: 4012,
                started_utc: logon_at,
                after_desktop_ms: -1_250,
                launch_duration_ms: Some(640),
            }],
            logon_at_utc: Some(logon_at),
            ambiguous_times: Vec::new(),
            later_logon_count: 0,
        },
        post_desktop: AttributionPart {
            state: AttributionState::LateOnly,
            commands: Vec::new(),
            logon_at_utc: Some(logon_at),
            ambiguous_times: Vec::new(),
            later_logon_count: 1,
        },
    }
}

fn sample_inventory(scanned_at: &str, item_id: &str, state: StartupState) -> StartupInventory {
    let item = StartupItem {
        id: item_id.to_string(),
        name: format!("Item {item_id}"),
        source_kind: StartupSourceKind::RegistryRun,
        tier: StartupTier::Default,
        scope: StartupScope::CurrentUser,
        state,
        control_capability: ControlCapability::Toggleable,
        location: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run".to_string(),
        command: r#""C:\Apps\helper.exe" /tray"#.to_string(),
        executable_path: Some(r"C:\Apps\helper.exe".to_string()),
        exists: Some(true),
        publisher: Some("Example Corp".to_string()),
        description: Some("Background helper".to_string()),
        triggers: vec![StartupTrigger::Logon],
        requires_elevation: false,
        observed_delay_ms: Some(250),
        observed_launch_ms: Some(900),
    };

    StartupInventory {
        scanned_at_utc: ts(scanned_at),
        include_advanced: true,
        sources: vec![StartupSourceResult {
            source_id: "hkcu_run".to_string(),
            source_kind: StartupSourceKind::RegistryRun,
            tier: StartupTier::Default,
            status: CoverageStatus::Complete,
            items: vec![item.clone()],
            error_message: None,
        }],
        items: vec![item],
    }
}

fn sample_baseline(id: &str, changed_at: &str, item_id: &str) -> ChangeBaseline {
    ChangeBaseline {
        id: id.to_string(),
        changed_at_utc: ts(changed_at),
        startup_item_id: item_id.to_string(),
        startup_item_name: format!("Name {item_id}"),
        source_kind: StartupSourceKind::ScheduledTask,
        previous_state: StartupState::Enabled,
        new_state: StartupState::Disabled,
        note: Some(format!("disabled {item_id}")),
    }
}

#[test]
fn disk_open_creates_parent_dirs_initializes_schema_and_persists_across_reopen() {
    let dir = tempdir().expect("create tempdir");
    let db_path = dir.path().join("nested").join("dir").join("history.db");
    let boot = sample_boot(
        "2026-12-01T08:00:00.000Z",
        "2026-12-01T08:01:00.000Z",
        BootType::Cold,
        15_400,
    );
    let baseline = sample_baseline("b1", "2026-12-01T08:05:00.000Z", "task-updater");
    let inventory = sample_inventory(
        "2026-12-01T08:04:00.000Z",
        "run-helper",
        StartupState::Enabled,
    );

    {
        let store = HistoryStore::open(&db_path).expect("open store on disk");
        store.upsert_boot(&boot).expect("upsert boot");
        store
            .upsert_slowdowns(
                &boot.boot_id,
                &[sample_slowdown(
                    "2026-12-01T08:00:00.000Z",
                    102,
                    "drv.sys",
                    1_200,
                    2_500,
                )],
            )
            .expect("upsert slowdowns");
        store
            .upsert_attribution(
                &boot.boot_id,
                &sample_attribution("2026-12-01T08:00:12.000Z"),
            )
            .expect("upsert attribution");
        store
            .save_startup_snapshot(&inventory)
            .expect("save snapshot");
        store
            .record_change_baseline(&baseline)
            .expect("record baseline");
    }

    assert!(db_path.exists());

    // Reopen idempotently and verify all records persisted intact.
    let reopened = HistoryStore::open(&db_path).expect("reopen store");
    assert_eq!(
        reopened.get_boot(&boot.boot_id).unwrap(),
        Some(boot.clone())
    );
    assert_eq!(reopened.get_slowdowns(&boot.boot_id).unwrap().len(), 1);
    assert!(reopened.get_attribution(&boot.boot_id).unwrap().is_some());
    assert_eq!(reopened.latest_startup_snapshot().unwrap(), Some(inventory));
    assert_eq!(reopened.get_change_baseline("b1").unwrap(), Some(baseline));
}

#[test]
fn disk_open_enables_wal_mode_and_rejects_future_schema_version() {
    let dir = tempdir().expect("create tempdir");
    let db_path = dir.path().join("history.db");

    // Initialize via HistoryStore.
    drop(HistoryStore::open(&db_path).expect("open store"));

    // Verify WAL mode and schema_version table via rusqlite directly.
    let conn = rusqlite::Connection::open(&db_path).expect("open raw sqlite");
    let mode: String = conn
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .expect("query journal_mode");
    assert_eq!(mode.to_ascii_lowercase(), "wal");

    let version: i64 = conn
        .query_row("SELECT MAX(version) FROM schema_version", [], |row| {
            row.get(0)
        })
        .expect("query schema_version");
    assert_eq!(version, boottime_storage::LATEST_SCHEMA_VERSION);

    // Simulate a newer schema written by a future version of BootTime.
    conn.execute(
        "INSERT INTO schema_version (version, applied_at_utc) VALUES (?1, ?2)",
        rusqlite::params![version + 1, "2027-01-01T00:00:00.000000000Z"],
    )
    .expect("bump schema version");
    drop(conn);

    let err = match HistoryStore::open(&db_path) {
        Ok(_) => panic!("future schema version must be rejected"),
        Err(err) => err,
    };
    assert!(matches!(
        err,
        StorageError::UnsupportedSchemaVersion {
            found,
            max_supported,
        } if found == version + 1 && max_supported == version
    ));
}

#[test]
fn boot_upsert_is_idempotent_preserves_children_and_orders_newest_first() {
    let store = HistoryStore::open_in_memory().expect("open in-memory store");

    let b1 = sample_boot(
        "2026-12-01T08:00:00Z",
        "2026-12-01T08:01:00Z",
        BootType::Cold,
        14_000,
    );
    // Fractional seconds right after b1 verify fixed-width RFC3339 ordering.
    let b2 = sample_boot(
        "2026-12-01T08:00:00.123Z",
        "2026-12-01T08:01:00.123Z",
        BootType::FastStartup,
        11_000,
    );
    let b3 = sample_boot(
        "2026-12-02T09:30:00.500Z",
        "2026-12-02T09:31:00.500Z",
        BootType::Cold,
        25_000,
    );

    store.upsert_boot(&b2).unwrap();
    store.upsert_boot(&b1).unwrap();
    store.upsert_boot(&b3).unwrap();

    // Attach child slowdown and attribution to b2 before re-upserting b2.
    let slowdown = sample_slowdown("2026-12-01T08:00:00.123Z", 101, "app.exe", 900, 1_800);
    let attr = sample_attribution("2026-12-01T08:00:10.000Z");
    store
        .upsert_slowdowns(&b2.boot_id, std::slice::from_ref(&slowdown))
        .unwrap();
    store.upsert_attribution(&b2.boot_id, &attr).unwrap();

    // Update b2 idempotently; children must NOT be deleted by FK cascade.
    let mut b2_updated = b2.clone();
    b2_updated.startup_apps_count = 9;
    b2_updated.phases.main_path_ms = 12_345;
    store.upsert_boot(&b2_updated).unwrap();

    assert_eq!(
        store.get_boot(&b2.boot_id).unwrap(),
        Some(b2_updated.clone())
    );
    assert_eq!(store.get_slowdowns(&b2.boot_id).unwrap(), vec![slowdown]);
    assert_eq!(store.get_attribution(&b2.boot_id).unwrap(), Some(attr));
    assert_eq!(store.get_boot("missing").unwrap(), None);

    // Ordering: b3 > b2 > b1 (even though b1 has no fractional suffix).
    let all = store.list_boots(10).unwrap();
    assert_eq!(all, vec![b3.clone(), b2_updated.clone(), b1]);

    // Limit handling.
    assert_eq!(store.list_boots(0).unwrap(), Vec::new());
    assert_eq!(store.list_boots(2).unwrap(), vec![b3, b2_updated]);
    assert_eq!(store.list_boots(usize::MAX).unwrap().len(), 3);
}

#[test]
fn slowdowns_replace_atomically_and_sort_by_degradation_desc() {
    let store = HistoryStore::open_in_memory().expect("open in-memory store");
    let boot = sample_boot(
        "2026-12-03T07:00:00Z",
        "2026-12-03T07:01:00Z",
        BootType::Cold,
        18_000,
    );
    store.upsert_boot(&boot).unwrap();

    let s_low = sample_slowdown("2026-12-03T07:00:00Z", 101, "low.exe", 500, 1_000);
    let s_high = sample_slowdown("2026-12-03T07:00:00Z", 102, "high.sys", 3_000, 5_000);
    let s_mid_short = sample_slowdown("2026-12-03T07:00:00Z", 103, "mid_short", 1_500, 2_000);
    let s_mid_long = sample_slowdown("2026-12-03T07:00:00Z", 104, "mid_long", 1_500, 4_000);

    store
        .upsert_slowdowns(
            &boot.boot_id,
            &[
                s_low.clone(),
                s_mid_short.clone(),
                s_high.clone(),
                s_mid_long.clone(),
            ],
        )
        .unwrap();

    assert_eq!(
        store.get_slowdowns(&boot.boot_id).unwrap(),
        vec![s_high, s_mid_long, s_mid_short, s_low]
    );

    // Replace existing rows with a smaller set.
    let s_new = sample_slowdown("2026-12-03T07:00:00Z", 108, "gpo_user", 800, 1_200);
    store
        .upsert_slowdowns(&boot.boot_id, std::slice::from_ref(&s_new))
        .unwrap();
    let replaced = store.get_slowdowns(&boot.boot_id).unwrap();
    assert_eq!(replaced, vec![s_new]);
    assert_eq!(replaced[0].placement, SlowdownPlacement::BeforeDesktop);

    // Replacing with an empty slice clears rows for that boot.
    store.upsert_slowdowns(&boot.boot_id, &[]).unwrap();
    assert!(store.get_slowdowns(&boot.boot_id).unwrap().is_empty());

    // Deleting slowdowns for an unknown boot is a no-op, while inserting fails FK check.
    store.upsert_slowdowns("unknown-boot", &[]).unwrap();
    let err = store
        .upsert_slowdowns(
            "unknown-boot",
            &[sample_slowdown(
                "2026-12-03T07:00:00Z",
                101,
                "x.exe",
                10,
                20,
            )],
        )
        .unwrap_err();
    assert!(matches!(err, StorageError::Sqlite(_)));
}

#[test]
fn attribution_round_trips_and_enforces_foreign_key() {
    let store = HistoryStore::open_in_memory().expect("open in-memory store");
    let boot = sample_boot(
        "2026-12-04T06:00:00Z",
        "2026-12-04T06:01:00Z",
        BootType::FastStartup,
        12_000,
    );
    store.upsert_boot(&boot).unwrap();

    assert_eq!(store.get_attribution(&boot.boot_id).unwrap(), None);

    let first = sample_attribution("2026-12-04T06:00:08.000Z");
    store.upsert_attribution(&boot.boot_id, &first).unwrap();
    assert_eq!(store.get_attribution(&boot.boot_id).unwrap(), Some(first));

    let second = StartupAttribution {
        pre_desktop: AttributionPart::failed(AttributionState::Ambiguous),
        post_desktop: AttributionPart::failed(AttributionState::NoSession),
    };
    store.upsert_attribution(&boot.boot_id, &second).unwrap();
    assert_eq!(store.get_attribution(&boot.boot_id).unwrap(), Some(second));

    let err = store
        .upsert_attribution(
            "missing-boot",
            &sample_attribution("2026-12-04T06:00:08.000Z"),
        )
        .unwrap_err();
    assert!(matches!(err, StorageError::Sqlite(_)));
}

#[test]
fn startup_snapshots_support_latest_before_and_after_lookups() {
    let store = HistoryStore::open_in_memory().expect("open in-memory store");
    assert_eq!(store.latest_startup_snapshot().unwrap(), None);
    assert_eq!(
        store
            .startup_snapshot_before(ts("2026-12-05T12:00:00Z"))
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .startup_snapshot_after(ts("2026-12-05T12:00:00Z"))
            .unwrap(),
        None
    );

    let inv1 = sample_inventory("2026-12-05T10:00:00Z", "app", StartupState::Enabled);
    let inv2 = sample_inventory("2026-12-05T11:00:00Z", "app", StartupState::Disabled);
    let inv3 = sample_inventory("2026-12-05T12:00:00Z", "app", StartupState::Enabled);

    let id2 = store.save_startup_snapshot(&inv2).unwrap();
    let id1 = store.save_startup_snapshot(&inv1).unwrap();
    let id3 = store.save_startup_snapshot(&inv3).unwrap();
    assert!(id2 > 0 && id1 > id2 && id3 > id1);

    assert_eq!(store.latest_startup_snapshot().unwrap(), Some(inv3.clone()));

    // Between inv1 and inv2.
    assert_eq!(
        store
            .startup_snapshot_before(ts("2026-12-05T10:30:00Z"))
            .unwrap(),
        Some(inv1.clone())
    );
    assert_eq!(
        store
            .startup_snapshot_after(ts("2026-12-05T10:30:00Z"))
            .unwrap(),
        Some(inv2.clone())
    );

    // Exact boundary at inv2: before is inclusive (<=), after is strictly greater (>).
    assert_eq!(
        store
            .startup_snapshot_before(ts("2026-12-05T11:00:00Z"))
            .unwrap(),
        Some(inv2)
    );
    assert_eq!(
        store
            .startup_snapshot_after(ts("2026-12-05T11:00:00Z"))
            .unwrap(),
        Some(inv3)
    );

    // Out-of-bounds queries.
    assert_eq!(
        store
            .startup_snapshot_before(ts("2026-12-05T09:59:59.999Z"))
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .startup_snapshot_after(ts("2026-12-05T12:00:00Z"))
            .unwrap(),
        None
    );
}

#[test]
fn change_baselines_round_trip_update_and_order_newest_first() {
    let store = HistoryStore::open_in_memory().expect("open in-memory store");

    let c1 = sample_baseline("c1", "2026-12-01T10:00:00Z", "item-1");
    let c2 = sample_baseline("c2", "2026-12-02T10:00:00Z", "item-2");
    let c3 = sample_baseline("c3", "2026-12-03T10:00:00Z", "item-3");

    store.record_change_baseline(&c1).unwrap();
    store.record_change_baseline(&c3).unwrap();
    store.record_change_baseline(&c2).unwrap();

    // Idempotent update on c2.
    let mut c2_updated = c2.clone();
    c2_updated.note = Some("updated note".to_string());
    store.record_change_baseline(&c2_updated).unwrap();

    assert_eq!(
        store.get_change_baseline("c2").unwrap(),
        Some(c2_updated.clone())
    );
    assert_eq!(store.get_change_baseline("missing").unwrap(), None);

    assert_eq!(
        store.list_change_baselines(10).unwrap(),
        vec![c3.clone(), c2_updated.clone(), c1]
    );
    assert_eq!(store.list_change_baselines(0).unwrap(), Vec::new());
    assert_eq!(
        store.list_change_baselines(2).unwrap(),
        vec![c3, c2_updated]
    );
}

#[test]
fn stats_reports_empty_and_populated_counts_and_bounds() {
    let store = HistoryStore::open_in_memory().expect("open in-memory store");
    assert_eq!(
        store.stats().unwrap(),
        HistoryStats {
            boot_count: 0,
            oldest_boot_utc: None,
            newest_boot_utc: None,
            snapshot_count: 0,
            baseline_count: 0,
        }
    );

    let b_old = sample_boot(
        "2026-11-28T05:00:00.250Z",
        "2026-11-28T05:01:00.000Z",
        BootType::Cold,
        15_000,
    );
    let b_mid = sample_boot(
        "2026-12-01T05:00:00.000Z",
        "2026-12-01T05:01:00.000Z",
        BootType::FastStartup,
        10_000,
    );
    let b_new = sample_boot(
        "2026-12-10T18:45:12.750Z",
        "2026-12-10T18:46:00.000Z",
        BootType::Cold,
        22_000,
    );

    store.upsert_boot(&b_mid).unwrap();
    store.upsert_boot(&b_new).unwrap();
    store.upsert_boot(&b_old).unwrap();
    store
        .save_startup_snapshot(&sample_inventory(
            "2026-12-01T06:00:00Z",
            "a",
            StartupState::Enabled,
        ))
        .unwrap();
    store
        .save_startup_snapshot(&sample_inventory(
            "2026-12-02T06:00:00Z",
            "a",
            StartupState::Disabled,
        ))
        .unwrap();
    store
        .record_change_baseline(&sample_baseline("chg-1", "2026-12-01T07:00:00Z", "a"))
        .unwrap();

    assert_eq!(
        store.stats().unwrap(),
        HistoryStats {
            boot_count: 3,
            oldest_boot_utc: Some(b_old.boot_start_utc),
            newest_boot_utc: Some(b_new.boot_start_utc),
            snapshot_count: 2,
            baseline_count: 1,
        }
    );
}

#[test]
fn default_db_path_ends_with_history_db() {
    let path = default_db_path();
    assert_eq!(
        path.file_name().and_then(|s| s.to_str()),
        Some("history.db")
    );
    let icon = boottime_storage::default_notification_icon_path();
    assert!(icon.ends_with(std::path::Path::new("icons").join("boottime.png")));
}

#[test]
fn app_preferences_default_and_round_trip_on_schema_v2() {
    assert_eq!(boottime_storage::LATEST_SCHEMA_VERSION, 2);
    let store = HistoryStore::open_in_memory().expect("open in-memory store");

    // Fresh install default: post-boot briefing enabled.
    assert!(store.get_post_boot_notify_enabled().unwrap());
    assert_eq!(store.get_preferred_language().unwrap(), None);
    assert_eq!(store.get_last_notified_boot_id().unwrap(), None);
    assert_eq!(store.get_last_post_boot_run_utc().unwrap(), None);

    store.set_post_boot_notify_enabled(false).unwrap();
    assert!(!store.get_post_boot_notify_enabled().unwrap());
    store.set_post_boot_notify_enabled(true).unwrap();
    assert!(store.get_post_boot_notify_enabled().unwrap());

    store.set_preferred_language("zh-CN").unwrap();
    assert_eq!(
        store.get_preferred_language().unwrap().as_deref(),
        Some("zh-CN")
    );

    store.set_last_notified_boot_id("boot-123").unwrap();
    assert_eq!(
        store.get_last_notified_boot_id().unwrap().as_deref(),
        Some("boot-123")
    );

    let run_at = ts("2026-12-29T12:34:56.789Z");
    store.set_last_post_boot_run_utc(run_at).unwrap();
    assert_eq!(store.get_last_post_boot_run_utc().unwrap(), Some(run_at));

    // Raw preference overwrite.
    store.set_preference("custom_key", "v1").unwrap();
    store.set_preference("custom_key", "v2").unwrap();
    assert_eq!(
        store.get_preference("custom_key").unwrap().as_deref(),
        Some("v2")
    );

    // Update preferences defaults & round-trip.
    assert!(store.get_auto_check_updates().unwrap());
    assert!(!store.get_include_prereleases().unwrap());
    assert_eq!(store.get_skipped_update_version().unwrap(), None);
    assert_eq!(store.get_last_update_check_utc().unwrap(), None);

    store.set_auto_check_updates(false).unwrap();
    assert!(!store.get_auto_check_updates().unwrap());
    store.set_auto_check_updates(true).unwrap();
    assert!(store.get_auto_check_updates().unwrap());

    store.set_include_prereleases(true).unwrap();
    assert!(store.get_include_prereleases().unwrap());
    store.set_include_prereleases(false).unwrap();
    assert!(!store.get_include_prereleases().unwrap());

    store.set_skipped_update_version(Some("v3.5.0")).unwrap();
    assert_eq!(
        store.get_skipped_update_version().unwrap().as_deref(),
        Some("3.5.0")
    );
    store.set_skipped_update_version(Some("   ")).unwrap();
    assert_eq!(store.get_skipped_update_version().unwrap(), None);
    store.set_skipped_update_version(Some("3.6.0")).unwrap();
    store.set_skipped_update_version(None).unwrap();
    assert_eq!(store.get_skipped_update_version().unwrap(), None);

    let checked_at = ts("2026-12-30T07:00:00.123Z");
    store.set_last_update_check_utc(checked_at).unwrap();
    assert_eq!(store.get_last_update_check_utc().unwrap(), Some(checked_at));

    // Elevation and WPN handler priming preferences defaults & round-trip.
    assert!(!store.get_always_run_as_admin().unwrap());
    store.set_always_run_as_admin(true).unwrap();
    assert!(store.get_always_run_as_admin().unwrap());
    assert_eq!(
        store
            .get_preference("always_run_as_admin")
            .unwrap()
            .as_deref(),
        Some("1")
    );
    store.set_always_run_as_admin(false).unwrap();
    assert!(!store.get_always_run_as_admin().unwrap());
    assert_eq!(
        store
            .get_preference("always_run_as_admin")
            .unwrap()
            .as_deref(),
        Some("0")
    );
    store.set_preference("always_run_as_admin", "true").unwrap();
    assert!(store.get_always_run_as_admin().unwrap());

    assert!(!store.get_wpn_handler_primed().unwrap());
    store.set_wpn_handler_primed(true).unwrap();
    assert!(store.get_wpn_handler_primed().unwrap());
    assert_eq!(
        store
            .get_preference("wpn_handler_primed")
            .unwrap()
            .as_deref(),
        Some("1")
    );
    store.set_wpn_handler_primed(false).unwrap();
    assert!(!store.get_wpn_handler_primed().unwrap());
    assert_eq!(
        store
            .get_preference("wpn_handler_primed")
            .unwrap()
            .as_deref(),
        Some("0")
    );

    // Cached startup inventory and ACL status round-trip without polluting snapshot_count.
    assert_eq!(store.get_cached_startup_inventory().unwrap(), None);
    assert_eq!(store.get_cached_acl_status().unwrap(), None);
    let cached_inv = StartupInventory {
        scanned_at_utc: ts("2026-12-30T10:00:00Z"),
        include_advanced: true,
        sources: Vec::new(),
        items: Vec::new(),
    };
    store.set_cached_startup_inventory(&cached_inv).unwrap();
    assert_eq!(
        store.get_cached_startup_inventory().unwrap(),
        Some(cached_inv)
    );
    assert_eq!(store.stats().unwrap().snapshot_count, 0);

    store
        .set_preference("cached_startup_inventory_json", "{invalid-json")
        .unwrap();
    assert_eq!(store.get_cached_startup_inventory().unwrap(), None);

    let cached_acl = boottime_core::AclStatus {
        state: boottime_core::AclState::Granted,
        backup_exists: true,
        message: None,
    };
    store.set_cached_acl_status(&cached_acl).unwrap();
    assert_eq!(store.get_cached_acl_status().unwrap(), Some(cached_acl));
}

#[test]
fn hibernate_round_trips_and_upsert_preserves_resolved_boot_type() {
    let store = HistoryStore::open_in_memory().expect("open in-memory store");

    let hib = sample_boot(
        "2026-12-20T08:00:00.000Z",
        "2026-12-20T08:01:00.000Z",
        BootType::Hibernate,
        9_000,
    );
    store.upsert_boot(&hib).unwrap();
    assert_eq!(
        store.get_boot(&hib.boot_id).unwrap().unwrap().boot_type,
        BootType::Hibernate
    );

    let cold = sample_boot(
        "2026-12-21T08:00:00.000Z",
        "2026-12-21T08:01:00.000Z",
        BootType::Cold,
        12_000,
    );
    store.upsert_boot(&cold).unwrap();

    // Re-ingesting Unknown (e.g. after System log rollover) must preserve Cold.
    let mut unknown_again = cold.clone();
    unknown_again.boot_type = BootType::Unknown;
    unknown_again.phases.main_path_ms = 12_500;
    store.upsert_boot(&unknown_again).unwrap();

    let fetched = store.get_boot(&cold.boot_id).unwrap().unwrap();
    assert_eq!(fetched.boot_type, BootType::Cold);
    assert_eq!(fetched.phases.main_path_ms, 12_500);
    assert_eq!(
        store
            .list_boots(10)
            .unwrap()
            .into_iter()
            .find(|b| b.boot_id == cold.boot_id)
            .unwrap()
            .boot_type,
        BootType::Cold
    );

    // Re-ingesting a newly resolved Cold over Unknown upgrades the stored record.
    let unknown_first = sample_boot(
        "2026-12-22T08:00:00.000Z",
        "2026-12-22T08:01:00.000Z",
        BootType::Unknown,
        11_000,
    );
    store.upsert_boot(&unknown_first).unwrap();
    let mut resolved = unknown_first.clone();
    resolved.boot_type = BootType::Cold;
    store.upsert_boot(&resolved).unwrap();
    assert_eq!(
        store
            .get_boot(&unknown_first.boot_id)
            .unwrap()
            .unwrap()
            .boot_type,
        BootType::Cold
    );
}

#[test]
fn storage_round_trips_hiber_read_ms_and_hibernate_notify_pref() {
    let store = HistoryStore::open_in_memory().unwrap();

    // Hibernate notify defaults to false (opt-in).
    assert!(!store.get_hibernate_notify_enabled().unwrap());
    store.set_hibernate_notify_enabled(true).unwrap();
    assert!(store.get_hibernate_notify_enabled().unwrap());
    store.set_hibernate_notify_enabled(false).unwrap();
    assert!(!store.get_hibernate_notify_enabled().unwrap());

    let mut hib = sample_boot(
        "2026-12-31T17:15:11.874Z",
        "2026-12-31T17:15:14.195Z",
        BootType::Hibernate,
        5_270,
    );
    hib.phases.hiber_read_ms = Some(2_582);
    hib.phases.kernel_init_ms = None;
    hib.phases.post_boot_ms = 0;
    hib.phases.total_ms = 5_270;
    store.upsert_boot(&hib).unwrap();

    let loaded = store.get_boot(&hib.boot_id).unwrap().unwrap();
    assert_eq!(loaded.boot_type, BootType::Hibernate);
    assert_eq!(loaded.phases.hiber_read_ms, Some(2_582));
    assert_eq!(loaded.phases.kernel_init_ms, None);
}

#[test]
fn storage_enriches_and_preserves_boot_degradation_info() {
    let store = HistoryStore::open_in_memory().unwrap();

    // Start with a legacy-style degraded boot lacking supplementary degradation details.
    let mut boot = sample_boot(
        "2026-12-24T00:47:32.713Z",
        "2026-12-24T00:49:35.902Z",
        BootType::Cold,
        29_987,
    );
    boot.is_degraded = true;
    boot.degradation = None;
    store.upsert_boot(&boot).unwrap();
    assert_eq!(
        store.get_boot(&boot.boot_id).unwrap().unwrap().degradation,
        None
    );

    // Re-syncing from Event 100 enriches the row with degradation details.
    let mut enriched = boot.clone();
    enriched.degradation = Some(BootDegradationInfo {
        delta_ms: Some(20_051),
        is_step: true,
        is_gradual: false,
        root_cause_identified: true,
    });
    store.upsert_boot(&enriched).unwrap();
    assert_eq!(
        store.get_boot(&boot.boot_id).unwrap().unwrap().degradation,
        enriched.degradation
    );

    // A later upsert with degradation=None while still degraded preserves stored details.
    store.upsert_boot(&boot).unwrap();
    assert_eq!(
        store.get_boot(&boot.boot_id).unwrap().unwrap().degradation,
        enriched.degradation
    );
}

#[test]
fn ingest_telemetry_batch_is_atomic_and_preserves_enrichment() {
    let store = HistoryStore::open_in_memory().unwrap();

    let mut b1 = sample_boot(
        "2026-12-25T08:00:00.000Z",
        "2026-12-25T08:01:00.000Z",
        BootType::Cold,
        24_000,
    );
    b1.degradation = Some(BootDegradationInfo {
        delta_ms: Some(9_000),
        is_step: true,
        is_gradual: false,
        root_cause_identified: true,
    });
    let b2 = sample_boot(
        "2026-12-26T08:00:00.000Z",
        "2026-12-26T08:01:00.000Z",
        BootType::FastStartup,
        12_000,
    );

    let s1 = sample_slowdown("2026-12-25T08:00:00.000Z", 101, "sync.exe", 2_000, 3_500);
    let a1 = sample_attribution("2026-12-25T08:00:10.000Z");

    assert_eq!(
        store.ingest_telemetry_batch(&[]).unwrap(),
        BatchIngestReport::default()
    );

    let first = store
        .ingest_telemetry_batch(&[
            BootTelemetryEntry {
                boot: b1.clone(),
                slowdowns: Some(vec![s1.clone()]),
                attribution: Some(a1.clone()),
            },
            BootTelemetryEntry {
                boot: b2.clone(),
                slowdowns: None,
                attribution: None,
            },
        ])
        .unwrap();
    assert_eq!(
        first,
        BatchIngestReport {
            boots_upserted: 2,
            slowdowns_written: 1,
            attributions_upserted: 1,
        }
    );

    // Re-ingesting b1 with Unknown boot_type, missing degradation, and slowdowns=None must
    // preserve enriched boot metadata, previously archived slowdowns, and attribution.
    let mut b1_rolled = b1.clone();
    b1_rolled.boot_type = BootType::Unknown;
    b1_rolled.degradation = None;
    let second = store
        .ingest_telemetry_batch(&[BootTelemetryEntry {
            boot: b1_rolled,
            slowdowns: None,
            attribution: None,
        }])
        .unwrap();
    assert_eq!(second.boots_upserted, 1);
    assert_eq!(second.slowdowns_written, 0);
    assert_eq!(second.attributions_upserted, 0);

    let loaded_b1 = store.get_boot(&b1.boot_id).unwrap().unwrap();
    assert_eq!(loaded_b1.boot_type, BootType::Cold);
    assert_eq!(loaded_b1.degradation, b1.degradation);
    assert_eq!(store.get_slowdowns(&b1.boot_id).unwrap(), vec![s1]);
    assert_eq!(store.get_attribution(&b1.boot_id).unwrap(), Some(a1));
    assert_eq!(store.get_boot(&b2.boot_id).unwrap(), Some(b2));
}

#[test]
fn export_archive_is_lossless_versioned_excludes_preferences_and_round_trips_idempotently() {
    let source = HistoryStore::open_in_memory().unwrap();

    let b1 = sample_boot(
        "2026-12-20T08:00:00.000Z",
        "2026-12-20T08:01:00.000Z",
        BootType::Cold,
        18_000,
    );
    let b2 = sample_boot(
        "2026-12-21T08:00:00.000Z",
        "2026-12-21T08:01:00.000Z",
        BootType::FastStartup,
        11_000,
    );
    let s1 = sample_slowdown("2026-12-20T08:00:00.000Z", 102, "drv.sys", 1_500, 2_800);
    let a1 = sample_attribution("2026-12-20T08:00:12.000Z");
    let snap1 = sample_inventory("2026-12-20T09:00:00Z", "app-a", StartupState::Enabled);
    let snap2 = sample_inventory("2026-12-21T09:00:00Z", "app-a", StartupState::Disabled);
    let snap3 = sample_inventory("2026-12-22T09:00:00Z", "app-a", StartupState::Enabled);
    let base1 = sample_baseline("chg-1", "2026-12-21T08:59:59Z", "app-a");

    source
        .ingest_telemetry_batch(&[
            BootTelemetryEntry {
                boot: b1.clone(),
                slowdowns: Some(vec![s1.clone()]),
                attribution: Some(a1.clone()),
            },
            BootTelemetryEntry {
                boot: b2.clone(),
                slowdowns: None,
                attribution: None,
            },
        ])
        .unwrap();
    source.save_startup_snapshot(&snap1).unwrap();
    source.save_startup_snapshot(&snap2).unwrap();
    source.save_startup_snapshot(&snap3).unwrap();
    source.record_change_baseline(&base1).unwrap();

    // Machine-local preferences must never leak into portable archives.
    source.set_always_run_as_admin(true).unwrap();
    source.set_wpn_handler_primed(true).unwrap();
    source.set_preferred_language("zh-CN").unwrap();
    source.set_last_notified_boot_id(&b2.boot_id).unwrap();

    let archive = source.export_archive().unwrap();
    assert_eq!(archive.format_version, LATEST_ARCHIVE_FORMAT_VERSION);
    assert_eq!(archive.boots.len(), 2);
    assert_eq!(
        archive.slowdowns_by_boot.get(&b1.boot_id),
        Some(&vec![s1.clone()])
    );
    assert_eq!(
        archive
            .attributions_by_boot
            .as_ref()
            .and_then(|m| m.get(&b1.boot_id)),
        Some(&a1)
    );
    assert_eq!(archive.baselines, vec![base1.clone()]);
    assert_eq!(
        archive.startup_snapshots,
        vec![snap3.clone(), snap2.clone(), snap1.clone()]
    );
    assert_eq!(archive.latest_startup_snapshot, Some(snap3.clone()));

    let json = archive.to_json_pretty().unwrap();
    assert!(!json.contains("always_run_as_admin"));
    assert!(!json.contains("wpn_handler_primed"));
    assert!(!json.contains("preferred_language"));
    assert!(!json.contains("last_notified_boot_id"));

    let parsed = HistoryArchive::from_json_str(&json).unwrap();
    assert_eq!(parsed, archive);

    // Import into a fresh destination with different local preferences.
    let dest = HistoryStore::open_in_memory().unwrap();
    dest.set_always_run_as_admin(false).unwrap();
    dest.set_preferred_language("en-US").unwrap();

    let plan = dest.plan_import(&parsed).unwrap();
    assert_eq!(plan.new_boots, 2);
    assert_eq!(plan.new_baselines, 1);
    assert_eq!(plan.new_snapshots, 3);
    assert!(!plan.has_conflicts());

    let report = dest
        .apply_import(&parsed, ConflictPolicy::KeepLocal)
        .unwrap();
    assert_eq!(report.boots_inserted, 2);
    assert_eq!(report.baselines_inserted, 1);
    assert_eq!(report.snapshots_inserted, 3);
    assert_eq!(dest.stats().unwrap().snapshot_count, 3);
    assert_eq!(dest.get_boot(&b1.boot_id).unwrap(), Some(b1.clone()));
    assert_eq!(dest.get_slowdowns(&b1.boot_id).unwrap(), vec![s1]);
    assert_eq!(dest.get_attribution(&b1.boot_id).unwrap(), Some(a1));
    assert_eq!(dest.get_change_baseline("chg-1").unwrap(), Some(base1));
    assert_eq!(dest.latest_startup_snapshot().unwrap(), Some(snap3));
    assert_eq!(
        dest.startup_snapshot_before(ts("2026-12-20T12:00:00Z"))
            .unwrap(),
        Some(snap1)
    );
    // Destination preferences stay intact.
    assert!(!dest.get_always_run_as_admin().unwrap());
    assert_eq!(
        dest.get_preferred_language().unwrap().as_deref(),
        Some("en-US")
    );

    // Re-importing the exact same archive is strictly idempotent with zero conflicts or duplicates.
    let second_plan = dest.plan_import(&parsed).unwrap();
    assert_eq!(second_plan.total_new(), 0);
    assert_eq!(second_plan.total_conflicts(), 0);
    assert_eq!(second_plan.identical_boots, 2);
    assert_eq!(second_plan.identical_baselines, 1);
    assert_eq!(second_plan.identical_snapshots, 3);

    let second_report = dest
        .apply_import(&parsed, ConflictPolicy::OverwriteWithImported)
        .unwrap();
    assert_eq!(second_report.boots_skipped, 2);
    assert_eq!(second_report.baselines_skipped, 1);
    assert_eq!(second_report.snapshots_skipped, 3);
    assert_eq!(dest.stats().unwrap().snapshot_count, 3);
}

#[test]
fn import_detects_conflicts_and_applies_keep_local_vs_overwrite() {
    let local = HistoryStore::open_in_memory().unwrap();

    // Boot A: identical across local and archive (even with different JSON slowdown ordering).
    let boot_a = sample_boot(
        "2026-12-10T08:00:00.000Z",
        "2026-12-10T08:01:00.000Z",
        BootType::Cold,
        15_000,
    );
    let sa1 = sample_slowdown("2026-12-10T08:00:00.000Z", 101, "a1.exe", 1_000, 2_000);
    let sa2 = sample_slowdown("2026-12-10T08:00:00.000Z", 102, "a2.sys", 3_000, 4_000);

    // Boot B: local is Cold, archive is Unknown (verifies OverwriteWithImported overwrites faithfully).
    let boot_b_local = sample_boot(
        "2026-12-11T08:00:00.000Z",
        "2026-12-11T08:01:00.000Z",
        BootType::Cold,
        16_000,
    );
    let mut boot_b_imported = boot_b_local.clone();
    boot_b_imported.boot_type = BootType::Unknown;
    boot_b_imported.phases.main_path_ms = 17_500;

    // Boot C: BootRecord identical, but local has attribution while v1 archive has None.
    let boot_c = sample_boot(
        "2026-12-12T08:00:00.000Z",
        "2026-12-12T08:01:00.000Z",
        BootType::FastStartup,
        10_000,
    );
    let attr_c_local = sample_attribution("2026-12-12T08:00:09.000Z");

    // Boot D: new in archive.
    let boot_d = sample_boot(
        "2026-12-13T08:00:00.000Z",
        "2026-12-13T08:01:00.000Z",
        BootType::Cold,
        14_000,
    );

    let base_same = sample_baseline("chg-same", "2026-12-10T09:00:00Z", "item-1");
    let base_conflict_local = sample_baseline("chg-diff", "2026-12-11T09:00:00Z", "item-2");
    let mut base_conflict_imported = base_conflict_local.clone();
    base_conflict_imported.note = Some("imported note".to_string());
    let base_new = sample_baseline("chg-new", "2026-12-13T09:00:00Z", "item-3");

    let snap_same = sample_inventory("2026-12-10T10:00:00Z", "item-1", StartupState::Enabled);
    let snap_conflict_local =
        sample_inventory("2026-12-11T10:00:00Z", "item-2", StartupState::Enabled);
    let snap_conflict_imported =
        sample_inventory("2026-12-11T10:00:00Z", "item-2", StartupState::Disabled);
    let snap_new = sample_inventory("2026-12-13T10:00:00Z", "item-3", StartupState::Enabled);

    local
        .ingest_telemetry_batch(&[
            BootTelemetryEntry {
                boot: boot_a.clone(),
                slowdowns: Some(vec![sa2.clone(), sa1.clone()]),
                attribution: None,
            },
            BootTelemetryEntry {
                boot: boot_b_local.clone(),
                slowdowns: None,
                attribution: None,
            },
            BootTelemetryEntry {
                boot: boot_c.clone(),
                slowdowns: None,
                attribution: Some(attr_c_local.clone()),
            },
        ])
        .unwrap();
    local.record_change_baseline(&base_same).unwrap();
    local.record_change_baseline(&base_conflict_local).unwrap();
    local.save_startup_snapshot(&snap_same).unwrap();
    local.save_startup_snapshot(&snap_conflict_local).unwrap();

    let mut slowdowns_by_boot = std::collections::BTreeMap::new();
    // Reversed order relative to SQLite sort order: must still classify as Identical.
    slowdowns_by_boot.insert(boot_a.boot_id.clone(), vec![sa1, sa2]);

    let archive = HistoryArchive {
        format_version: LATEST_ARCHIVE_FORMAT_VERSION,
        exported_at_utc: ts("2026-12-14T00:00:00Z"),
        stats: HistoryStats::default(),
        boots: vec![
            boot_d.clone(),
            boot_c.clone(),
            boot_b_imported.clone(),
            boot_a.clone(),
        ],
        slowdowns_by_boot,
        attributions_by_boot: Some(std::collections::BTreeMap::new()),
        baselines: vec![
            base_new.clone(),
            base_conflict_imported.clone(),
            base_same.clone(),
        ],
        startup_snapshots: vec![
            snap_new.clone(),
            snap_conflict_imported.clone(),
            snap_same.clone(),
        ],
        latest_startup_snapshot: Some(snap_new.clone()),
    };

    // Dry-run plan reports exact conflicts without mutating local DB.
    let plan = local.plan_import(&archive).unwrap();
    assert_eq!(plan.new_boots, 1);
    assert_eq!(plan.identical_boots, 1);
    assert_eq!(
        plan.conflicting_boot_ids,
        vec![boot_c.boot_id.clone(), boot_b_local.boot_id.clone()]
    );
    assert_eq!(plan.new_baselines, 1);
    assert_eq!(plan.identical_baselines, 1);
    assert_eq!(plan.conflicting_baseline_ids, vec!["chg-diff".to_string()]);
    assert_eq!(plan.new_snapshots, 1);
    assert_eq!(plan.identical_snapshots, 1);
    assert_eq!(
        plan.conflicting_snapshots,
        vec![SnapshotConflictKey::from_inventory(&snap_conflict_local)]
    );
    assert!(plan.has_conflicts());
    assert_eq!(local.get_boot(&boot_d.boot_id).unwrap(), None);

    // Policy 1: KeepLocal inserts only new records and preserves all conflicting local data.
    let keep = local
        .apply_import(&archive, ConflictPolicy::KeepLocal)
        .unwrap();
    assert_eq!(keep.boots_inserted, 1);
    assert_eq!(keep.boots_overwritten, 0);
    assert_eq!(keep.boots_skipped, 3);
    assert_eq!(keep.baselines_inserted, 1);
    assert_eq!(keep.baselines_skipped, 2);
    assert_eq!(keep.snapshots_inserted, 1);
    assert_eq!(keep.snapshots_skipped, 2);
    assert_eq!(local.get_boot(&boot_d.boot_id).unwrap(), Some(boot_d));
    assert_eq!(
        local.get_boot(&boot_b_local.boot_id).unwrap(),
        Some(boot_b_local.clone())
    );
    assert_eq!(
        local.get_attribution(&boot_c.boot_id).unwrap(),
        Some(attr_c_local)
    );
    assert_eq!(
        local.get_change_baseline("chg-diff").unwrap(),
        Some(base_conflict_local)
    );
    assert_eq!(local.stats().unwrap().snapshot_count, 3);

    // Policy 2: OverwriteWithImported replaces all conflicting records cleanly (no duplicate snapshots).
    let overwrite = local
        .apply_import(&archive, ConflictPolicy::OverwriteWithImported)
        .unwrap();
    assert_eq!(overwrite.boots_inserted, 0);
    assert_eq!(overwrite.boots_overwritten, 2);
    assert_eq!(overwrite.boots_skipped, 2);
    assert_eq!(overwrite.baselines_overwritten, 1);
    assert_eq!(overwrite.snapshots_overwritten, 1);

    assert_eq!(
        local.get_boot(&boot_b_imported.boot_id).unwrap(),
        Some(boot_b_imported)
    );
    assert_eq!(local.get_attribution(&boot_c.boot_id).unwrap(), None);
    assert_eq!(
        local.get_change_baseline("chg-diff").unwrap(),
        Some(base_conflict_imported)
    );
    assert_eq!(local.stats().unwrap().snapshot_count, 3);
    assert_eq!(
        local
            .startup_snapshot_before(ts("2026-12-11T10:00:00Z"))
            .unwrap(),
        Some(snap_conflict_imported)
    );

    // Immediately re-planning must report zero new records and zero conflicts.
    let after_plan = local.plan_import(&archive).unwrap();
    assert_eq!(after_plan.total_new(), 0);
    assert_eq!(after_plan.total_conflicts(), 0);
}

#[test]
fn import_accepts_legacy_v0_json_and_preserves_local_attribution() {
    let local = HistoryStore::open_in_memory().unwrap();
    let boot = sample_boot(
        "2026-12-15T08:00:00.000Z",
        "2026-12-15T08:01:00.000Z",
        BootType::Cold,
        19_000,
    );
    let attr = sample_attribution("2026-12-15T08:00:11.000Z");
    let snap = sample_inventory("2026-12-15T09:00:00Z", "legacy-item", StartupState::Enabled);
    local
        .ingest_telemetry_batch(&[BootTelemetryEntry {
            boot: boot.clone(),
            slowdowns: None,
            attribution: Some(attr.clone()),
        }])
        .unwrap();

    // Unversioned <= v3.8.0 export JSON: no format_version, no attributions_by_boot, no startup_snapshots.
    let legacy_same_json = serde_json::json!({
        "exported_at_utc": "2026-12-15T10:00:00Z",
        "stats": {
            "boot_count": 1,
            "oldest_boot_utc": boot.boot_start_utc,
            "newest_boot_utc": boot.boot_start_utc,
            "snapshot_count": 1,
            "baseline_count": 0
        },
        "boots": [boot],
        "slowdowns_by_boot": {},
        "baselines": [],
        "latest_startup_snapshot": snap
    })
    .to_string();

    let v0 = HistoryArchive::from_json_str(&legacy_same_json).unwrap();
    assert_eq!(v0.format_version, 0);
    assert!(v0.attributions_by_boot.is_none());
    assert_eq!(v0.effective_snapshots().len(), 1);

    // Matching boot in v0 must NOT be flagged as a conflict just because local has attribution.
    let plan = local.plan_import(&v0).unwrap();
    assert_eq!(plan.identical_boots, 1);
    assert_eq!(plan.new_snapshots, 1);
    assert!(!plan.has_conflicts());

    // Even when v0 boot differs and user chooses OverwriteWithImported, local attribution survives.
    let mut v0_modified = v0.clone();
    v0_modified.boots[0].phases.main_path_ms = 21_000;
    let conflict_plan = local.plan_import(&v0_modified).unwrap();
    assert_eq!(
        conflict_plan.conflicting_boot_ids,
        vec![boot.boot_id.clone()]
    );

    let report = local
        .apply_import(&v0_modified, ConflictPolicy::OverwriteWithImported)
        .unwrap();
    assert_eq!(report.boots_overwritten, 1);
    assert_eq!(report.snapshots_inserted, 1);
    assert_eq!(
        local
            .get_boot(&boot.boot_id)
            .unwrap()
            .unwrap()
            .phases
            .main_path_ms,
        21_000
    );
    assert_eq!(local.get_attribution(&boot.boot_id).unwrap(), Some(attr));
    assert_eq!(local.latest_startup_snapshot().unwrap(), Some(snap));
}

#[test]
fn archive_validation_rejects_future_versions_duplicates_and_orphans() {
    let store = HistoryStore::open_in_memory().unwrap();
    let boot = sample_boot(
        "2026-12-16T08:00:00.000Z",
        "2026-12-16T08:01:00.000Z",
        BootType::Cold,
        15_000,
    );

    // Future archive version.
    let future_json = serde_json::json!({
        "format_version": LATEST_ARCHIVE_FORMAT_VERSION + 1,
        "exported_at_utc": "2027-01-01T00:00:00Z",
        "boots": []
    })
    .to_string();
    assert!(matches!(
        HistoryArchive::from_json_str(&future_json),
        Err(StorageError::UnsupportedArchiveVersion {
            found,
            max_supported,
        }) if found == LATEST_ARCHIVE_FORMAT_VERSION + 1
            && max_supported == LATEST_ARCHIVE_FORMAT_VERSION
    ));

    // Duplicate boot_id.
    let mut dup_boots = store.export_archive().unwrap();
    dup_boots.boots = vec![boot.clone(), boot.clone()];
    assert!(matches!(
        store.plan_import(&dup_boots),
        Err(StorageError::InvalidArchive(msg)) if msg.contains("duplicate boot_id")
    ));

    // Orphan slowdown entry.
    let mut orphan_slowdown = store.export_archive().unwrap();
    orphan_slowdown.slowdowns_by_boot.insert(
        "missing-boot".to_string(),
        vec![sample_slowdown(
            "2026-12-16T08:00:00.000Z",
            101,
            "x.exe",
            100,
            200,
        )],
    );
    assert!(matches!(
        store.apply_import(&orphan_slowdown, ConflictPolicy::OverwriteWithImported),
        Err(StorageError::InvalidArchive(msg)) if msg.contains("orphan slowdown")
    ));
    assert_eq!(store.stats().unwrap().boot_count, 0);

    // Orphan attribution entry.
    let mut orphan_attr = store.export_archive().unwrap();
    orphan_attr.attributions_by_boot = Some(std::collections::BTreeMap::from([(
        "missing-boot".to_string(),
        sample_attribution("2026-12-16T08:00:08.000Z"),
    )]));
    assert!(matches!(
        store.plan_import(&orphan_attr),
        Err(StorageError::InvalidArchive(msg)) if msg.contains("orphan attribution")
    ));

    // Duplicate change baseline id.
    let base = sample_baseline("dup-b", "2026-12-16T09:00:00Z", "app");
    let mut dup_baselines = store.export_archive().unwrap();
    dup_baselines.baselines = vec![base.clone(), base];
    assert!(matches!(
        store.plan_import(&dup_baselines),
        Err(StorageError::InvalidArchive(msg)) if msg.contains("duplicate change baseline")
    ));

    // Conflicting duplicate snapshot at the same natural key.
    let mut dup_snaps = store.export_archive().unwrap();
    dup_snaps.startup_snapshots = vec![
        sample_inventory("2026-12-16T10:00:00Z", "app", StartupState::Enabled),
        sample_inventory("2026-12-16T10:00:00Z", "app", StartupState::Disabled),
    ];
    assert!(matches!(
        store.plan_import(&dup_snaps),
        Err(StorageError::InvalidArchive(msg)) if msg.contains("conflicting duplicate startup snapshot")
    ));
}
