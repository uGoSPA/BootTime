//! Windows telemetry, startup inventory, and ACL adapters for BootTime.
//!
//! # Architecture
//!
//! - [`helpers`] and [`ps_decode`] contain OS-agnostic Windows format logic (`StartupApproved`
//!   binary decoding/encoding, SDDL parsing/rewriting, ACL backup path resolution, event-log error
//!   classification, task/service tier classification, `wevtutil` XML batch splitting, and
//!   PowerShell JSON decoding). They are compiled and unit-tested on both Linux and Windows.
//! - [`WindowsHost`] implements [`boottime_core::BootTelemetryHost`],
//!   [`boottime_core::StartupInventoryHost`], and [`boottime_core::AclManager`], delegating to
//!   native Windows tooling on `#[cfg(windows)]` and returning clean errors / unavailable states
//!   on non-Windows targets.
//!
//! # Windows-Only Live Smoke Verification Notes
//!
//! The following behaviors inside `#[cfg(windows)]` (`windows_impl.rs`) require live verification
//! on a `windows-latest` runner or Windows 10/11 host:
//! - `wevtutil qe` XPath queries against `Microsoft-Windows-Diagnostics-Performance/Operational`
//!   and `Microsoft-Windows-Shell-Core/Operational` (including localized error messages).
//! - `wevtutil gl` / `wevtutil sl /ca:...` SDDL backup, grant (`0x1`), and restore round-trips.
//! - `HKCU`/`HKLM` `StartupApproved\{Run,Run32,StartupFolder}` writes and Task Manager parity.
//! - MSIX `AppxManifest.xml` namespace variations and `SystemAppData\*\*\State` values.
//! - `Enable-ScheduledTask` / `Disable-ScheduledTask` and `sc config` elevation prompts (UAC).
//! - Localized Windows `DelayedAutostart` service names and `WScript.Shell` `.lnk` resolution.

pub use boottime_core;

pub mod helpers;
mod host;
pub mod ps_decode;

#[cfg(windows)]
mod win32_shell;
#[cfg(windows)]
mod windows_impl;

pub use host::{apply_window_mica, set_current_process_aumid, WindowsHost};
