use std::path::PathBuf;

use boottime_core::default_app_data_dir;

/// Returns the default on-demand SQLite history database path for the current platform.
///
/// - Windows: `%LOCALAPPDATA%\BootTime\history.db` (fallback: `%USERPROFILE%\AppData\Local\BootTime\history.db`, then temp dir)
/// - Linux/Unix: `$XDG_DATA_HOME/boottime/history.db` (fallback: `$HOME/.local/share/boottime/history.db`, then temp dir)
pub fn default_db_path() -> PathBuf {
    default_app_data_dir().join("history.db")
}

/// Returns the default path for the materialized transparent PNG icon used in Windows Toast
/// notifications and Settings (`%LOCALAPPDATA%\BootTime\icons\boottime.png` on Windows).
pub fn default_notification_icon_path() -> PathBuf {
    default_app_data_dir().join("icons").join("boottime.png")
}

/// Returns the default path for BootTime's rotating diagnostic log
/// (`%LOCALAPPDATA%\BootTime\logs\boottime.log` on Windows).
pub fn default_log_path() -> PathBuf {
    default_app_data_dir().join("logs").join("boottime.log")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_paths_share_canonical_app_data_dir() {
        let base = default_app_data_dir();
        assert_eq!(default_db_path(), base.join("history.db"));
        assert_eq!(
            default_notification_icon_path(),
            base.join("icons").join("boottime.png")
        );
        assert_eq!(default_log_path(), base.join("logs").join("boottime.log"));
    }
}
