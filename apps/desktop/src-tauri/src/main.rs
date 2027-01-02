#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dto;
mod error;

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use boottime_app::{
    should_auto_elevate, AppPaths, BootTimeApp, PostRunConfig, PostRunMode, SyncPolicy,
};
use boottime_core::{
    parse_boottime_launch_uri, AclStatus, AppIntegrationHost, BackgroundSettings, BootComparison,
    BootRecord, ChangeBaseline, LaunchTarget, SlowdownRankingEntry, StartupInventory,
    BOOTTIME_AUMID,
};
use boottime_storage::{
    append_log, default_db_path, ConflictPolicy, HistoryStore, ImportPlan, ImportReport,
};
use boottime_win::{apply_window_mica, set_current_process_aumid, WindowsHost};
use tauri::State;

use crate::dto::{
    BootDetailDto, BootOverviewDto, DashboardSnapshotDto, ExportHistoryResultDto,
    ExportLogResultDto, LoadProgressDto, McpConfigDto, PickedHistoryImportDto, ToggleResultDto,
    WindowVisualEffectsDto,
};
use crate::error::CommandError;

const EMBEDDED_ICON_PNG: &[u8] = include_bytes!("../icons/icon.png");

fn build_gui_paths(db_path: String) -> AppPaths {
    let current_exe = std::env::current_exe().ok();
    let exe_dir = current_exe
        .as_deref()
        .and_then(|path| path.parent().map(Path::to_path_buf));
    let exe_path = current_exe
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "BootTime.exe".to_string());

    AppPaths {
        db_path,
        exe_path,
        gui_exe_path: None,
        exe_dir,
        icon_png_path: None,
        embedded_icon_png: Some(EMBEDDED_ICON_PNG),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
    }
}

struct StagedHistoryImport {
    token: String,
    raw_json: String,
}

struct AppState {
    app: BootTimeApp<WindowsHost>,
    launch_target: Mutex<Option<LaunchTarget>>,
    staged_import: Mutex<Option<StagedHistoryImport>>,
    staged_import_seq: AtomicU64,
    supports_mica: bool,
}

impl AppState {
    fn open_default(launch_target: Option<LaunchTarget>) -> Result<Self, CommandError> {
        let db_path_buf = default_db_path();
        let store = HistoryStore::open(&db_path_buf)?;
        let paths = build_gui_paths(db_path_buf.to_string_lossy().into_owned());
        let app = BootTimeApp::new(WindowsHost::new(), store, paths);
        let supports_mica = app.get_system_appearance().supports_mica;
        Ok(Self {
            app,
            launch_target: Mutex::new(launch_target),
            staged_import: Mutex::new(None),
            staged_import_seq: AtomicU64::new(1),
            supports_mica,
        })
    }

    fn stage_import(&self, raw_json: String) -> Result<String, CommandError> {
        let seq = self.staged_import_seq.fetch_add(1, Ordering::Relaxed);
        let token = format!("import-{seq}");
        let mut guard = self
            .staged_import
            .lock()
            .map_err(|_| CommandError::Internal("staged import lock poisoned".to_string()))?;
        *guard = Some(StagedHistoryImport {
            token: token.clone(),
            raw_json,
        });
        Ok(token)
    }

    fn take_staged_import(&self, token: &str) -> Result<String, CommandError> {
        let mut guard = self
            .staged_import
            .lock()
            .map_err(|_| CommandError::Internal("staged import lock poisoned".to_string()))?;
        match guard.take() {
            Some(staged) if staged.token == token => Ok(staged.raw_json),
            Some(other) => {
                *guard = Some(other);
                Err(CommandError::Internal(
                    "staged import token mismatch or expired".to_string(),
                ))
            }
            None => Err(CommandError::Internal(
                "no staged history import found".to_string(),
            )),
        }
    }

    fn clear_staged_import(&self, token: &str) -> Result<(), CommandError> {
        let mut guard = self
            .staged_import
            .lock()
            .map_err(|_| CommandError::Internal("staged import lock poisoned".to_string()))?;
        if guard.as_ref().is_some_and(|s| s.token == token) {
            *guard = None;
        }
        Ok(())
    }
}

async fn run_blocking<T, F>(state: &State<'_, Arc<AppState>>, task: F) -> Result<T, CommandError>
where
    T: Send + 'static,
    F: FnOnce(Arc<AppState>) -> Result<T, CommandError> + Send + 'static,
{
    let state_arc = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || task(state_arc))
        .await
        .map_err(|err| CommandError::Internal(format!("background command task failed: {err}")))?
}

