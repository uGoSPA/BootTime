//! Concrete [`WindowsHost`] adapter implementing the three [`boottime_core`] host seams.

use boottime_core::{
    AclManager, AclStatus, BootEventRead, BootRecord, BootTelemetryHost, CoreError,
    CurrentBootInfo, ShellCoreSnapshot, SlowdownItem, StartupInventory, StartupInventoryHost,
    ToggleOutcome,
};
#[cfg(not(windows))]
use boottime_core::{AclState, ReadStatus};
use chrono::{DateTime, Utc};

#[cfg(not(windows))]
const UNSUPPORTED_MSG: &str = "Windows host backend is only available on Windows";

/// Host adapter targeting Windows Event Log, Registry, Scheduled Tasks, Services, and MSIX apps.
///
/// On non-Windows platforms all trait methods degrade cleanly without panicking and report
/// [`UNSUPPORTED_MSG`](const.UNSUPPORTED_MSG.html).
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsHost;

impl WindowsHost {
    /// Creates a new [`WindowsHost`] instance.
    pub fn new() -> Self {
        Self
    }

    /// Returns `true` when running on Windows where the native backend is active.
    pub fn is_supported() -> bool {
        cfg!(windows)
    }
}

impl BootTelemetryHost for WindowsHost {
    fn read_boot_events(&self, max_events: usize) -> BootEventRead<BootRecord> {
        #[cfg(windows)]
        {
            crate::windows_impl::read_boot_events(max_events)
        }
        #[cfg(not(windows))]
        {
            let _ = max_events;
            BootEventRead::error(UNSUPPORTED_MSG)
        }
    }

    fn current_boot_info(&self) -> Result<CurrentBootInfo, CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::current_boot_info()
        }
        #[cfg(not(windows))]
        {
            Err(CoreError::Unsupported(UNSUPPORTED_MSG.to_string()))
        }
    }

    fn read_slowdown_events(&self, since_utc: DateTime<Utc>) -> BootEventRead<SlowdownItem> {
        #[cfg(windows)]
        {
            crate::windows_impl::read_slowdown_events(since_utc)
        }
        #[cfg(not(windows))]
        {
            let _ = since_utc;
            BootEventRead::error(UNSUPPORTED_MSG)
        }
    }

    fn read_shell_core_snapshot(&self, since_utc: DateTime<Utc>) -> ShellCoreSnapshot {
        #[cfg(windows)]
        {
            crate::windows_impl::read_shell_core_snapshot(since_utc)
        }
        #[cfg(not(windows))]
        {
            let _ = since_utc;
            ShellCoreSnapshot::unreadable(ReadStatus::Error, UNSUPPORTED_MSG)
        }
    }
}

impl StartupInventoryHost for WindowsHost {
    fn scan_startup_sources(&self, include_advanced: bool) -> Result<StartupInventory, CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::scan_startup_sources(include_advanced)
        }
        #[cfg(not(windows))]
        {
            let _ = include_advanced;
            Err(CoreError::Unsupported(UNSUPPORTED_MSG.to_string()))
        }
    }

    fn set_startup_item_enabled(
        &self,
        item_id: &str,
        enabled: bool,
    ) -> Result<ToggleOutcome, CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::set_startup_item_enabled(item_id, enabled)
        }
        #[cfg(not(windows))]
        {
            let _ = (item_id, enabled);
            Err(CoreError::Unsupported(UNSUPPORTED_MSG.to_string()))
        }
    }
}

impl AclManager for WindowsHost {
    fn check_acl_status(&self) -> Result<AclStatus, CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::check_acl_status()
        }
        #[cfg(not(windows))]
        {
            Ok(AclStatus {
                state: AclState::Unknown,
                backup_exists: false,
                message: Some(UNSUPPORTED_MSG.to_string()),
            })
        }
    }

    fn grant_read_only_acl(&self) -> Result<AclStatus, CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::grant_read_only_acl()
        }
        #[cfg(not(windows))]
        {
            Err(CoreError::Unsupported(UNSUPPORTED_MSG.to_string()))
        }
    }

    fn restore_acl_from_backup(&self) -> Result<AclStatus, CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::restore_acl_from_backup()
        }
        #[cfg(not(windows))]
        {
            Err(CoreError::Unsupported(UNSUPPORTED_MSG.to_string()))
        }
    }
}

