use std::path::{Path, PathBuf};

use boottime_storage::{ConflictPolicy, HistoryArchive, ImportPlan, ImportReport};
use chrono::Utc;

use crate::error::AppError;
use crate::types::{ExportHistoryResult, ExportLogResult, SyncPolicy};
use crate::{BootTimeApp, BootTimeHost};

const DEFAULT_EXPORT_SYNC_BOOTS: usize = 100;

/// Maximum permitted file size for imported History Archive JSON files (64 MiB).
pub const MAX_HISTORY_IMPORT_BYTES: u64 = 64 * 1024 * 1024;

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
    /// Exports local diagnostic history as a lossless versioned [`HistoryArchive`] (syncing first
    /// only when `sync` requests it or the database is empty).
    pub fn export_history_archive(&self, sync: SyncPolicy) -> Result<HistoryArchive, AppError> {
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

        let store = self.lock_store()?;
        Ok(store.export_archive()?)
    }

    /// Serializes local history as a pretty-printed versioned JSON [`HistoryArchive`].
    pub fn export_history_json(&self, sync: SyncPolicy) -> Result<String, AppError> {
        Ok(self.export_history_archive(sync)?.to_json_pretty()?)
    }

    /// Writes a history JSON archive into `dir` with collision-avoiding naming.
    pub fn export_history_to_dir(
        &self,
        sync: SyncPolicy,
        dir: &Path,
        stem: &str,
    ) -> Result<ExportHistoryResult, AppError> {
        let archive = self.export_history_archive(sync)?;
        let json = archive.to_json_pretty()?;
        let boot_count = archive.boots.len();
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

    /// Parses a JSON [`HistoryArchive`] and computes a read-only dry-run [`ImportPlan`] against
    /// the local database without modifying any rows.
    pub fn plan_history_import_json(&self, raw_json: &str) -> Result<ImportPlan, AppError> {
        let archive = HistoryArchive::from_json_str(raw_json)?;
        let store = self.lock_store()?;
        Ok(store.plan_import(&archive)?)
    }

    /// Parses and atomically imports a JSON [`HistoryArchive`] under `policy`.
    pub fn apply_history_import_json(
        &self,
        raw_json: &str,
        policy: ConflictPolicy,
    ) -> Result<ImportReport, AppError> {
        let archive = HistoryArchive::from_json_str(raw_json)?;
        let store = self.lock_store()?;
        Ok(store.apply_import(&archive, policy)?)
    }

    /// Reads a history JSON archive file from disk after verifying it fits within
    /// [`MAX_HISTORY_IMPORT_BYTES`].
    pub fn read_history_import_file_bounded(&self, path: &Path) -> Result<String, AppError> {
        let meta = std::fs::metadata(path).map_err(|err| {
            AppError::Internal(format!(
                "failed to inspect history archive `{}`: {err}",
                path.display()
            ))
        })?;
        if meta.len() > MAX_HISTORY_IMPORT_BYTES {
            return Err(AppError::Usage(format!(
                "file exceeds the 64 MB import limit ({} bytes)",
                meta.len()
            )));
        }
        std::fs::read_to_string(path).map_err(|err| {
            AppError::Internal(format!(
                "failed to read history archive `{}`: {err}",
                path.display()
            ))
        })
    }

    /// Reads a history JSON archive file from disk and computes a dry-run [`ImportPlan`].
    pub fn plan_history_import_file(&self, path: &Path) -> Result<ImportPlan, AppError> {
        let raw_json = self.read_history_import_file_bounded(path)?;
        self.plan_history_import_json(&raw_json)
    }

    /// Reads a history JSON archive file from disk and atomically imports it under `policy`.
    pub fn apply_history_import_file(
        &self,
        path: &Path,
        policy: ConflictPolicy,
    ) -> Result<ImportReport, AppError> {
        let raw_json = self.read_history_import_file_bounded(path)?;
        self.apply_history_import_json(&raw_json, policy)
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

    /// Highlights an exported archive/log file, or the active local `history.db` / `boottime.log`,
    /// in File Explorer via [`boottime_core::AppIntegrationHost::reveal_file_in_explorer`].
    pub fn reveal_exported_file(&self, path: &str) -> Result<(), AppError> {
        let p = Path::new(path.trim());
        let valid_export_name = p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
            (n.starts_with("boottime-history") && n.ends_with(".json"))
                || (n.starts_with("boottime-logs") && n.ends_with(".log"))
        });
        let matches_db_path = !self.paths.db_path.is_empty()
            && self.paths.db_path != ":memory:"
            && p == Path::new(&self.paths.db_path);
        let matches_log_path = p == boottime_storage::default_log_path();
        if !(valid_export_name || matches_db_path || matches_log_path) || !p.is_file() {
            return Err(AppError::NotFound(format!(
                "exported file not found: {path}"
            )));
        }
        self.host.reveal_file_in_explorer(p)?;
        Ok(())
    }
}
