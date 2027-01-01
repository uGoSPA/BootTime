#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod dto;
mod error;
mod post_boot;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use boottime_core::{
    parse_boottime_launch_uri, AclStatus, AppIntegrationHost, BackgroundSettings, BootComparison,
    BootRecord, ChangeBaseline, LaunchTarget, SlowdownRankingEntry, StartupInventory, UpdateHost,
    BOOTTIME_AUMID,
};
use boottime_storage::{append_log, default_db_path, HistoryStore};
use boottime_win::{set_current_process_aumid, WindowsHost};
use tauri::State;

use crate::dto::{
    BootDetailDto, BootOverviewDto, DashboardSnapshotDto, ExportHistoryResultDto,
    ExportLogResultDto, LoadProgressDto, McpConfigDto, ToggleResultDto,
};
use crate::error::CommandError;

struct AppState {
    host: WindowsHost,
    store: Mutex<HistoryStore>,
    db_path: String,
    exe_dir: Option<PathBuf>,
    exe_path: String,
    launch_target: Mutex<Option<LaunchTarget>>,
}

impl AppState {
    fn open_default(launch_target: Option<LaunchTarget>) -> Result<Self, CommandError> {
        let db_path_buf = default_db_path();
        let store = HistoryStore::open(&db_path_buf)?;
        let current_exe = std::env::current_exe().ok();
        let exe_dir = current_exe
            .as_deref()
            .and_then(|path| path.parent().map(Path::to_path_buf));
        let exe_path = current_exe
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "BootTime.exe".to_string());

        Ok(Self {
            host: WindowsHost::new(),
            store: Mutex::new(store),
            db_path: db_path_buf.to_string_lossy().into_owned(),
            exe_dir,
            exe_path,
            launch_target: Mutex::new(launch_target),
        })
    }

    fn lock_store(&self) -> Result<MutexGuard<'_, HistoryStore>, CommandError> {
        self.store
            .lock()
            .map_err(|_| CommandError::Internal("history store lock poisoned".to_string()))
    }
}

async fn run_blocking<T, F>(state: &State<'_, Arc<AppState>>, task: F) -> Result<T, CommandError>
where
    T: Send + 'static,
    F: FnOnce(Arc<AppState>) -> Result<T, CommandError> + Send + 'static,
{
    let app = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || task(app))
        .await
        .map_err(|err| CommandError::Internal(format!("background command task failed: {err}")))?
}

#[tauri::command]
async fn get_cached_dashboard(
    state: State<'_, Arc<AppState>>,
) -> Result<DashboardSnapshotDto, CommandError> {
    run_blocking(&state, |app| {
        let store = app.lock_store()?;
        commands::get_cached_dashboard(&store, &app.db_path)
    })
    .await
}

