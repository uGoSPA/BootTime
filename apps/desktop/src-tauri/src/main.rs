#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod dto;
mod error;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use boottime_core::{
    AclStatus, BootComparison, BootRecord, ChangeBaseline, SlowdownRankingEntry, StartupInventory,
};
use boottime_storage::{default_db_path, HistoryStore};
use boottime_win::WindowsHost;
use tauri::State;

use crate::dto::{BootDetailDto, BootOverviewDto, McpConfigDto, ToggleResultDto};
use crate::error::CommandError;

struct AppState {
    host: WindowsHost,
    store: Mutex<HistoryStore>,
    db_path: String,
    exe_dir: Option<PathBuf>,
}

impl AppState {
    fn open_default() -> Result<Self, CommandError> {
        let db_path_buf = default_db_path();
        let store = HistoryStore::open(&db_path_buf)?;
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(Path::to_path_buf));

        Ok(Self {
            host: WindowsHost::new(),
            store: Mutex::new(store),
            db_path: db_path_buf.to_string_lossy().into_owned(),
            exe_dir,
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
    run_blocking(&state, |app| commands::grant_acl(&app.host)).await
}

#[tauri::command]
async fn restore_acl(state: State<'_, Arc<AppState>>) -> Result<AclStatus, CommandError> {
    run_blocking(&state, |app| commands::restore_acl(&app.host)).await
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

fn main() {
    let app_state = Arc::new(AppState::open_default().unwrap_or_else(|err| {
        eprintln!("failed to initialize BootTime history database: {err}");
        std::process::exit(1);
    }));

    tauri::Builder::default()
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running BootTime desktop application");
}
