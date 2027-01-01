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
   - Turning off the parent pauses notifications without erasing the child toggle preferences; Settings hides the indented child toggles while the parent startup check is disabled and reveals them connected by a vertical tree rail when enabled. BootTime also automatically re-reads `BackgroundSettings` on window focus, visibility return, entering Settings, and gentle polling while Settings is open so external changes in Windows Settings stay live-synchronized without manual refresh. Both toggles can also be controlled via `boottime background`.

   **Optional Hibernate Resume briefing task (`--post-resume`, opt-in)**
   - Resuming from Windows Hibernate restores the existing logon session without firing `HKCU\...\Run`.
   - When the user explicitly opts in via Settings or `boottime background enable-hibernate-notify`, BootTime registers a per-user, non-elevated Windows Task Scheduler task named `BootTime Hibernate Resume` (`LogonType=InteractiveToken`, `RunLevel=LeastPrivilege`) with an `EventTrigger` on the `System` log for `Microsoft-Windows-Power-Troubleshooter` Event ID 1 (`EffectiveState=5`, excluding Fast Startup `TargetState=6` and normal S3/S0ix sleep).
   - The task runs `BootTime.exe --post-resume` once, syncs telemetry, dispatches one native Toast briefing (deduplicated via `last_notified_boot_id`), and exits immediately.
   - Disabling the toggle or disabling the parent **Post-boot startup check** deletes the scheduled task so zero scheduled tasks remain registered when off; re-enabling the parent restores the task automatically if the user's opt-in preference is enabled.

3. **Clean Windows Settings identity, icons, and `boottime://` deep links**
   - Register `HKCU\Software\Classes\AppUserModelId\io.github.ugospa.boottime` with `DisplayName="BootTime"`, `IconUri` pointing to the materialized transparent 256×256 PNG (`%LOCALAPPDATA%\BootTime\icons\boottime.png`), `IconBackgroundColor="0"`, and `ShowInSettings=1`.
   - Create `HKCU\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\io.github.ugospa.boottime` with `ShowInActionCenter=1` without ever overwriting the user-controlled `Enabled` value.
   - Stamp `PKEY_AppUserModel_ID` onto BootTime Start Menu `.lnk` shortcuts (best-effort) and call `SetCurrentProcessExplicitAppUserModelID("io.github.ugospa.boottime")` on startup.
   - Embed `icon.ico` and clean PE strings (`ProductName="BootTime"`, `FileDescription="BootTime"` / `"BootTime CLI & MCP Server"`, `CompanyName="uGoSPA"`) into both `BootTime.exe` and `boottime.exe` (`winresource`).
   - Register a per-user `boottime://` URL protocol handler so clicking a Toast notification opens the matching boot waterfall (`boottime://boot/<boot_id>`).

4. **Clean, non-destructive uninstall**
   - NSIS (`--unregister-app` + native fallback) and `scripts/uninstall.ps1` remove **only** BootTime's own 5 HKCU entries, optional `BootTime Hibernate Resume` scheduled task, and materialized `icons/boottime.png`.
   - Uninstalling **never** re-enables third-party Windows startup items that the user previously disabled.

## Consequences

- BootTime stays free of always-on background services while delivering timely post-boot briefings.
- Users can inspect or disable every non-user-initiated action from BootTime Settings, Windows Settings, or `boottime background`.
- The MCP server (`boottime --mcp`) remains strictly read-only with its 7 existing tools.
