use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::Utc;

use crate::error::AppError;
use crate::types::{ExportHistoryResult, ExportLogResult, HistoryExportPayload, SyncPolicy};
use crate::{BootTimeApp, BootTimeHost};

const MAX_EXPORT_LIMIT: usize = 1000;
const DEFAULT_EXPORT_SYNC_BOOTS: usize = 100;

pub(crate) fn resolve_export_dir(db_path: &str) -> PathBuf {
    let home_downloads = if cfg!(windows) {
        std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Downloads"))
    } else {
        std::env::var_os("HOME").map(|p| PathBuf::from(p).join("Downloads"))
    };
    if let Some(dir) = home_downloads {
        if dir.is_dir() {
            return dir;
        }
    }
    if let Some(parent) = Path::new(db_path).parent() {
        if !parent.as_os_str().is_empty() && parent.is_dir() {
            return parent.to_path_buf();
        }
    }
    std::env::temp_dir()
}

pub(crate) fn build_unique_export_path(dir: &Path, stem: &str, ext: &str) -> (PathBuf, String) {
    let base_name = format!("{stem}.{ext}");
    let candidate = dir.join(&base_name);
    if !candidate.exists() {
        return (candidate, base_name);
    }
    for idx in 2..=999 {
        let name = format!("{stem}-{idx}.{ext}");
        let path = dir.join(&name);
        if !path.exists() {
            return (path, name);
        }
    }
    let fallback = format!("{stem}-{}.{ext}", Utc::now().timestamp_millis());
    (dir.join(&fallback), fallback)
}

/// Highlights an exported `boottime-history*.json` or `boottime-logs*.log` file in File Explorer.
pub fn reveal_exported_file(path: &str) -> Result<(), AppError> {
    let p = Path::new(path.trim());
    let valid_name = p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
        (n.starts_with("boottime-history") && n.ends_with(".json"))
            || (n.starts_with("boottime-logs") && n.ends_with(".log"))
    });
    if !valid_name || !p.is_file() {
        return Err(AppError::NotFound(format!(
            "exported file not found: {path}"
        )));
    }
    #[cfg(windows)]
    {
        let arg = format!("/select,{}", p.display());
        std::process::Command::new("explorer.exe")
            .arg(arg)
            .spawn()
            .map_err(|err| AppError::Internal(format!("failed to open File Explorer: {err}")))?;
    }
    #[cfg(not(windows))]
    {
        let _ = p;
    }
    Ok(())
}

/// Bundles active + rotated diagnostic logs with an environment header and saves to `dir`.
pub fn export_logs_to_dir(
    log_path: &Path,
    dir: &Path,
    stem: &str,
    app_version: &str,
    is_elevated: bool,
) -> Result<ExportLogResult, AppError> {
    let body = boottime_storage::read_combined_logs(log_path);
    let header = format!(
        "BootTime Diagnostic Logs\nExported: {}\nVersion: v{}\nOS: {} {}\nElevated: {}\nLog Path: {}\n",
        Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        app_version,
        std::env::consts::OS,
        std::env::consts::ARCH,
        is_elevated,
        log_path.display(),
    );
    let full = format!("{header}\n{body}");
    let line_count = full.lines().count();
    let (dest, file_name) = build_unique_export_path(dir, stem, "log");
    std::fs::write(&dest, full.as_bytes()).map_err(|err| {
        AppError::Internal(format!(
            "failed to write diagnostic log export `{}`: {err}",
            dest.display()
        ))
    })?;
    Ok(ExportLogResult {
        path: dest.to_string_lossy().into_owned(),
        file_name,
        bytes: full.len(),
        line_count,
    })
}

impl<H: BootTimeHost> BootTimeApp<H> {
    /// Serializes local history to pretty JSON (syncing first only when `sync` requests it or
    /// the database is empty).
    pub fn export_history_json(&self, sync: SyncPolicy) -> Result<String, AppError> {
        let should_sync = match sync {
            SyncPolicy::SyncBeforeRead => true,
            SyncPolicy::CacheFirst => {
                let store = self.lock_store()?;
                store.list_boots(1)?.is_empty()
            }
        };
        if should_sync {
            let _ = self.sync_telemetry(DEFAULT_EXPORT_SYNC_BOOTS);
        }

        let dump = {
            let store = self.lock_store()?;
            let stats = store.stats()?;
            let boots = store.list_boots(MAX_EXPORT_LIMIT)?;
            let mut slowdowns_by_boot = BTreeMap::new();
            for boot in &boots {
                let items = store.get_slowdowns(&boot.boot_id)?;
                if !items.is_empty() {
                    slowdowns_by_boot.insert(boot.boot_id.clone(), items);
                }
            }
            let baselines = store.list_change_baselines(MAX_EXPORT_LIMIT)?;
            let latest_startup_snapshot = store.latest_startup_snapshot()?;
            HistoryExportPayload {
                exported_at_utc: Utc::now(),
                stats,
                boots,
                slowdowns_by_boot,
                baselines,
                latest_startup_snapshot,
            }
        };

        Ok(serde_json::to_string_pretty(&dump)?)
    }

    /// Writes a history JSON dump into `dir` with collision-avoiding naming.
    pub fn export_history_to_dir(
        &self,
        sync: SyncPolicy,
        dir: &Path,
        stem: &str,
    ) -> Result<ExportHistoryResult, AppError> {
        let json = self.export_history_json(sync)?;
        let boot_count = {
            let store = self.lock_store()?;
            store.stats()?.boot_count as usize
        };
        let (dest, file_name) = build_unique_export_path(dir, stem, "json");
        std::fs::write(&dest, json.as_bytes()).map_err(|err| {
            AppError::Internal(format!(
                "failed to write history export `{}`: {err}",
                dest.display()
            ))
        })?;
        Ok(ExportHistoryResult {
            path: dest.to_string_lossy().into_owned(),
            file_name,
            bytes: json.len(),
            boot_count,
        })
    }

    /// Writes a timestamped history JSON archive to Downloads (falling back to DB dir / temp dir).
    pub fn export_history_to_file(
        &self,
        sync: SyncPolicy,
    ) -> Result<ExportHistoryResult, AppError> {
        let dir = resolve_export_dir(&self.paths.db_path);
        let stem = format!(
            "boottime-history-{}",
            chrono::Local::now().format("%Y%m%d-%H%M%S")
        );
        self.export_history_to_dir(sync, &dir, &stem)
    }

    /// Bundles diagnostic logs and saves them to Downloads (falling back to DB dir / temp dir).
    pub fn export_logs_to_file(&self) -> Result<ExportLogResult, AppError> {
        let log_path = boottime_storage::default_log_path();
        let dir = resolve_export_dir(&self.paths.db_path);
        let stem = format!(
            "boottime-logs-{}",
            chrono::Local::now().format("%Y%m%d-%H%M%S")
        );
        export_logs_to_dir(
            &log_path,
            &dir,
            &stem,
            &self.paths.app_version,
            self.host.is_process_elevated(),
        )
    }
}
