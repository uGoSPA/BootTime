use std::path::PathBuf;

/// Returns the default on-demand SQLite history database path for the current platform.
///
/// - Windows: `%LOCALAPPDATA%\BootTime\history.db` (fallback: `%USERPROFILE%\AppData\Local\BootTime\history.db`, then temp dir)
/// - Linux/Unix: `$XDG_DATA_HOME/boottime/history.db` (fallback: `$HOME/.local/share/boottime/history.db`, then temp dir)
pub fn default_db_path() -> PathBuf {
    #[cfg(windows)]
    {
        resolve_windows_db_path(
            std::env::var_os("LOCALAPPDATA"),
            std::env::var_os("USERPROFILE"),
            std::env::temp_dir(),
        )
    }

    #[cfg(not(windows))]
    {
        resolve_unix_db_path(
            std::env::var_os("XDG_DATA_HOME"),
            std::env::var_os("HOME"),
            std::env::temp_dir(),
        )
    }
}

/// Returns the default path for the materialized transparent PNG icon used in Windows Toast
/// notifications and Settings (`%LOCALAPPDATA%\BootTime\icons\boottime.png` on Windows).
pub fn default_notification_icon_path() -> PathBuf {
    let base_dir = default_db_path()
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base_dir.join("icons").join("boottime.png")
}

/// Returns the default path for BootTime's rotating diagnostic log
/// (`%LOCALAPPDATA%\BootTime\logs\boottime.log` on Windows).
pub fn default_log_path() -> PathBuf {
    let base_dir = default_db_path()
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base_dir.join("logs").join("boottime.log")
}

#[cfg(any(windows, test))]
fn resolve_windows_db_path(
    local_app_data: Option<std::ffi::OsString>,
    user_profile: Option<std::ffi::OsString>,
    temp_dir: PathBuf,
) -> PathBuf {
    if let Some(base) = non_empty_path(local_app_data) {
        return base.join("BootTime").join("history.db");
    }
    if let Some(profile) = non_empty_path(user_profile) {
        return profile
            .join("AppData")
            .join("Local")
            .join("BootTime")
            .join("history.db");
    }
    temp_dir.join("BootTime").join("history.db")
}

#[cfg(any(not(windows), test))]
fn resolve_unix_db_path(
    xdg_data_home: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
    temp_dir: PathBuf,
) -> PathBuf {
    if let Some(base) = non_empty_path(xdg_data_home) {
        return base.join("boottime").join("history.db");
    }
    if let Some(home_dir) = non_empty_path(home) {
        return home_dir
            .join(".local")
            .join("share")
            .join("boottime")
            .join("history.db");
    }
    temp_dir.join("boottime").join("history.db")
}

fn non_empty_path(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    value.filter(|v| !v.is_empty()).map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    #[test]
    fn unix_path_prefers_xdg_data_home() {
        let resolved = resolve_unix_db_path(
            Some(OsString::from("/custom/data")),
            Some(OsString::from("/home/alice")),
            PathBuf::from("/tmp"),
        );
        assert_eq!(resolved, PathBuf::from("/custom/data/boottime/history.db"));
    }

    #[test]
    fn unix_path_falls_back_to_home_then_temp() {
        let from_home = resolve_unix_db_path(
            Some(OsString::from("")),
            Some(OsString::from("/home/alice")),
            PathBuf::from("/tmp"),
        );
        assert_eq!(
            from_home,
            PathBuf::from("/home/alice/.local/share/boottime/history.db")
        );

        let from_temp = resolve_unix_db_path(None, Some(OsString::from("")), PathBuf::from("/tmp"));
        assert_eq!(from_temp, PathBuf::from("/tmp/boottime/history.db"));
    }

    #[test]
    fn windows_path_prefers_localappdata_then_profile_then_temp() {
        let from_local = resolve_windows_db_path(
            Some(OsString::from(r"C:\Users\Alice\AppData\Local")),
            Some(OsString::from(r"C:\Users\Alice")),
            PathBuf::from(r"C:\Temp"),
        );
        assert_eq!(
            from_local,
            PathBuf::from(r"C:\Users\Alice\AppData\Local")
                .join("BootTime")
                .join("history.db")
        );

        let from_profile = resolve_windows_db_path(
            None,
            Some(OsString::from(r"C:\Users\Alice")),
            PathBuf::from(r"C:\Temp"),
        );
        assert_eq!(
            from_profile,
            PathBuf::from(r"C:\Users\Alice")
                .join("AppData")
                .join("Local")
                .join("BootTime")
                .join("history.db")
        );

        let from_temp = resolve_windows_db_path(None, None, PathBuf::from(r"C:\Temp"));
        assert_eq!(
            from_temp,
            PathBuf::from(r"C:\Temp")
                .join("BootTime")
                .join("history.db")
        );
    }
}
