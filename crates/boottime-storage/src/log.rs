//! Lightweight size-capped rotating diagnostic log for BootTime.
//!
//! Never crashes callers on I/O errors: logging is strictly best-effort and writes to
//! `<data_dir>/logs/boottime.log` (rotating a single `.1` backup once the file exceeds 1 MiB).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Utc;

use crate::path::default_log_path;

/// Maximum size of the active log file before rotating to `boottime.log.1` (1 MiB).
pub const MAX_LOG_BYTES: u64 = 1_048_576;

fn rotated_log_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".1");
    path.with_file_name(name)
}

/// Appends a single timestamped diagnostic line to the default BootTime log file.
pub fn append_log(level: &str, component: &str, message: &str) {
    let path = default_log_path();
    append_log_to(&path, level, component, message);
}

/// Appends a single timestamped diagnostic line to `path`, rotating to `<path>.1` when needed.
pub fn append_log_to(path: &Path, level: &str, component: &str, message: &str) {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }

    if let Ok(meta) = fs::metadata(path) {
        if meta.len() >= MAX_LOG_BYTES {
            let backup = rotated_log_path(path);
            let _ = fs::remove_file(&backup);
            let _ = fs::rename(path, &backup);
        }
    }

    let sanitized = message.replace(['\r', '\n'], " ");
    let line = format!(
        "{} [{}] [{}] {}\n",
        Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        level.to_ascii_uppercase(),
        component,
        sanitized.trim()
    );

    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

/// Reads rotated (`<log_path>.1`) and active (`<log_path>`) diagnostic logs, plus the temporary
/// update-helper error log (`%TEMP%/boottime-update-error.log`) when present.
pub fn read_combined_logs(log_path: &Path) -> String {
    let mut sections = Vec::new();

    let backup = rotated_log_path(log_path);
    if let Ok(prev) = fs::read_to_string(&backup) {
        if !prev.trim().is_empty() {
            sections.push(format!(
                "=== Previous Log ({}) ===\n{}",
                backup.display(),
                prev.trim_end()
            ));
        }
    }

    if let Ok(current) = fs::read_to_string(log_path) {
        if !current.trim().is_empty() {
            sections.push(format!(
                "=== Current Log ({}) ===\n{}",
                log_path.display(),
                current.trim_end()
            ));
        }
    }

    let update_err_path = std::env::temp_dir().join("boottime-update-error.log");
    if let Ok(update_err) = fs::read_to_string(&update_err_path) {
        if !update_err.trim().is_empty() {
            sections.push(format!(
                "=== Update Error Log ({}) ===\n{}",
                update_err_path.display(),
                update_err.trim_end()
            ));
        }
    }

    if sections.is_empty() {
        "No diagnostic log entries recorded yet.".to_string()
    } else {
        let mut out = sections.join("\n\n");
        out.push('\n');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_rotates_and_combines_logs() {
        let dir = std::env::temp_dir().join(format!("boottime-log-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let log_path = dir.join("boottime.log");

        append_log_to(&log_path, "info", "app", "started\nwith newline");
        let combined = read_combined_logs(&log_path);
        assert!(combined.contains("[INFO] [app] started with newline"));

        // Force rotation by exceeding MAX_LOG_BYTES.
        let big = "x".repeat(MAX_LOG_BYTES as usize + 16);
        fs::write(&log_path, big).unwrap();
        append_log_to(&log_path, "error", "updater", "after rotation");

        let backup = rotated_log_path(&log_path);
        assert!(backup.exists());
        let after = read_combined_logs(&log_path);
        assert!(after.contains("=== Previous Log"));
        assert!(after.contains("=== Current Log"));
        assert!(after.contains("[ERROR] [updater] after rotation"));

        let _ = fs::remove_dir_all(&dir);
    }
}
