; BootTime Tauri v2 NSIS installer/uninstaller hook macros.
;
; Safety guarantee:
;   Uninstall NEVER re-enables Windows startup items that the user previously disabled.
;
; Notes:
;   - All PATH mutations delegate to PowerShell via HKCU\Environment with
;     RegistryValueOptions.DoNotExpandEnvironmentNames so REG_EXPAND_SZ entries
;     are preserved verbatim and NSIS string-length limits can never truncate PATH.
;   - $INSTDIR is passed via the BOOTTIME_INSTDIR environment variable to avoid
;     quoting or escaping issues with spaces or special characters.
;   - Interactive uninstall prompts are skipped when running silently (/S).

!macro _BOOTTIME_STOP_PROCESSES
  nsExec::ExecToLog "powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -Command $\"$$names = @('BootTime', 'boottime'); $$procs = @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $$names -contains $$_.ProcessName }); foreach ($$p in $$procs) { try { if ($$p.MainWindowHandle -ne [IntPtr]::Zero) { [void]$$p.CloseMainWindow() } } catch {} }; if ($$procs.Count -gt 0) { Start-Sleep -Milliseconds 500 }; foreach ($$p in $$procs) { try { if (-not $$p.HasExited) { Stop-Process -Id $$p.Id -Force -ErrorAction Stop } } catch {} }$\""
!macroend

!macro _BOOTTIME_ADD_TO_PATH
  System::Call 'kernel32::SetEnvironmentVariable(t "BOOTTIME_INSTDIR", t "$INSTDIR")'
  nsExec::ExecToLog "powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -Command $\"$$ErrorActionPreference = 'Stop'; $$legacy = $$env:BOOTTIME_INSTDIR.Trim().TrimEnd('\'); $$target = Join-Path $$legacy 'bin'; $$key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $$true); if ($$null -ne $$key) { try { $$raw = [string]$$key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames); $$kept = @(); $$changed = $$false; $$exists = $$false; foreach ($$e in ($$raw -split ';')) { $$t = $$e.Trim(); if ($$t -eq '') { continue }; $$norm = $$t.TrimEnd('\'); if ($$norm.Equals($$legacy, [System.StringComparison]::OrdinalIgnoreCase)) { $$changed = $$true; continue }; if ($$norm.Equals($$target, [System.StringComparison]::OrdinalIgnoreCase)) { $$exists = $$true }; $$kept += $$t }; if (-not $$exists) { $$kept += $$target; $$changed = $$true }; if ($$changed) { $$key.SetValue('Path', ($$kept -join ';'), [Microsoft.Win32.RegistryValueKind]::ExpandString) } } finally { $$key.Close() } }$\""
  SendMessage 0xffff 0x001a 0 "STR:Environment" /TIMEOUT=5000
!macroend

!macro _BOOTTIME_REMOVE_FROM_PATH
  System::Call 'kernel32::SetEnvironmentVariable(t "BOOTTIME_INSTDIR", t "$INSTDIR")'
  nsExec::ExecToLog "powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -Command $\"$$ErrorActionPreference = 'Stop'; $$legacy = $$env:BOOTTIME_INSTDIR.Trim().TrimEnd('\'); $$target = Join-Path $$legacy 'bin'; $$key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $$true); if ($$null -ne $$key) { try { $$raw = [string]$$key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames); if (-not [string]::IsNullOrEmpty($$raw)) { $$kind = $$key.GetValueKind('Path'); $$kept = @(); $$changed = $$false; foreach ($$e in ($$raw -split ';')) { $$t = $$e.Trim(); if ($$t -eq '') { continue }; $$norm = $$t.TrimEnd('\'); if ($$norm.Equals($$target, [System.StringComparison]::OrdinalIgnoreCase) -or $$norm.Equals($$legacy, [System.StringComparison]::OrdinalIgnoreCase)) { $$changed = $$true; continue }; $$kept += $$e }; if ($$changed) { $$key.SetValue('Path', ($$kept -join ';'), $$kind) } } } finally { $$key.Close() } }$\""
  SendMessage 0xffff 0x001a 0 "STR:Environment" /TIMEOUT=5000
!macroend

!macro _BOOTTIME_CLEANUP_OWN_REGISTRY
  ; Remove ONLY BootTime's own HKCU startup, identity, notification, URI scheme, and optional
  ; Hibernate Resume scheduled task entries.
  ; NEVER re-enable or modify third-party Windows startup items that the user disabled.
  nsExec::ExecToLog 'schtasks.exe /Delete /TN "BootTime Hibernate Resume" /F'
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "BootTime"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "BootTime"
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\io.github.ugospa.boottime"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\io.github.ugospa.boottime"
  DeleteRegKey HKCU "Software\Classes\boottime"
