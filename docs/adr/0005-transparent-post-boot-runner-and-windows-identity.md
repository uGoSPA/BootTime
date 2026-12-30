# ADR-0005: Transparent Post-Boot Runner and Windows Settings Identity

- **Status**: Accepted
- **Date**: 2026-12-29

## Context

Earlier BootTime v3 releases registered zero startup entries, scheduled tasks, or background
daemons. Users asked for two improvements while keeping full transparency and control over
anything that runs without explicit user action:

1. A concise post-boot duration briefing notification once Windows finishes recording the boot.
2. Proper application names and icons inside Windows Settings (**Apps > Startup** and
   **System > Notifications**), avoiding generic/blank placeholder icons common to unpackaged
   desktop tools.

## Decision

1. **One-shot `--post-boot` runner (no resident daemon or tray)**
   - `BootTime.exe --post-boot` runs once per logon via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (`BootTime`).
   - It waits for Diagnostics-Performance Event 100 to finalize (exiting early on `AccessDenied`), syncs local SQLite history (schema v2 with `app_preferences`), deduplicates by `last_notified_boot_id`, dispatches a native WinRT `ToastGeneric` notification when enabled, and exits immediately.
   - All Windows child processes (`reg`, `wevtutil`, `powershell.exe`) pass `CREATE_NO_WINDOW` (`0x0800_0000`) to prevent console flashes.

2. **Two-way `StartupApproved\Run` control and explicit parent/child dependency**
   - BootTime disables its own startup entry using the native Windows `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run` disabled blob (`0x03...`). This keeps BootTime visible with its icon as **Off** in Windows Settings > Apps > Startup, prevents execution at logon, and stays two-way synchronized with Windows Settings.
   - Both the parent (**Post-boot startup check**) and child (**Post-boot duration briefing notification**) are enabled by default on fresh install. Upgrades preserve an existing user-disabled state.
   - Turning off the parent pauses notifications without erasing the child toggle preference; Settings visualizes this dependency with an indented rail, paused notice, and one-click re-enable button. Both can also be controlled via `boottime background`.

3. **Clean Windows Settings identity, icons, and `boottime://` deep links**
   - Register `HKCU\Software\Classes\AppUserModelId\io.github.ugospa.boottime` with `DisplayName="BootTime"`, `IconUri` pointing to the materialized transparent 256×256 PNG (`%LOCALAPPDATA%\BootTime\icons\boottime.png`), `IconBackgroundColor="0"`, and `ShowInSettings=1`.
   - Create `HKCU\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\io.github.ugospa.boottime` with `ShowInActionCenter=1` without ever overwriting the user-controlled `Enabled` value.
   - Stamp `PKEY_AppUserModel_ID` onto BootTime Start Menu `.lnk` shortcuts (best-effort) and call `SetCurrentProcessExplicitAppUserModelID("io.github.ugospa.boottime")` on startup.
   - Embed `icon.ico` and clean PE strings (`ProductName="BootTime"`, `FileDescription="BootTime"` / `"BootTime CLI & MCP Server"`, `CompanyName="uGoSPA"`) into both `BootTime.exe` and `boottime.exe` (`winresource`).
   - Register a per-user `boottime://` URL protocol handler so clicking a Toast notification opens the matching boot waterfall (`boottime://boot/<boot_id>`).

4. **Clean, non-destructive uninstall**
   - NSIS (`--unregister-app` + native fallback) and `scripts/uninstall.ps1` remove **only** BootTime's own 5 HKCU entries and materialized `icons/boottime.png`.
   - Uninstalling **never** re-enables third-party Windows startup items that the user previously disabled.

## Consequences

- BootTime stays free of always-on background services while delivering timely post-boot briefings.
- Users can inspect or disable every non-user-initiated action from BootTime Settings, Windows Settings, or `boottime background`.
- The MCP server (`boottime --mcp`) remains strictly read-only with its 7 existing tools.