#[tauri::command]
async fn refresh_live_dashboard(
    app_handle: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<DashboardSnapshotDto, CommandError> {
    use tauri::Emitter;
    let emit_handle = app_handle.clone();
    let snapshot = run_blocking(&state, move |app| {
        // Collect telemetry + full startup inventory in parallel WITHOUT holding the SQLite mutex.
        let collected = commands::collect_live_dashboard_with_progress(
            &app.host,
            &app.host,
            &app.host,
            &mut |progress| {
                let _ = emit_handle.emit("boottime://load-progress", &progress);
            },
        );
        let store = app.lock_store()?;
        let snapshot = commands::persist_and_build_live_dashboard(collected, &store, &app.db_path)?;
        let _ = emit_handle.emit(
            "boottime://load-progress",
            &LoadProgressDto {
                stage: "ready".to_string(),
                percent: 100,
            },
        );
        Ok(snapshot)
    })
    .await?;
    Ok(snapshot)
}

#[tauri::command]
async fn get_boot_overview(
    state: State<'_, Arc<AppState>>,
) -> Result<BootOverviewDto, CommandError> {
    run_blocking(&state, |app| {
        let store = app.lock_store()?;
        commands::get_boot_overview(&app.host, &app.host, &store, &app.db_path)
    })
    .await
}

#[tauri::command]
async fn list_boots(
    state: State<'_, Arc<AppState>>,
    limit: Option<usize>,
) -> Result<Vec<BootRecord>, CommandError> {
    run_blocking(&state, move |app| {
        let store = app.lock_store()?;
        commands::list_boots(&app.host, &store, limit)
    })
    .await
}

#[tauri::command]
async fn get_boot_detail(
    state: State<'_, Arc<AppState>>,
    boot_id: Option<String>,
) -> Result<BootDetailDto, CommandError> {
    run_blocking(&state, move |app| {
        let store = app.lock_store()?;
        commands::get_boot_detail(&app.host, &store, boot_id)
    })
    .await
}

#[tauri::command]
async fn compare_boots(
    state: State<'_, Arc<AppState>>,
    before_boot_id: Option<String>,
    after_boot_id: Option<String>,
    baseline_id: Option<String>,
    window: Option<usize>,
) -> Result<BootComparison, CommandError> {
    run_blocking(&state, move |app| {
        let store = app.lock_store()?;
        commands::compare_boots(
            &app.host,
            &store,
            before_boot_id,
            after_boot_id,
            baseline_id,
            window,
        )
    })
    .await
}

#[tauri::command]
async fn get_slowdown_ranking(
    state: State<'_, Arc<AppState>>,
    limit_boots: Option<usize>,
    top: Option<usize>,
) -> Result<Vec<SlowdownRankingEntry>, CommandError> {
    run_blocking(&state, move |app| {
        let store = app.lock_store()?;
        commands::get_slowdown_ranking(&app.host, &app.host, &store, limit_boots, top)
    })
    .await
}

#[tauri::command]
async fn list_startup_items(
    state: State<'_, Arc<AppState>>,
    include_advanced: Option<bool>,
) -> Result<StartupInventory, CommandError> {
    run_blocking(&state, move |app| {
        let store = app.lock_store()?;
        commands::list_startup_items(&app.host, &app.host, &store, include_advanced)
    })
    .await
}

#[tauri::command]
async fn toggle_startup_item(
    state: State<'_, Arc<AppState>>,
    item_id: String,
    enabled: bool,
    note: Option<String>,
) -> Result<ToggleResultDto, CommandError> {
    run_blocking(&state, move |app| {
        let store = app.lock_store()?;
        commands::toggle_startup_item(&app.host, &store, item_id, enabled, note)
    })
    .await
}

#[tauri::command]
async fn list_change_history(
    state: State<'_, Arc<AppState>>,
    limit: Option<usize>,
) -> Result<Vec<ChangeBaseline>, CommandError> {
    run_blocking(&state, move |app| {
        let store = app.lock_store()?;
        commands::list_change_history(&store, limit)
    })
    .await
}

#[tauri::command]
async fn get_acl_status(state: State<'_, Arc<AppState>>) -> Result<AclStatus, CommandError> {
    run_blocking(&state, |app| commands::get_acl_status(&app.host)).await
}

#[tauri::command]
async fn grant_acl(state: State<'_, Arc<AppState>>) -> Result<AclStatus, CommandError> {
    run_blocking(&state, |app| {
        let store = app.lock_store()?;
        match commands::grant_acl(&app.host, &store) {
            Ok(st) => {
                append_log(
                    "info",
                    "acl",
                    &format!("grant_acl -> {:?} (backup={})", st.state, st.backup_exists),
                );
                Ok(st)
            }
            Err(err) => {
                append_log("error", "acl", &format!("grant_acl failed: {err}"));
                Err(err)
            }
        }
    })
    .await
}

#[tauri::command]
async fn restore_acl(state: State<'_, Arc<AppState>>) -> Result<AclStatus, CommandError> {
    run_blocking(&state, |app| {
        let store = app.lock_store()?;
        match commands::restore_acl(&app.host, &store) {
            Ok(st) => {
                append_log(
                    "info",
                    "acl",
                    &format!(
                        "restore_acl -> {:?} (backup={})",
                        st.state, st.backup_exists
                    ),
                );
                Ok(st)
            }
            Err(err) => {
                append_log("error", "acl", &format!("restore_acl failed: {err}"));
                Err(err)
            }
        }
    })
    .await
}

#[tauri::command]
fn get_mcp_config(state: State<'_, Arc<AppState>>) -> Result<McpConfigDto, CommandError> {
    commands::get_mcp_config(state.exe_dir.as_deref())
}

#[tauri::command]
async fn export_history_json(state: State<'_, Arc<AppState>>) -> Result<String, CommandError> {
    run_blocking(&state, |app| {
        let store = app.lock_store()?;
        commands::export_history_json(&app.host, &store)
    })
    .await
}

#[tauri::command]
async fn export_history_to_file(
    state: State<'_, Arc<AppState>>,
) -> Result<ExportHistoryResultDto, CommandError> {
    run_blocking(&state, |app| {
        let store = app.lock_store()?;
        commands::export_history_to_file(&app.host, &store, &app.db_path)
    })
    .await
}

#[tauri::command]
async fn reveal_exported_file(path: String) -> Result<(), CommandError> {
    tauri::async_runtime::spawn_blocking(move || commands::reveal_exported_file(path))
        .await
        .map_err(|err| CommandError::Internal(format!("background command task failed: {err}")))?
}

#[tauri::command]
async fn get_background_settings(
    state: State<'_, Arc<AppState>>,
) -> Result<BackgroundSettings, CommandError> {
    run_blocking(&state, |app| {
        let store = app.lock_store()?;
        commands::get_background_settings(&app.host, &store)
    })
    .await
}

#[tauri::command]
async fn set_startup_task_enabled(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
) -> Result<BackgroundSettings, CommandError> {
    run_blocking(&state, move |app| {
        let store = app.lock_store()?;
        commands::set_startup_task_enabled(&app.host, &store, &app.exe_path, enabled)
    })
    .await
}

#[tauri::command]
async fn set_post_boot_notify_enabled(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
) -> Result<BackgroundSettings, CommandError> {
    run_blocking(&state, move |app| {
        let store = app.lock_store()?;
        commands::set_post_boot_notify_enabled(&app.host, &store, enabled)
    })
    .await
}

#[tauri::command]
async fn set_hibernate_notify_enabled(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
) -> Result<BackgroundSettings, CommandError> {
    run_blocking(&state, move |app| {
        let store = app.lock_store()?;
        commands::set_hibernate_notify_enabled(&app.host, &store, &app.exe_path, enabled)
    })
    .await
}

#[tauri::command]
async fn set_preferred_language(
    state: State<'_, Arc<AppState>>,
    lang: String,
) -> Result<(), CommandError> {
    run_blocking(&state, move |app| {
        let store = app.lock_store()?;
        commands::set_preferred_language(&store, lang)
    })
    .await
}

#[tauri::command]
async fn send_test_boot_notification(
    state: State<'_, Arc<AppState>>,
    lang: Option<String>,
) -> Result<(), CommandError> {
    run_blocking(&state, move |app| {
        let store = app.lock_store()?;
        commands::send_test_boot_notification(&app.host, &app.host, &store, &app.exe_path, lang)
    })
    .await
}

#[tauri::command]
async fn repair_windows_identity(
    state: State<'_, Arc<AppState>>,
) -> Result<BackgroundSettings, CommandError> {
    run_blocking(&state, |app| {
        let store = app.lock_store()?;
        commands::repair_windows_identity(&app.host, &store, &app.exe_path)
    })
    .await
}

#[tauri::command]
async fn set_always_run_as_admin(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
) -> Result<BackgroundSettings, CommandError> {
    run_blocking(&state, move |app| {
        let store = app.lock_store()?;
        commands::set_always_run_as_admin(&app.host, &store, enabled)
    })
    .await
}

#[tauri::command]
async fn relaunch_as_admin(
    app_handle: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<bool, CommandError> {
    let relaunched = run_blocking(&state, |app| {
        commands::relaunch_as_admin(&app.host, &app.exe_path)
    })
    .await?;

    if relaunched {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(250));
            app_handle.exit(0);
        });
    }
    Ok(relaunched)
}