#[tauri::command]
async fn get_cached_dashboard(
    state: State<'_, Arc<AppState>>,
) -> Result<DashboardSnapshotDto, CommandError> {
    run_blocking(&state, |s| Ok(s.app.get_cached_dashboard()?.into())).await
}

#[tauri::command]
async fn refresh_live_dashboard(
    app_handle: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<DashboardSnapshotDto, CommandError> {
    use tauri::Emitter;
    let emit_handle = app_handle.clone();
    run_blocking(&state, move |s| {
        let snapshot = s.app.refresh_live_dashboard(&mut |progress| {
            let dto = LoadProgressDto::from(progress);
            let _ = emit_handle.emit("boottime://load-progress", &dto);
        })?;
        Ok(snapshot.into())
    })
    .await
}

#[tauri::command]
async fn get_boot_overview(
    state: State<'_, Arc<AppState>>,
) -> Result<BootOverviewDto, CommandError> {
    run_blocking(&state, |s| Ok(s.app.get_boot_overview()?.into())).await
}

#[tauri::command]
async fn list_boots(
    state: State<'_, Arc<AppState>>,
    limit: Option<usize>,
) -> Result<Vec<BootRecord>, CommandError> {
    run_blocking(&state, move |s| {
        Ok(s.app.list_boots(limit, SyncPolicy::SyncBeforeRead)?)
    })
    .await
}

#[tauri::command]
async fn get_boot_detail(
    state: State<'_, Arc<AppState>>,
    boot_id: Option<String>,
) -> Result<BootDetailDto, CommandError> {
    run_blocking(&state, move |s| {
        Ok(s.app
            .get_boot_detail(boot_id.as_deref(), SyncPolicy::CacheFirst)?
            .into())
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
    run_blocking(&state, move |s| {
        Ok(s.app.compare_boots(
            before_boot_id.as_deref(),
            after_boot_id.as_deref(),
            baseline_id.as_deref(),
            window,
            SyncPolicy::CacheFirst,
        )?)
    })
    .await
}

#[tauri::command]
async fn get_slowdown_ranking(
    state: State<'_, Arc<AppState>>,
    limit_boots: Option<usize>,
    top: Option<usize>,
) -> Result<Vec<SlowdownRankingEntry>, CommandError> {
    run_blocking(&state, move |s| {
        Ok(s.app.get_slowdown_ranking(limit_boots, top)?)
    })
    .await
}

#[tauri::command]
async fn list_startup_items(
    state: State<'_, Arc<AppState>>,
    include_advanced: Option<bool>,
) -> Result<StartupInventory, CommandError> {
    run_blocking(&state, move |s| {
        Ok(s.app
            .list_startup_items(include_advanced.unwrap_or(false))?)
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
    run_blocking(&state, move |s| {
        Ok(s.app.toggle_startup_item(&item_id, enabled, note)?.into())
    })
    .await
}

#[tauri::command]
async fn list_change_history(
    state: State<'_, Arc<AppState>>,
    limit: Option<usize>,
) -> Result<Vec<ChangeBaseline>, CommandError> {
    run_blocking(&state, move |s| Ok(s.app.list_change_history(limit)?)).await
}

#[tauri::command]
async fn get_acl_status(state: State<'_, Arc<AppState>>) -> Result<AclStatus, CommandError> {
    run_blocking(&state, |s| Ok(s.app.get_acl_status()?)).await
}

#[tauri::command]
async fn grant_acl(state: State<'_, Arc<AppState>>) -> Result<AclStatus, CommandError> {
    run_blocking(&state, |s| match s.app.grant_acl() {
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
            Err(err.into())
        }
    })
    .await
}

#[tauri::command]
async fn restore_acl(state: State<'_, Arc<AppState>>) -> Result<AclStatus, CommandError> {
    run_blocking(&state, |s| match s.app.restore_acl() {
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
            Err(err.into())
        }
    })
    .await
}

#[tauri::command]
fn get_mcp_config(state: State<'_, Arc<AppState>>) -> Result<McpConfigDto, CommandError> {
    Ok(state.app.get_mcp_config()?.into())
}

#[tauri::command]
async fn export_history_json(state: State<'_, Arc<AppState>>) -> Result<String, CommandError> {
    run_blocking(&state, |s| {
        Ok(s.app.export_history_json(SyncPolicy::CacheFirst)?)
    })
    .await
}

#[tauri::command]
async fn export_history_to_file(
    state: State<'_, Arc<AppState>>,
) -> Result<ExportHistoryResultDto, CommandError> {
    run_blocking(&state, |s| {
        Ok(s.app.export_history_to_file(SyncPolicy::CacheFirst)?.into())
    })
    .await
}

#[tauri::command]
async fn reveal_exported_file(
    state: State<'_, Arc<AppState>>,
    path: String,
) -> Result<(), CommandError> {
    run_blocking(&state, move |s| Ok(s.app.reveal_exported_file(&path)?)).await
}

#[tauri::command]
async fn plan_history_import(
    state: State<'_, Arc<AppState>>,
    raw_json: String,
) -> Result<ImportPlan, CommandError> {
    run_blocking(&state, move |s| {
        Ok(s.app.plan_history_import_json(&raw_json)?)
    })
    .await
}

fn log_import_report(report: &ImportReport) {
    append_log(
        "info",
        "import.history",
        &format!(
            "policy={:?} boots=+{}/~{}/={} baselines=+{}/~{}/={} snapshots=+{}/~{}/={}",
            report.policy,
            report.boots_inserted,
            report.boots_overwritten,
            report.boots_skipped,
            report.baselines_inserted,
            report.baselines_overwritten,
            report.baselines_skipped,
            report.snapshots_inserted,
            report.snapshots_overwritten,
            report.snapshots_skipped,
        ),
    );
}

#[tauri::command]
async fn apply_history_import(
    state: State<'_, Arc<AppState>>,
    raw_json: String,
    policy: ConflictPolicy,
) -> Result<ImportReport, CommandError> {
    run_blocking(&state, move |s| {
        match s.app.apply_history_import_json(&raw_json, policy) {
            Ok(report) => {
                log_import_report(&report);
                Ok(report)
            }
            Err(err) => {
                append_log("error", "import.history", &format!("import failed: {err}"));
                Err(err.into())
            }
        }
    })
    .await
}

#[tauri::command]
async fn pick_and_plan_history_import(
    window: tauri::WebviewWindow,
    state: State<'_, Arc<AppState>>,
    title: String,
    filter_label: String,
) -> Result<Option<PickedHistoryImportDto>, CommandError> {
    #[cfg(windows)]
    let owner_hwnd = window.hwnd().ok().map(|h| h.0 as isize);
    #[cfg(not(windows))]
    let owner_hwnd: Option<isize> = {
        let _ = window;
        None
    };

    run_blocking(&state, move |s| {
        let Some(path) = s
            .app
            .host()
            .pick_history_import_file(owner_hwnd, &title, &filter_label)
            .map_err(boottime_app::AppError::from)?
        else {
            return Ok(None);
        };
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "boottime-history.json".to_string());
        let raw_json = s.app.read_history_import_file_bounded(&path)?;
        let plan = s.app.plan_history_import_json(&raw_json)?;
        let token = s.stage_import(raw_json)?;
        Ok(Some(PickedHistoryImportDto {
            token,
            file_name,
            plan,
        }))
    })
    .await
}

#[tauri::command]
async fn apply_staged_history_import(
    state: State<'_, Arc<AppState>>,
    token: String,
    policy: ConflictPolicy,
) -> Result<ImportReport, CommandError> {
    run_blocking(&state, move |s| {
        let raw_json = s.take_staged_import(&token)?;
        match s.app.apply_history_import_json(&raw_json, policy) {
            Ok(report) => {
                log_import_report(&report);
                Ok(report)
            }
            Err(err) => {
                append_log("error", "import.history", &format!("import failed: {err}"));
                Err(err.into())
            }
        }
    })
    .await
}

#[tauri::command]
async fn clear_staged_history_import(
    state: State<'_, Arc<AppState>>,
    token: String,
) -> Result<(), CommandError> {
    run_blocking(&state, move |s| s.clear_staged_import(&token)).await
}

#[tauri::command]
async fn get_background_settings(
    state: State<'_, Arc<AppState>>,
) -> Result<BackgroundSettings, CommandError> {
    run_blocking(&state, |s| Ok(s.app.get_background_settings()?)).await
}

#[tauri::command]
async fn set_startup_task_enabled(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
) -> Result<BackgroundSettings, CommandError> {
    run_blocking(&state, move |s| {
        Ok(s.app.set_startup_task_enabled(enabled)?)
    })
    .await
}

#[tauri::command]
async fn set_post_boot_notify_enabled(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
) -> Result<BackgroundSettings, CommandError> {
    run_blocking(&state, move |s| {
        Ok(s.app.set_post_boot_notify_enabled(enabled)?)
    })
    .await
}

#[tauri::command]
async fn set_hibernate_notify_enabled(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
) -> Result<BackgroundSettings, CommandError> {
    run_blocking(&state, move |s| {
        Ok(s.app.set_hibernate_notify_enabled(enabled)?)
    })
    .await
}

#[tauri::command]
async fn set_preferred_language(
    state: State<'_, Arc<AppState>>,
    lang: String,
) -> Result<(), CommandError> {
    run_blocking(&state, move |s| Ok(s.app.set_preferred_language(&lang)?)).await
}

#[tauri::command]
async fn send_test_boot_notification(
    state: State<'_, Arc<AppState>>,
    lang: Option<String>,
) -> Result<(), CommandError> {
    run_blocking(&state, move |s| {
        let _ = s.app.send_test_boot_notification(lang.as_deref(), true)?;
        Ok(())
    })
    .await
}

#[tauri::command]
async fn repair_windows_identity(
    state: State<'_, Arc<AppState>>,
) -> Result<BackgroundSettings, CommandError> {
    run_blocking(&state, |s| Ok(s.app.repair_windows_identity()?)).await
}

#[tauri::command]
async fn set_always_run_as_admin(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
) -> Result<BackgroundSettings, CommandError> {
    run_blocking(&state, move |s| {
        Ok(s.app.set_always_run_as_admin(enabled)?)
    })
    .await
}

#[tauri::command]
async fn relaunch_as_admin(
    app_handle: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<bool, CommandError> {
    let relaunched = run_blocking(&state, |s| Ok(s.app.relaunch_as_admin()?)).await?;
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
    run_blocking(&state, move |s| Ok(s.app.open_windows_settings(&uri)?)).await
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
    run_blocking(&state, |s| Ok(s.app.get_system_appearance())).await
}

#[tauri::command]
async fn set_window_visual_effects(
    window: tauri::WebviewWindow,
    state: State<'_, Arc<AppState>>,
    transparency: bool,
    dark_mode: bool,
) -> Result<WindowVisualEffectsDto, CommandError> {
    let theme = if dark_mode {
        tauri::Theme::Dark
    } else {
        tauri::Theme::Light
    };
    let _ = window.set_theme(Some(theme));

    #[cfg(target_os = "windows")]
    {
        let want_mica = transparency && state.supports_mica;
        let win_for_ui = window.clone();
        let mica_applied = tauri::async_runtime::spawn_blocking(move || {
            let (tx, rx) = std::sync::mpsc::channel();
            let win_inner = win_for_ui.clone();
            if win_for_ui
                .run_on_main_thread(move || {
                    let applied = win_inner.hwnd().ok().is_some_and(|hwnd| {
                        apply_window_mica(hwnd.0 as isize, want_mica, dark_mode)
                    });
                    let _ = tx.send(applied);
                })
                .is_err()
            {
                return false;
            }
            rx.recv().unwrap_or(false)
        })
        .await
        .unwrap_or(false);

        if mica_applied {
            let _ = window.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
        } else {
            let bg = if dark_mode {
                tauri::window::Color(32, 32, 32, 255)
            } else {
                tauri::window::Color(243, 243, 243, 255)
            };
            let _ = window.set_background_color(Some(bg));
        }
        Ok(WindowVisualEffectsDto { mica_applied })
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (transparency, state);
        Ok(WindowVisualEffectsDto {
            mica_applied: false,
        })
    }
}

#[tauri::command]
async fn get_update_settings(
    state: State<'_, Arc<AppState>>,
) -> Result<boottime_core::UpdateSettings, CommandError> {
    run_blocking(&state, |s| Ok(s.app.get_update_settings(true)?)).await
}

#[tauri::command]
async fn set_auto_check_updates(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
) -> Result<boottime_core::UpdateSettings, CommandError> {
    run_blocking(&state, move |s| {
        Ok(s.app.set_auto_check_updates(true, enabled)?)
    })
    .await
}

#[tauri::command]
async fn set_include_prereleases(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
) -> Result<boottime_core::UpdateSettings, CommandError> {
    run_blocking(&state, move |s| {
        Ok(s.app.set_include_prereleases(true, enabled)?)
    })
    .await
}

#[tauri::command]
async fn skip_update_version(
    state: State<'_, Arc<AppState>>,
    version: Option<String>,
) -> Result<boottime_core::UpdateSettings, CommandError> {
    run_blocking(&state, move |s| {
        Ok(s.app.skip_update_version(true, version)?)
    })
    .await
}

#[tauri::command]
async fn check_for_updates(
    state: State<'_, Arc<AppState>>,
) -> Result<boottime_core::UpdateCheckResult, CommandError> {
    run_blocking(&state, |s| {
        match s.app.check_for_updates(true, None, None) {
            Ok(res) => {
                append_log(
                    "info",
                    "update.check",
                    &format!(
                        "current={} latest={:?} prerelease={:?} available={} should_notify={}",
                        res.current_version,
                        res.latest.as_ref().map(|r| r.version.as_str()),
                        res.latest.as_ref().map(|r| r.prerelease),
                        res.update_available,
                        res.should_notify
                    ),
                );
                Ok(res)
            }
            Err(err) => {
                append_log("error", "update.check", &format!("check failed: {err}"));
                Err(err.into())
            }
        }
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
    let res = run_blocking(&state, move |s| {
        Ok(s.app
            .apply_update_with_progress(true, &release, None, &mut |progress| {
                let _ = emit_handle.emit("boottime://update-progress", &progress);
            })?)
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
    run_blocking(&state, |s| {
        let res = s.app.export_logs_to_file()?;
        append_log(
            "info",
            "export.logs",
            &format!("exported logs to {}", res.path),
        );
        Ok(res.into())
    })
    .await
}

#[tauri::command]
async fn open_external_url(
    state: State<'_, Arc<AppState>>,
    url: String,
) -> Result<(), CommandError> {
    run_blocking(&state, move |s| Ok(s.app.open_external_url(&url)?)).await
}

fn main() {
    set_current_process_aumid(BOOTTIME_AUMID);

    let args: Vec<String> = std::env::args().skip(1).collect();
    let host = WindowsHost::new();

    if args.iter().any(|a| a == "--unregister-app") {
        if let Ok(store) = HistoryStore::open_in_memory() {
            let app = BootTimeApp::new(host, store, build_gui_paths(":memory:".to_string()));
            let _ = app.unregister_app();
        }
        return;
    }

    if args.iter().any(|a| a == "--register-defaults") {
        if let Ok(store) = HistoryStore::open_in_memory() {
            let app = BootTimeApp::new(host, store, build_gui_paths(":memory:".to_string()));
            let _ = app.register_defaults();
        }
        return;
    }

    if args.iter().any(|a| a == "--post-boot") {
        let db_path = default_db_path();
        if let Ok(store) = HistoryStore::open(&db_path) {
            let paths = build_gui_paths(db_path.to_string_lossy().into_owned());
            let app = BootTimeApp::new(host, store, paths);
            match app.run_post_run_worker(PostRunMode::Boot, PostRunConfig::boot()) {
                Ok(sent) => {
                    append_log("info", "post-boot", &format!("completed (notified={sent})"))
                }
                Err(err) => append_log("error", "post-boot", &format!("failed: {err}")),
            }
        }
        return;
    }

    if args.iter().any(|a| a == "--post-resume") {
        let db_path = default_db_path();
        if let Ok(store) = HistoryStore::open(&db_path) {
            let paths = build_gui_paths(db_path.to_string_lossy().into_owned());
            let app = BootTimeApp::new(host, store, paths);
            match app.run_post_run_worker(
                PostRunMode::HibernateResume,
                PostRunConfig::hibernate_resume(),
            ) {
                Ok(sent) => append_log(
                    "info",
                    "post-resume",
                    &format!("completed (notified={sent})"),
                ),
                Err(err) => append_log("error", "post-resume", &format!("failed: {err}")),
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
    if should_auto_elevate(always_run_as_admin, is_elevated, &args) {
        let exe_path = build_gui_paths(String::new()).exe_path;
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
    app_state.app.self_heal_windows_identity();
    app_state.app.ensure_wpn_handler_primed();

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
            plan_history_import,
            apply_history_import,
            pick_and_plan_history_import,
            apply_staged_history_import,
            clear_staged_history_import,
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
            set_window_visual_effects,
            get_update_settings,
            set_auto_check_updates,
            set_include_prereleases,
            skip_update_version,
            check_for_updates,
            apply_update,
            open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running BootTime desktop application");
}
