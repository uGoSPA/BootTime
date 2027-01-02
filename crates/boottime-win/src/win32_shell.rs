//! Unified Win32 COM apartment guards, STA-isolated `ShellExecuteW`, and File Explorer launch
//! helpers for `boottime-win`.
//!
//! Centralizing these primitives ensures every `ShellExecuteW` and Shell COM operation runs inside
//! an isolated Single-Threaded Apartment (`COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE`)
//! even when invoked from MTA Tokio/Tauri worker threads.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use boottime_core::CoreError;
use windows::core::{w, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DwmEnableBlurBehindWindow, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
    DWMSBT_MAINWINDOW, DWMSBT_NONE, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWM_BB_ENABLE, DWM_BLURBEHIND, DWM_SYSTEMBACKDROP_TYPE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, ShellExecuteW, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
    FOS_NOCHANGEDIR, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SW_SHOWNORMAL,
};

/// `HRESULT_FROM_WIN32(ERROR_CANCELLED)` returned by `IFileOpenDialog::Show` when dismissed.
const HRESULT_ERROR_CANCELLED: HRESULT = HRESULT(0x8007_04C7_u32 as i32);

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

/// Opens a native Win32 `IFileOpenDialog` for selecting a History Archive `.json` file on an
/// isolated STA thread so dialogs work reliably even when the Tauri host runs elevated
/// (WebView2 silently blocks `<input type="file">` under elevation).
pub(crate) fn pick_open_json_file(
    owner_hwnd: Option<isize>,
    title: &str,
    filter_label: &str,
) -> Result<Option<PathBuf>, CoreError> {
    let title_owned = title.to_string();
    let filter_owned = filter_label.to_string();

    run_on_sta_thread(move || unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
            .map_err(|err| CoreError::Host(format!("failed to create IFileOpenDialog: {err}")))?;

        let opts = dialog
            .GetOptions()
            .map_err(|err| CoreError::Host(format!("IFileOpenDialog::GetOptions failed: {err}")))?;
        dialog
            .SetOptions(opts | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_NOCHANGEDIR)
            .map_err(|err| CoreError::Host(format!("IFileOpenDialog::SetOptions failed: {err}")))?;

        let json_name = HSTRING::from(filter_owned.as_str());
        let json_spec = w!("*.json");
        let all_name = w!("All Files (*.*)");
        let all_spec = w!("*.*");
        let filters = [
            COMDLG_FILTERSPEC {
                pszName: PCWSTR(json_name.as_ptr()),
                pszSpec: json_spec,
            },
            COMDLG_FILTERSPEC {
                pszName: all_name,
                pszSpec: all_spec,
            },
        ];
        let _ = dialog.SetFileTypes(&filters);
        let _ = dialog.SetFileTypeIndex(1);
        let _ = dialog.SetDefaultExtension(w!("json"));
        let _ = dialog.SetTitle(&HSTRING::from(title_owned.as_str()));

        let owner = owner_hwnd
            .filter(|&h| h != 0)
            .map(|h| HWND(h as *mut core::ffi::c_void));
        if let Err(err) = dialog.Show(owner) {
            if err.code() == HRESULT_ERROR_CANCELLED {
                return Ok(None);
            }
            return Err(CoreError::Host(format!(
                "IFileOpenDialog::Show failed: {err}"
            )));
        }

        let item = dialog
            .GetResult()
            .map_err(|err| CoreError::Host(format!("IFileOpenDialog::GetResult failed: {err}")))?;
        let display_name = item
            .GetDisplayName(SIGDN_FILESYSPATH)
            .map_err(|err| CoreError::Host(format!("IShellItem::GetDisplayName failed: {err}")))?;
        let path_str = display_name
            .to_string()
            .map_err(|err| CoreError::Host(format!("selected path is not valid UTF-16: {err}")));
        CoTaskMemFree(Some(display_name.0 as *const core::ffi::c_void));
        Ok(Some(PathBuf::from(path_str?)))
    })?
}

/// Applies or clears standard Windows 11 22H2+ Mica (`DWMSBT_MAINWINDOW`) on the given HWND.
///
/// Must be called on the thread that owns the window (`run_on_main_thread`).
/// Disables legacy `DwmEnableBlurBehindWindow` (which `tao` enables for `"transparent": true`)
/// and extends the DWM frame into the entire client area so Mica renders behind the title bar,
/// sidebar, and translucent content surface just like Windows 11 Settings.
pub(crate) fn apply_window_mica(hwnd_raw: isize, enable: bool, dark_mode: bool) -> bool {
    if hwnd_raw == 0 {
        return false;
    }
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    let dark_val: i32 = if dark_mode { 1 } else { 0 };
    let disable_bb = DWM_BLURBEHIND {
        dwFlags: DWM_BB_ENABLE,
        fEnable: false.into(),
        hRgnBlur: Default::default(),
        fTransitionOnMaximized: false.into(),
    };

    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark_val).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmEnableBlurBehindWindow(hwnd, &disable_bb);

        if enable {
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            if DwmExtendFrameIntoClientArea(hwnd, &margins).is_err() {
                return false;
            }
            let backdrop: DWM_SYSTEMBACKDROP_TYPE = DWMSBT_MAINWINDOW;
            if DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&raw const backdrop).cast(),
                std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
            )
            .is_err()
            {
                let zero = MARGINS::default();
                let _ = DwmExtendFrameIntoClientArea(hwnd, &zero);
                return false;
            }
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            true
        } else {
            let backdrop: DWM_SYSTEMBACKDROP_TYPE = DWMSBT_NONE;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&raw const backdrop).cast(),
                std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
            );
            let zero = MARGINS::default();
            let _ = DwmExtendFrameIntoClientArea(hwnd, &zero);
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            false
        }
    }
}