!macroend

!macro NSIS_HOOK_PREINSTALL
  ; Gracefully stop any running BootTime / boottime processes before install or upgrade.
  !insertmacro _BOOTTIME_STOP_PROCESSES
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Add $INSTDIR\bin to User PATH idempotently and prune any legacy $INSTDIR entry.
  !insertmacro _BOOTTIME_ADD_TO_PATH

  ; Register BootTime's AUMID, icon, URI scheme, and default post-boot startup check on fresh
  ; install (upgrades preserve an existing user-disabled StartupApproved state).
  IfFileExists "$INSTDIR\BootTime.exe" 0 +2
    nsExec::ExecToLog '"$INSTDIR\BootTime.exe" --register-defaults'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Gracefully stop any running BootTime / boottime processes before uninstall.
  !insertmacro _BOOTTIME_STOP_PROCESSES

  ; Skip unregistering app identity/startup/notifications and prompts during in-place updates.
  ${If} $UpdateMode = 1
    Goto boottime_preuninst_done
  ${EndIf}

  ; Cleanly remove ONLY BootTime's own Windows integration entries (always runs, even silently).
  ; Never re-enable Windows startup items that the user previously disabled.
  IfFileExists "$INSTDIR\BootTime.exe" 0 +2
    nsExec::ExecToLog '"$INSTDIR\BootTime.exe" --unregister-app'

  ; Skip interactive prompts during silent uninstalls so automated runs never hang.
  IfSilent boottime_preuninst_done

  InitPluginsDir

  ; Prompt 1: Record whether to remove user settings, logs, and SQLite history.
  ; Actual deletion happens in NSIS_HOOK_POSTUNINSTALL so ACL restoration always
  ; executes first and Tauri finishes removing $INSTDIR cleanly.
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 \
    "Remove BootTime user settings, logs, and SQLite boot history?$\r$\n$\r$\n(%APPDATA%\BootTime and %LOCALAPPDATA%\BootTime)$\r$\n$\r$\nNote: Previously disabled Windows startup items will NOT be re-enabled." \
    /SD IDNO IDNO boottime_preuninst_skip_data_flag
  FileOpen $R0 "$PLUGINSDIR\boottime-purge-data.flag" w
  FileClose $R0
boottime_preuninst_skip_data_flag:

  ; Prompt 2: Restore original Diagnostics-Performance/Operational event-log ACL
  ; BEFORE user data directories are deleted.
  ; Invoke bin\boottime.exe explicitly so NTFS case-insensitivity can never match BootTime.exe.
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 \
    "Restore the original Diagnostics-Performance/Operational event-log ACL if BootTime previously granted read-only access?" \
    /SD IDNO IDNO boottime_preuninst_done
  IfFileExists "$INSTDIR\bin\boottime.exe" 0 boottime_preuninst_done
  nsExec::ExecToLog '"$INSTDIR\bin\boottime.exe" setup-acl --restore'

boottime_preuninst_done:
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Preserve PATH, HKCU entries, and user data during in-place updates.
  ${If} $UpdateMode = 1
    Goto boottime_postuninst_done
  ${EndIf}

  ; Remove $INSTDIR\bin (and legacy $INSTDIR) from User PATH cleanly.
  !insertmacro _BOOTTIME_REMOVE_FROM_PATH

  ; Fallback cleanup of BootTime's own 5 HKCU entries in case BootTime.exe was already missing.
  !insertmacro _BOOTTIME_CLEANUP_OWN_REGISTRY

  ; Delete user data directories only if the user opted in during NSIS_HOOK_PREUNINSTALL.
  ; Use ReadEnvStr so per-machine uninstalls never touch %ProgramData%.
  ; Never re-enable Windows startup items that the user previously disabled.
  IfFileExists "$PLUGINSDIR\boottime-purge-data.flag" 0 boottime_postuninst_done
  Delete "$PLUGINSDIR\boottime-purge-data.flag"
  ReadEnvStr $R0 "APPDATA"
  StrCmp $R0 "" +2
    RMDir /r "$R0\BootTime"
  ReadEnvStr $R1 "LOCALAPPDATA"
  StrCmp $R1 "" +2
    RMDir /r "$R1\BootTime"

boottime_postuninst_done:
!macroend