impl boottime_core::AppIntegrationHost for WindowsHost {
    fn query_startup_registration(
        &self,
    ) -> (boottime_core::StartupRegistrationState, Option<String>) {
        #[cfg(windows)]
        {
            crate::windows_impl::query_startup_registration()
        }
        #[cfg(not(windows))]
        {
            (boottime_core::StartupRegistrationState::NotRegistered, None)
        }
    }

    fn set_startup_registration(
        &self,
        exe_path: &str,
        enabled: bool,
    ) -> Result<(boottime_core::StartupRegistrationState, Option<String>), CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::set_startup_registration(exe_path, enabled)
        }
        #[cfg(not(windows))]
        {
            let _ = (exe_path, enabled);
            Err(CoreError::Unsupported(UNSUPPORTED_MSG.to_string()))
        }
    }

    fn query_hibernate_resume_task(
        &self,
    ) -> (boottime_core::StartupRegistrationState, Option<String>) {
        #[cfg(windows)]
        {
            crate::windows_impl::query_hibernate_resume_task()
        }
        #[cfg(not(windows))]
        {
            (boottime_core::StartupRegistrationState::NotRegistered, None)
        }
    }

    fn set_hibernate_resume_task(
        &self,
        exe_path: &str,
        enabled: bool,
    ) -> Result<(boottime_core::StartupRegistrationState, Option<String>), CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::set_hibernate_resume_task(exe_path, enabled)
        }
        #[cfg(not(windows))]
        {
            let _ = (exe_path, enabled);
            Err(CoreError::Unsupported(UNSUPPORTED_MSG.to_string()))
        }
    }

    fn ensure_windows_identity(
        &self,
        exe_path: &str,
        icon_png_path: &str,
    ) -> Result<(), CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::ensure_windows_identity(exe_path, icon_png_path)
        }
        #[cfg(not(windows))]
        {
            let _ = (exe_path, icon_png_path);
            Err(CoreError::Unsupported(UNSUPPORTED_MSG.to_string()))
        }
    }

    fn unregister_windows_integration(&self) -> Result<(), CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::unregister_windows_integration()
        }
        #[cfg(not(windows))]
        {
            Ok(())
        }
    }

    fn query_notification_integration(&self) -> (bool, Option<bool>) {
        #[cfg(windows)]
        {
            crate::windows_impl::query_notification_integration()
        }
        #[cfg(not(windows))]
        {
            (false, None)
        }
    }

    fn send_boot_notification(
        &self,
        payload: &boottime_core::BootNotificationPayload,
    ) -> Result<(), CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::send_boot_notification(payload)
        }
        #[cfg(not(windows))]
        {
            let _ = payload;
            Err(CoreError::Unsupported(UNSUPPORTED_MSG.to_string()))
        }
    }

    fn open_windows_settings(&self, uri: &str) -> Result<(), CoreError> {
        if !crate::helpers::is_allowed_windows_settings_uri(uri) {
            return Err(CoreError::InvalidField {
                field: "uri".to_string(),
                value: uri.to_string(),
            });
        }
        #[cfg(windows)]
        {
            crate::windows_impl::open_windows_settings(uri)
        }
        #[cfg(not(windows))]
        {
            Err(CoreError::Unsupported(UNSUPPORTED_MSG.to_string()))
        }
    }

    fn query_system_appearance(&self) -> boottime_core::SystemAppearance {
        #[cfg(windows)]
        {
            crate::windows_impl::query_system_appearance()
        }
        #[cfg(not(windows))]
        {
            boottime_core::SystemAppearance::default()
        }
    }

    fn prime_windows_notification_handler(&self) -> Result<(), CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::prime_windows_notification_handler()
        }
        #[cfg(not(windows))]
        {
            Ok(())
        }
    }

    fn is_process_elevated(&self) -> bool {
        #[cfg(windows)]
        {
            crate::windows_impl::is_process_elevated()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    fn relaunch_as_admin(&self, exe_path: &str, args: &[String]) -> Result<(), CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::relaunch_as_admin(exe_path, args)
        }
        #[cfg(not(windows))]
        {
            let _ = (exe_path, args);
            Err(CoreError::Unsupported(UNSUPPORTED_MSG.to_string()))
        }
    }

    fn reveal_file_in_explorer(&self, path: &std::path::Path) -> Result<(), CoreError> {
        #[cfg(windows)]
        {
            crate::win32_shell::reveal_in_explorer(path)
        }
        #[cfg(not(windows))]
        {
            let _ = path;
            Ok(())
        }
    }

    fn pick_history_import_file(
        &self,
        owner_hwnd: Option<isize>,
        title: &str,
        filter_label: &str,
    ) -> Result<Option<std::path::PathBuf>, CoreError> {
        #[cfg(windows)]
        {
            crate::win32_shell::pick_open_json_file(owner_hwnd, title, filter_label)
        }
        #[cfg(not(windows))]
        {
            let _ = (owner_hwnd, title, filter_label);
            Ok(None)
        }
    }
}

