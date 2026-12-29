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