#[tauri::command]
async fn open_windows_settings(
    state: State<'_, Arc<AppState>>,
    uri: String,
) -> Result<(), CommandError> {
    run_blocking(&state, move |app| {
        commands::open_windows_settings(&app.host, uri)
    })
    .await
}

#[tauri::command]
fn get_launch_target(state: State<'_, Arc<AppState>>) -> Option<LaunchTarget> {
    state
        .launch_target
        .lock()
        .ok()
        .and_then(|mut guard| guard.take())
}

#[tauri::command]
async fn get_system_appearance(
    state: State<'_, Arc<AppState>>,
) -> Result<boottime_core::SystemAppearance, CommandError> {
    run_blocking(&state, |app| Ok(commands::get_system_appearance(&app.host))).await
}

#[tauri::command]
async fn get_update_settings(
    state: State<'_, Arc<AppState>>,
) -> Result<boottime_core::UpdateSettings, CommandError> {
    run_blocking(&state, |app| {
        let store = app.lock_store()?;
        commands::get_update_settings(&store, env!("CARGO_PKG_VERSION"), Path::new(&app.exe_path))
    })
    .await
}

#[tauri::command]
async fn set_auto_check_updates(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
) -> Result<boottime_core::UpdateSettings, CommandError> {
    run_blocking(&state, move |app| {
        let store = app.lock_store()?;
        commands::set_auto_check_updates(
            &store,
            env!("CARGO_PKG_VERSION"),
            Path::new(&app.exe_path),
            enabled,
        )
    })
    .await
}

