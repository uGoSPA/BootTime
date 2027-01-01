//! Canonical per-user application data directory resolution shared across BootTime crates.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Returns the default BootTime application data directory for the current platform:
///
/// - Windows: `%LOCALAPPDATA%\BootTime` (fallback: `%USERPROFILE%\AppData\Local\BootTime`, then
///   `<temp>\BootTime`)
/// - Non-Windows: `$XDG_DATA_HOME/boottime` (fallback: `$HOME/.local/share/boottime`, then
///   `<temp>/boottime`)
pub fn default_app_data_dir() -> PathBuf {
    let local_appdata = std::env::var_os("LOCALAPPDATA");
    let user_profile = std::env::var_os("USERPROFILE");
    let xdg_data_home = std::env::var_os("XDG_DATA_HOME");
    let home = std::env::var_os("HOME");
    let fallback = std::env::temp_dir();
    resolve_app_data_dir(
        cfg!(windows),
        local_appdata.as_deref(),
        user_profile.as_deref(),
        xdg_data_home.as_deref(),
        home.as_deref(),
        &fallback,
    )
}

/// Pure helper that resolves the BootTime application data directory from explicit environment
/// values and a fallback root directory.
///
/// Empty or whitespace-only UTF-8 environment values are ignored so misconfigured variables fall
/// through cleanly to the next candidate.
pub fn resolve_app_data_dir(
    is_windows: bool,
    local_appdata: Option<&OsStr>,
    user_profile: Option<&OsStr>,
    xdg_data_home: Option<&OsStr>,
    home: Option<&OsStr>,
    fallback_dir: &Path,
) -> PathBuf {
    if is_windows {
        if let Some(dir) = non_empty_path(local_appdata) {
            return dir.join("BootTime");
        }
        if let Some(profile) = non_empty_path(user_profile) {
            return profile.join("AppData").join("Local").join("BootTime");
        }
        fallback_dir.join("BootTime")
    } else {
        if let Some(xdg) = non_empty_path(xdg_data_home) {
            return xdg.join("boottime");
        }
        if let Some(home_dir) = non_empty_path(home) {
            return home_dir.join(".local").join("share").join("boottime");
        }
        fallback_dir.join("boottime")
    }
}

fn non_empty_path(value: Option<&OsStr>) -> Option<PathBuf> {
    let raw = value?;
    if raw.is_empty() {
        return None;
    }
    if let Some(text) = raw.to_str() {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return None;
        }
        return Some(PathBuf::from(trimmed));
    }
    Some(PathBuf::from(raw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_dir_prefers_localappdata_then_profile_then_fallback() {
        let fallback = Path::new(r"C:\Temp");

        let from_local = resolve_app_data_dir(
            true,
            Some(OsStr::new(r"C:\Users\Alice\AppData\Local")),
            Some(OsStr::new(r"C:\Users\Alice")),
            None,
            None,
            fallback,
        );
        assert_eq!(
            from_local,
            PathBuf::from(r"C:\Users\Alice\AppData\Local").join("BootTime")
        );

        let from_profile = resolve_app_data_dir(
            true,
            Some(OsStr::new("   ")),
            Some(OsStr::new(r"C:\Users\Bob")),
            None,
            None,
            fallback,
        );
        assert_eq!(
            from_profile,
            PathBuf::from(r"C:\Users\Bob")
                .join("AppData")
                .join("Local")
                .join("BootTime")
        );

        let from_fallback =
            resolve_app_data_dir(true, None, Some(OsStr::new("")), None, None, fallback);
        assert_eq!(from_fallback, PathBuf::from(r"C:\Temp").join("BootTime"));
    }

    #[test]
    fn unix_dir_prefers_xdg_then_home_then_fallback() {
        let fallback = Path::new("/tmp");

        let from_xdg = resolve_app_data_dir(
            false,
            None,
            None,
            Some(OsStr::new("/custom/data")),
            Some(OsStr::new("/home/alice")),
            fallback,
        );
        assert_eq!(from_xdg, PathBuf::from("/custom/data/boottime"));

        let from_home = resolve_app_data_dir(
            false,
            None,
            None,
            Some(OsStr::new("  ")),
            Some(OsStr::new("/home/alice")),
            fallback,
        );
        assert_eq!(
            from_home,
            PathBuf::from("/home/alice/.local/share/boottime")
        );

        let from_fallback =
            resolve_app_data_dir(false, None, None, None, Some(OsStr::new("")), fallback);
        assert_eq!(from_fallback, PathBuf::from("/tmp/boottime"));
    }
}