impl boottime_core::UpdateHost for WindowsHost {
    fn fetch_release(&self, tag: Option<&str>) -> Result<boottime_core::ReleaseInfo, CoreError> {
        self.fetch_release_with_options(tag, false)
    }

    fn fetch_release_with_options(
        &self,
        tag: Option<&str>,
        include_prereleases: bool,
    ) -> Result<boottime_core::ReleaseInfo, CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::fetch_release(tag, include_prereleases)
        }
        #[cfg(not(windows))]
        {
            let _ = (tag, include_prereleases);
            Err(CoreError::Unsupported(UNSUPPORTED_MSG.to_string()))
        }
    }

    fn apply_update(
        &self,
        request: &boottime_core::UpdateApplyRequest,
    ) -> Result<boottime_core::UpdateApplyOutcome, CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::apply_update(request)
        }
        #[cfg(not(windows))]
        {
            let _ = request;
            Err(CoreError::Unsupported(UNSUPPORTED_MSG.to_string()))
        }
    }

    fn apply_update_with_progress(
        &self,
        request: &boottime_core::UpdateApplyRequest,
        on_progress: &mut dyn FnMut(boottime_core::UpdateProgress),
    ) -> Result<boottime_core::UpdateApplyOutcome, CoreError> {
        #[cfg(windows)]
        {
            crate::windows_impl::apply_update_with_progress(request, on_progress)
        }
        #[cfg(not(windows))]
        {
            let _ = (request, on_progress);
            Err(CoreError::Unsupported(UNSUPPORTED_MSG.to_string()))
        }
    }

    fn open_external_url(&self, url: &str) -> Result<(), CoreError> {
        if !boottime_core::is_allowed_external_url(url) {
            return Err(CoreError::InvalidField {
                field: "url".to_string(),
                value: url.to_string(),
            });
        }
        #[cfg(windows)]
        {
            crate::windows_impl::open_external_url(url)
        }
        #[cfg(not(windows))]
        {
            Err(CoreError::Unsupported(UNSUPPORTED_MSG.to_string()))
        }
    }
}

/// Sets the explicit AppUserModelID for the current process so Windows associates Toast
/// notifications and taskbar identity with BootTime's registered icon and name.
pub fn set_current_process_aumid(aumid: &str) {
    #[cfg(windows)]
    {
        crate::windows_impl::set_current_process_aumid(aumid);
    }
    #[cfg(not(windows))]
    {
        let _ = aumid;
    }
}

/// Applies or clears standard Windows 11 22H2+ Mica (`DWMSBT_MAINWINDOW`) on the given HWND.
///
/// Must be called on the UI thread that owns the window. Returns `true` when Mica is active.
pub fn apply_window_mica(hwnd_raw: isize, enable: bool, dark_mode: bool) -> bool {
    #[cfg(windows)]
    {
        crate::win32_shell::apply_window_mica(hwnd_raw, enable, dark_mode)
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd_raw, enable, dark_mode);
        false
    }
}