#[tauri::command]
async fn skip_update_version(
    state: State<'_, Arc<AppState>>,
    version: Option<String>,
) -> Result<boottime_core::UpdateSettings, CommandError> {
    run_blocking(&state, move |app| {
        let store = app.lock_store()?;
        commands::skip_update_version(
            &store,
            env!("CARGO_PKG_VERSION"),
            Path::new(&app.exe_path),
            version,
        )
    })
    .await
}

#[tauri::command]
async fn check_for_updates(
    state: State<'_, Arc<AppState>>,
) -> Result<boottime_core::UpdateCheckResult, CommandError> {
    run_blocking(&state, |app| {
        let latest = match app.host.fetch_release(None) {
            Ok(rel) => rel,
            Err(err) => {
                append_log(
                    "error",
                    "update.check",
                    &format!("fetch_release failed: {err}"),
                );
                return Err(err.into());
            }
        };
        let store = app.lock_store()?;
        let res = commands::finalize_update_check(
            &store,
            env!("CARGO_PKG_VERSION"),
            Path::new(&app.exe_path),
            latest,
        )?;
        append_log(
            "info",
            "update.check",
            &format!(
                "current={} latest={:?} available={} should_notify={}",
                res.current_version,
                res.latest.as_ref().map(|r| r.version.as_str()),
                res.update_available,
                res.should_notify
            ),
        );
        Ok(res)
    })
    .await
}

#[tauri::command]
async fn apply_update(
    app_handle: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    release: boottime_core::ReleaseInfo,
) -> Result<boottime_core::UpdateApplyOutcome, CommandError> {
    use tauri::Emitter;
    let target_ver = release.version.clone();
    let emit_handle = app_handle.clone();
    let res = run_blocking(&state, move |app| {
        commands::apply_update_with_progress(
            &app.host,
            Path::new(&app.exe_path),
            release,
            &mut |progress| {
                let _ = emit_handle.emit("boottime://update-progress", &progress);
            },
        )
    })
    .await;

    let outcome = match res {
        Ok(ok) => {
            append_log(
                "info",
                "update.apply",
                &format!(
                    "apply v{} ({}) ok: {}",
                    ok.applied_version, ok.asset_name, ok.message
                ),
            );
            ok
        }
        Err(err) => {
            append_log(
                "error",
                "update.apply",
                &format!("apply v{target_ver} failed: {err}"),
            );
            return Err(err);
        }
    };

    if outcome.requires_restart {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(450));
            app_handle.exit(0);
        });
    }
    Ok(outcome)
}

#[tauri::command]
async fn export_logs_to_file(
    state: State<'_, Arc<AppState>>,
) -> Result<ExportLogResultDto, CommandError> {
    run_blocking(&state, |app| {
        let res = commands::export_logs_to_file(
            &app.db_path,
            env!("CARGO_PKG_VERSION"),
            app.host.is_process_elevated(),
        )?;
        append_log(
            "info",
            "export.logs",
            &format!("exported logs to {}", res.path),
        );
        Ok(res)
    })
    .await
}

#[tauri::command]
async fn open_external_url(
    state: State<'_, Arc<AppState>>,
    url: String,
) -> Result<(), CommandError> {
    run_blocking(&state, move |app| {
        commands::open_external_url(&app.host, url)
    })
    .await
}

