//! Unified Win32 COM apartment guards, STA-isolated `ShellExecuteW`, and File Explorer launch
//! helpers for `boottime-win`.
//!
//! Centralizing these primitives ensures every `ShellExecuteW` and Shell COM operation runs inside
//! an isolated Single-Threaded Apartment (`COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE`)
//! even when invoked from MTA Tokio/Tauri worker threads.

use std::ffi::{OsStr, OsString};
use std::path::Path;

use boottime_core::CoreError;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    COINIT_MULTITHREADED,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// RAII guard balancing `CoInitializeEx` with `CoUninitialize` only when initialization succeeded.
pub(crate) struct ComGuard {
    uninitialize: bool,
}

impl ComGuard {
    /// Initializes the current thread into the Multi-Threaded Apartment (used by WinRT Toast APIs).
    pub(crate) fn init_mta() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self {
            uninitialize: hr.is_ok(),
        }
    }

    /// Initializes the current thread into a Single-Threaded Apartment with OLE1 DDE disabled
    /// (required by Shell COM and `ShellExecuteW`).
    pub(crate) fn init_sta() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Self {
            uninitialize: hr.is_ok(),
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.uninitialize {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

/// Failure modes returned by [`shell_execute`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShellExecuteError {
    /// `ShellExecuteW` returned a Win32 error code `<= 32` (e.g. `5` for UAC cancelled/denied).
    Win32Code(isize),
    /// The isolated STA helper thread panicked before returning.
    ThreadPanicked,
}

/// Executes `f` on a dedicated Single-Threaded Apartment thread with RAII COM cleanup so callers
/// running on MTA Tokio/Tauri worker threads never encounter `RPC_E_CHANGED_MODE`.
pub(crate) fn run_on_sta_thread<F, R>(f: F) -> Result<R, CoreError>
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    let handle = std::thread::spawn(move || {
        let _com = ComGuard::init_sta();
        f()
    });
    handle
        .join()
        .map_err(|_| CoreError::Host("STA shell helper thread panicked".to_string()))
}

/// Invokes `ShellExecuteW` on a dedicated STA thread with `SW_SHOWNORMAL`.
pub(crate) fn shell_execute(
    verb: &str,
    file: &OsStr,
    parameters: Option<&OsStr>,
) -> Result<(), ShellExecuteError> {
    let verb_owned = verb.to_string();
    let file_owned: OsString = file.to_os_string();
    let params_owned: Option<OsString> = parameters.map(OsStr::to_os_string);

    let code = run_on_sta_thread(move || {
        let op = HSTRING::from(verb_owned.as_str());
        let target = HSTRING::from(file_owned.as_os_str());
        let params = params_owned.as_deref().map(HSTRING::from);
        let res = match params.as_ref() {
            Some(p) => unsafe {
                ShellExecuteW(None, &op, &target, p, PCWSTR::null(), SW_SHOWNORMAL)
            },
            None => unsafe {
                ShellExecuteW(
                    None,
                    &op,
                    &target,
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                )
            },
        };
        res.0 as isize
    })
    .map_err(|_| ShellExecuteError::ThreadPanicked)?;

    if code <= 32 {
        return Err(ShellExecuteError::Win32Code(code));
    }
    Ok(())
}

/// Opens Windows File Explorer with `path` selected.
pub(crate) fn reveal_in_explorer(path: &Path) -> Result<(), CoreError> {
    let arg = format!("/select,{}", path.display());
    std::process::Command::new("explorer.exe")
        .arg(arg)
        .spawn()
        .map_err(|err| CoreError::Host(format!("failed to open File Explorer: {err}")))?;
    Ok(())
}