fn main() {
    set_current_process_aumid(BOOTTIME_AUMID);

    let args: Vec<String> = std::env::args().skip(1).collect();
    let host = WindowsHost::new();

    if args.iter().any(|a| a == "--unregister-app") {
        let _ = post_boot::run_unregister_app(&host);
        return;
    }

    if args.iter().any(|a| a == "--register-defaults") {
        let exe_path = post_boot::resolve_gui_exe_path();
        if let Ok(icon_path) = post_boot::ensure_installed_icon_png() {
            let _ = post_boot::run_register_defaults(&host, &exe_path, &icon_path);
        }
        return;
    }

    if args.iter().any(|a| a == "--post-boot") {
        let db_path = default_db_path();
        if let Ok(store) = HistoryStore::open(&db_path) {
            let exe_path = post_boot::resolve_gui_exe_path();
            if let Ok(icon_path) = post_boot::ensure_installed_icon_png() {
                match post_boot::run_post_boot_worker(
                    &host,
                    &host,
                    &store,
                    &exe_path,
                    &icon_path,
                    post_boot::PostBootConfig::default(),
                ) {
                    Ok(sent) => {
                        append_log("info", "post-boot", &format!("completed (notified={sent})"))
                    }
                    Err(err) => append_log("error", "post-boot", &format!("failed: {err}")),
                }
            }
        }
        return;
    }

    if args.iter().any(|a| a == "--post-resume") {
        let db_path = default_db_path();
        if let Ok(store) = HistoryStore::open(&db_path) {
            let exe_path = post_boot::resolve_gui_exe_path();
            if let Ok(icon_path) = post_boot::ensure_installed_icon_png() {
                match post_boot::run_post_resume_worker(
                    &host,
                    &host,
                    &store,
                    &exe_path,
                    &icon_path,
                    post_boot::PostBootConfig::hibernate_resume(),
                ) {
                    Ok(sent) => append_log(
                        "info",
                        "post-resume",
                        &format!("completed (notified={sent})"),
                    ),
                    Err(err) => append_log("error", "post-resume", &format!("failed: {err}")),
                }
            }
        }
        return;
    }

    let is_elevated = host.is_process_elevated();
    append_log(
        "info",
        "app",
        &format!(
            "launch v{} elevated={} args={:?}",
            env!("CARGO_PKG_VERSION"),
            is_elevated,
            args
        ),
    );

    let always_run_as_admin = HistoryStore::open(default_db_path())
        .ok()
        .and_then(|store| store.get_always_run_as_admin().ok())
        .unwrap_or(false);
    if post_boot::should_auto_elevate(always_run_as_admin, is_elevated, &args) {
        let exe_path = post_boot::resolve_gui_exe_path();
        if host.relaunch_as_admin(&exe_path, &args).is_ok() {
            return;
        }
    }

    let launch_target = args.iter().find_map(|a| parse_boottime_launch_uri(a));

    let app_state = Arc::new(AppState::open_default(launch_target).unwrap_or_else(|err| {
        append_log("error", "app", &format!("history db init failed: {err}"));
        eprintln!("failed to initialize BootTime history database: {err}");
        std::process::exit(1);
    }));

    // Best-effort self-heal of Windows Settings icon/AUMID/protocol registration on GUI launch
    // without re-enabling a user-disabled startup entry.
    if let Ok(icon_path) = post_boot::ensure_installed_icon_png() {
        let _ = host.ensure_windows_identity(&app_state.exe_path, &icon_path);
    }

    let needs_wpn_prime = app_state
        .lock_store()
        .ok()
        .and_then(|store| store.get_wpn_handler_primed().ok())
        .map(|primed| !primed)
        .unwrap_or(false);
    if needs_wpn_prime && host.prime_windows_notification_handler().is_ok() {
        if let Ok(store) = app_state.lock_store() {
            let _ = store.set_wpn_handler_primed(true);
        }
    }

    tauri::Builder::default()
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            get_cached_dashboard,
            refresh_live_dashboard,
            get_boot_overview,
            list_boots,
            get_boot_detail,
            compare_boots,
            get_slowdown_ranking,
            list_startup_items,
            toggle_startup_item,
            list_change_history,
            get_acl_status,
            grant_acl,
            restore_acl,
            get_mcp_config,
            export_history_json,
            export_history_to_file,
            export_logs_to_file,
            reveal_exported_file,
            get_background_settings,
            set_startup_task_enabled,
            set_post_boot_notify_enabled,
            set_hibernate_notify_enabled,
            set_preferred_language,
            send_test_boot_notification,
            repair_windows_identity,
            set_always_run_as_admin,
            relaunch_as_admin,
            open_windows_settings,
            get_launch_target,
            get_system_appearance,
            get_update_settings,
            set_auto_check_updates,
            skip_update_version,
            check_for_updates,
            apply_update,
            open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running BootTime desktop application");
}
