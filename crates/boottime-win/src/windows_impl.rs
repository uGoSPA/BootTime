//! Native Windows implementation of BootTime host seams via `wevtutil`, `reg`, `sc`, and
//! PowerShell (CIM / ScheduledTasks / AppX / Shell links).
//!
//! Dynamic values passed to PowerShell are forwarded exclusively via process environment variables
//! to avoid script-injection bugs with quotes, spaces, or localized names.

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use boottime_core::{
    format_toast_xml, BootEventRead, BootNotificationPayload, BootRecord, CoreError,
    CurrentBootInfo, ReadStatus, ShellCoreSnapshot, SlowdownItem, StartupInventory, StartupItem,
    StartupRegistrationState, StartupScope, StartupSourceKind, StartupState, ToggleOutcome,
    BOOTTIME_AUMID, BOOTTIME_HIBERNATE_TASK_NAME, BOOTTIME_RUN_VALUE_NAME, BOOTTIME_URI_SCHEME,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;

use crate::helpers::{
    build_hibernate_resume_task_xml, bytes_to_hex, can_toggle_capability, classify_win_event_error,
    decode_schtasks_output, decode_startup_approved, default_acl_backup_path,
    encode_startup_approved, encode_utf16le_bom, extract_sddl_from_wevtutil_gl,
    format_hibernate_resume_task_command, format_startup_run_command, parse_reg_query_binary_hex,
    parse_reg_query_dword_value, parse_reg_query_string_value, parse_schtasks_query_xml_state,
    sddl_append_read_ace, sddl_has_read_ace, sddl_remove_read_ace, split_event_xml_documents,
    unix_to_filetime,
};
use crate::ps_decode::{
    decode_startup_inventory_json, merge_boot_and_resume_events,
    parse_kernel_boot_type_events_xml_batch, parse_shell_core_xml_batch,
    parse_slowdown_events_xml_batch, resolve_effective_last_boot_utc,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DIAG_PERF_CHANNEL: &str = "Microsoft-Windows-Diagnostics-Performance/Operational";
const SHELL_CORE_CHANNEL: &str = "Microsoft-Windows-Shell-Core/Operational";
const SYSTEM_CHANNEL: &str = "System";
const FIRMWARE_REG_KEY: &str = r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Power";

#[derive(Debug, Deserialize)]
struct CurrentBootPayload {
    last_boot_utc: String,
    firmware_ms: Option<u64>,
    current_user_sid: String,
}

fn new_powershell_command() -> Command {
    let mut cmd = Command::new("powershell.exe");
    // When launched from PowerShell 7 (`pwsh`), an inherited `PSModulePath` breaks module
    // auto-loading inside child Windows PowerShell 5.1 (`powershell.exe`).
    cmd.env_remove("PSModulePath");
    cmd
}

fn run_command_inner(
    mut cmd: Command,
    program: &str,
    args: &[&str],
    envs: &[(&str, &str)],
) -> Result<String, CoreError> {
    cmd.args(args).creation_flags(CREATE_NO_WINDOW);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let output = cmd
        .output()
        .map_err(|err| CoreError::Host(format!("failed to execute `{program}`: {err}")))?;

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();

    if !output.status.success() {
        let detail = if !stderr.trim().is_empty() {
            stderr.trim().to_string()
        } else {
            stdout.trim().to_string()
        };
        return Err(CoreError::Host(detail));
    }
    Ok(stdout)
}

fn run_command(program: &str, args: &[&str], envs: &[(&str, &str)]) -> Result<String, CoreError> {
    run_command_inner(Command::new(program), program, args, envs)
}

fn run_powershell(script: &str, envs: &[(&str, &str)]) -> Result<String, CoreError> {
    let full = format!(
        "[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false); \
         $OutputEncoding = [Console]::OutputEncoding; \
         $ErrorActionPreference = 'Stop'; \
         {script}"
    );
    run_command_inner(
        new_powershell_command(),
        "powershell.exe",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &full,
        ],
        envs,
    )
}

fn query_wevtutil_xml(channel: &str, query: &str, extra_args: &[&str]) -> Result<String, String> {
    let mut args = vec!["qe", channel, query, "/f:xml"];
    args.extend_from_slice(extra_args);
    let output = Command::new("wevtutil")
        .args(&args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|err| format!("failed to execute `wevtutil`: {err}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if output.status.success() {
        return Ok(stdout);
    }
    let detail = if !stderr.trim().is_empty() {
        stderr.trim().to_string()
    } else {
        stdout.trim().to_string()
    };
    Err(detail)
}

fn read_firmware_ms() -> Option<u64> {
    let out = run_command("reg", &["query", FIRMWARE_REG_KEY, "/v", "FwPOSTTime"], &[]).ok()?;
    for line in out.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 && parts[0].eq_ignore_ascii_case("FwPOSTTime") {
            let raw = parts[2].trim();
            if let Some(hex) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
                return u64::from_str_radix(hex, 16).ok();
            }
            return raw.parse::<u64>().ok();
        }
    }
    None
}

fn current_user_sid() -> Result<String, CoreError> {
    let out = run_powershell(
        "[System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value",
        &[],
    )?;
    let sid = out.trim().to_string();
    if sid.is_empty() {
        return Err(CoreError::Host("current user SID was empty".to_string()));
    }
    Ok(sid)
}

pub fn read_boot_events(max_events: usize) -> BootEventRead<BootRecord> {
    let limit = max_events.max(1);
    let count_arg = format!("/c:{limit}");
    let kb_count = format!("/c:{}", limit.saturating_mul(4).clamp(32, 1000));
    let pt_count = format!("/c:{}", limit.clamp(10, 500));

    let q_event100 = "/q:*[System[(EventID=100)]]";
    let q_event300 = "/q:*[System[(EventID=300)]]";
    let q_kernel_boot =
        "/q:*[System[Provider[@Name='Microsoft-Windows-Kernel-Boot'] and (EventID=27 or EventID=30)]]";
    let q_power_s4 =
        "/q:*[System[Provider[@Name='Microsoft-Windows-Power-Troubleshooter'] and (EventID=1)] and EventData[Data[@Name='EffectiveState']='5']]";

    let (firmware_ms, e100_res, kb_res, pt_res) = std::thread::scope(|scope| {
        let fw_h = scope.spawn(read_firmware_ms);
        let e100_h = scope
            .spawn(|| query_wevtutil_xml(DIAG_PERF_CHANNEL, q_event100, &[&count_arg, "/rd:true"]));
        let kb_h = scope
            .spawn(|| query_wevtutil_xml(SYSTEM_CHANNEL, q_kernel_boot, &[&kb_count, "/rd:true"]));
        let pt_h = scope
            .spawn(|| query_wevtutil_xml(SYSTEM_CHANNEL, q_power_s4, &[&pt_count, "/rd:true"]));

        (
            fw_h.join().ok().flatten(),
            e100_h
                .join()
                .unwrap_or_else(|_| Err("Event 100 query thread panicked".to_string())),
            kb_h.join().ok().and_then(Result::ok),
            pt_h.join().ok().and_then(Result::ok),
        )
    });

    // Only query Diagnostics-Performance Event 300 if the channel wasn't denied on Event 100.
    let (event100_xml, event100_err) = match e100_res {
        Ok(xml) => (Some(xml), None),
        Err(msg) => (None, Some(msg)),
    };
    let e100_denied = event100_err
        .as_deref()
        .is_some_and(|m| classify_win_event_error(m) == ReadStatus::AccessDenied);
    let event300_xml = if !e100_denied {
        query_wevtutil_xml(DIAG_PERF_CHANNEL, q_event300, &[&count_arg, "/rd:true"]).ok()
    } else {
        None
    };

    let merged = merge_boot_and_resume_events(
        event100_xml.as_deref(),
        kb_res.as_deref(),
        pt_res.as_deref(),
        event300_xml.as_deref(),
        firmware_ms,
        limit,
    );

    if !merged.is_empty() {
        return BootEventRead::ok(merged);
    }

    if let Some(msg) = event100_err {
        return match classify_win_event_error(&msg) {
            ReadStatus::Empty => BootEventRead::empty(),
            ReadStatus::AccessDenied => BootEventRead::access_denied(msg),
            _ => BootEventRead::error(msg),
        };
    }

    BootEventRead::empty()
}

pub fn current_boot_info() -> Result<CurrentBootInfo, CoreError> {
    let script = r#"
$os = Get-CimInstance -ClassName Win32_OperatingSystem
$fw = $null
try {
    $reg = Get-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power' -Name FwPOSTTime -ErrorAction SilentlyContinue
    if ($reg -and $null -ne $reg.FwPOSTTime) { $fw = [uint64]$reg.FwPOSTTime }
} catch {}
$sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
[pscustomobject]@{
    last_boot_utc = $os.LastBootUpTime.ToUniversalTime().ToString('o')
    firmware_ms = $fw
    current_user_sid = $sid
} | ConvertTo-Json -Compress
"#;
    let (ps_res, latest_kb27) = std::thread::scope(|scope| {
        let kb_h = scope.spawn(|| {
            query_wevtutil_xml(
                SYSTEM_CHANNEL,
                "/q:*[System[Provider[@Name='Microsoft-Windows-Kernel-Boot'] and (EventID=27)]]",
                &["/c:1", "/rd:true"],
            )
            .ok()
            .and_then(|xml| {
                parse_kernel_boot_type_events_xml_batch(&xml)
                    .into_iter()
                    .next()
            })
        });
        let ps = run_powershell(script, &[]);
        (ps, kb_h.join().ok().flatten())
    });

    let json = ps_res?;
    let payload: CurrentBootPayload = serde_json::from_str(json.trim())
        .map_err(|err| CoreError::Host(format!("failed to decode current boot info: {err}")))?;
    let os_last_boot_utc = DateTime::parse_from_rfc3339(&payload.last_boot_utc)
        .map_err(|err| CoreError::InvalidTimestamp(err.to_string()))?
        .with_timezone(&Utc);
    let last_boot_utc = resolve_effective_last_boot_utc(os_last_boot_utc, latest_kb27);

    Ok(CurrentBootInfo {
        last_boot_utc,
        firmware_ms: payload.firmware_ms,
        current_user_sid: payload.current_user_sid,
    })
}

pub fn read_slowdown_events(since_utc: DateTime<Utc>) -> BootEventRead<SlowdownItem> {
    let iso = since_utc.format("%Y-%m-%dT%H:%M:%S%.3fZ");
    let query = format!(
        "/q:*[System[(EventID>=101 and EventID<=110) and TimeCreated[@SystemTime>='{iso}']]]"
    );

    match query_wevtutil_xml(DIAG_PERF_CHANNEL, &query, &["/rd:true"]) {
        Ok(xml) => parse_slowdown_events_xml_batch(&xml, since_utc),
        Err(msg) => match classify_win_event_error(&msg) {
            ReadStatus::Empty => BootEventRead::empty(),
            ReadStatus::AccessDenied => BootEventRead::access_denied(msg),
            _ => BootEventRead::error(msg),
        },
    }
}

pub fn read_shell_core_snapshot(since_utc: DateTime<Utc>) -> ShellCoreSnapshot {
    let oldest_utc = query_wevtutil_xml(SHELL_CORE_CHANNEL, "/q:*", &["/c:1"])
        .ok()
        .and_then(|xml| {
            split_event_xml_documents(&xml)
                .into_iter()
                .next()
                .and_then(|doc| {
                    boottime_core::parse_event_xml(doc)
                        .ok()
                        .and_then(|p| p.system.time_created_utc)
                })
        });

    let iso = since_utc.format("%Y-%m-%dT%H:%M:%S%.3fZ");
    let query = format!(
        "/q:*[System[(EventID=62170 or (EventID>=9705 and EventID<=9708)) and TimeCreated[@SystemTime>='{iso}']]]"
    );

    match query_wevtutil_xml(SHELL_CORE_CHANNEL, &query, &[]) {
        Ok(xml) => parse_shell_core_xml_batch(&xml, oldest_utc, since_utc),
        Err(msg) => match classify_win_event_error(&msg) {
            ReadStatus::Empty => ShellCoreSnapshot::ok(oldest_utc, Vec::new(), Vec::new()),
            ReadStatus::AccessDenied => {
                ShellCoreSnapshot::unreadable(ReadStatus::AccessDenied, msg)
            }
            _ => ShellCoreSnapshot::unreadable(ReadStatus::Error, msg),
        },
    }
}

pub fn scan_startup_sources(include_advanced: bool) -> Result<StartupInventory, CoreError> {
    let include_flag = if include_advanced { "1" } else { "0" };
    let script = r#"
$includeAdvanced = $env:BT_INCLUDE_ADVANCED -eq '1'
$sources = New-Object System.Collections.Generic.List[object]

function Get-ApprovedHexMap([string]$path) {
    $map = @{}
    if (-not (Test-Path $path)) { return $map }
    try {
        $props = (Get-ItemProperty -Path $path -ErrorAction Stop).PSObject.Properties
        foreach ($p in $props) {
            if ($p.Name -in 'PSPath','PSParentPath','PSChildName','PSDrive','PSProvider') { continue }
            if ($p.Value -is [byte[]]) {
                $map[$p.Name.ToLowerInvariant()] = -join ($p.Value | ForEach-Object { '{0:x2}' -f $_ })
            }
        }
    } catch {}
    return $map
}

function Add-RegSource([string]$sourceId, [string]$kind, [string]$tier, $defs) {
    $items = New-Object System.Collections.Generic.List[object]
    $status = 'complete'
    $errMsg = $null
    foreach ($def in $defs) {
        if (-not (Test-Path $def.Path)) { continue }
        $approved = if ($def.ApprovedPath) { Get-ApprovedHexMap $def.ApprovedPath } else { @{} }
        try {
            $props = (Get-ItemProperty -Path $def.Path -ErrorAction Stop).PSObject.Properties
            foreach ($p in $props) {
                if ($p.Name -in 'PSPath','PSParentPath','PSChildName','PSDrive','PSProvider') { continue }
                $cmd = [string]$p.Value
                if ([string]::IsNullOrWhiteSpace($cmd)) { continue }
                $approvedHex = $approved[$p.Name.ToLowerInvariant()]
                $state = if ($approvedHex) { $null } else { 'enabled' }
                $items.Add([pscustomobject]@{
                    id = "$kind`:$($def.Scope)`:$($def.Tag)`:$($p.Name)".ToLowerInvariant()
                    name = $p.Name
                    source_kind = $kind
                    tier = $tier
                    scope = $def.Scope
                    state = $state
                    startup_approved_hex = $approvedHex
                    control_capability = $def.Cap
                    location = $def.Display
                    command = $cmd
                    triggers = @('logon')
                    requires_elevation = ($def.Cap -eq 'elevation_required')
                })
            }
        } catch {
            $status = 'partial'
            $errMsg = $_.Exception.Message
        }
    }
    $sources.Add([pscustomobject]@{
        source_id = $sourceId
        source_kind = $kind
        tier = $tier
        status = $status
        error_message = $errMsg
        items = $items
    })
}

# 1. Registry Run / RunOnce / Policies\Explorer\Run
Add-RegSource 'registry_run' 'registry_run' 'default' @(
    @{ Path='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'; Display='HKCU\Software\Microsoft\Windows\CurrentVersion\Run'; ApprovedPath='HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'; Scope='current_user'; Tag='hkcu64'; Cap='toggleable' },
    @{ Path='HKLM:\Software\Microsoft\Windows\CurrentVersion\Run'; Display='HKLM\Software\Microsoft\Windows\CurrentVersion\Run'; ApprovedPath='HKLM:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'; Scope='machine'; Tag='hklm64'; Cap='elevation_required' },
    @{ Path='HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run'; Display='HKLM\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run'; ApprovedPath='HKLM:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32'; Scope='machine'; Tag='hklm32'; Cap='elevation_required' }
)
Add-RegSource 'registry_run_once' 'registry_run_once' 'default' @(
    @{ Path='HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce'; Display='HKCU\Software\Microsoft\Windows\CurrentVersion\RunOnce'; ApprovedPath=$null; Scope='current_user'; Tag='hkcu64'; Cap='read_only' },
    @{ Path='HKLM:\Software\Microsoft\Windows\CurrentVersion\RunOnce'; Display='HKLM\Software\Microsoft\Windows\CurrentVersion\RunOnce'; ApprovedPath=$null; Scope='machine'; Tag='hklm64'; Cap='read_only' },
    @{ Path='HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\RunOnce'; Display='HKLM\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\RunOnce'; ApprovedPath=$null; Scope='machine'; Tag='hklm32'; Cap='read_only' }
)
Add-RegSource 'registry_policy_run' 'registry_policy_run' 'default' @(
    @{ Path='HKCU:\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run'; Display='HKCU\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run'; ApprovedPath=$null; Scope='current_user'; Tag='hkcu'; Cap='policy_managed' },
    @{ Path='HKLM:\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run'; Display='HKLM\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run'; ApprovedPath=$null; Scope='machine'; Tag='hklm'; Cap='policy_managed' }
)

# 2. Startup Folders
$folderItems = New-Object System.Collections.Generic.List[object]
$shell = $null
try { $shell = New-Object -ComObject WScript.Shell } catch {}
$folderDefs = @(
    @{ Dir=[Environment]::GetFolderPath('Startup'); ApprovedPath='HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder'; Scope='current_user'; Tag='user'; Cap='toggleable' },
    @{ Dir=[Environment]::GetFolderPath('CommonStartup'); ApprovedPath='HKLM:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder'; Scope='machine'; Tag='common'; Cap='elevation_required' }
)
$folderStatus = 'complete'
$folderErr = $null
foreach ($fd in $folderDefs) {
    if (-not $fd.Dir -or -not (Test-Path $fd.Dir)) { continue }
    $approved = Get-ApprovedHexMap $fd.ApprovedPath
    try {
        foreach ($f in (Get-ChildItem -Path $fd.Dir -File -ErrorAction Stop)) {
            if ($f.Name -ieq 'desktop.ini') { continue }
            $cmd = $f.FullName
            if ($f.Extension -ieq '.lnk' -and $shell) {
                try {
                    $lnk = $shell.CreateShortcut($f.FullName)
                    if ($lnk.TargetPath) {
                        $cmd = if ($lnk.Arguments) { "`"$($lnk.TargetPath)`" $($lnk.Arguments)" } else { "`"$($lnk.TargetPath)`"" }
                    }
                } catch {}
            }
            $approvedHex = $approved[$f.Name.ToLowerInvariant()]
            $state = if ($approvedHex) { $null } else { 'enabled' }
            $folderItems.Add([pscustomobject]@{
                id = "startup_folder:$($fd.Scope):$($fd.Tag):$($f.Name)".ToLowerInvariant()
                name = $f.BaseName
                source_kind = 'startup_folder'
                tier = 'default'
                scope = $fd.Scope
                state = $state
                startup_approved_hex = $approvedHex
                control_capability = $fd.Cap
                location = $f.FullName
                command = $cmd
                exists = (Test-Path $f.FullName)
                triggers = @('logon')
                requires_elevation = ($fd.Cap -eq 'elevation_required')
            })
        }
    } catch {
        $folderStatus = 'partial'
        $folderErr = $_.Exception.Message
    }
}
$sources.Add([pscustomobject]@{ source_id='startup_folder'; source_kind='startup_folder'; tier='default'; status=$folderStatus; error_message=$folderErr; items=$folderItems })

# 3. MSIX / Store StartupTask
$msixItems = New-Object System.Collections.Generic.List[object]
$msixStatus = 'complete'
$msixErr = $null
try {
    $appDataRoot = 'HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData'
    foreach ($pkg in (Get-AppxPackage -ErrorAction SilentlyContinue)) {
        $manifestPath = Join-Path $pkg.InstallLocation 'AppxManifest.xml'
        if (-not (Test-Path $manifestPath)) { continue }
        try {
            [xml]$manifest = Get-Content -Path $manifestPath -Raw -ErrorAction Stop
            $ns = New-Object System.Xml.XmlNamespaceManager($manifest.NameTable)
            $ns.AddNamespace('m', 'http://schemas.microsoft.com/appx/manifest/foundation/windows10')
            $ns.AddNamespace('desktop', 'http://schemas.microsoft.com/appx/manifest/desktop/windows10')
            $ns.AddNamespace('uap5', 'http://schemas.microsoft.com/appx/manifest/uap/windows10/5')
            $nodes = $manifest.SelectNodes('//desktop:Extension[@Category="windows.startupTask"] | //uap5:Extension[@Category="windows.startupTask"]', $ns)
            foreach ($node in $nodes) {
                $taskNode = $node.ChildNodes | Where-Object { $_.LocalName -eq 'StartupTask' } | Select-Object -First 1
                if (-not $taskNode) { continue }
                $taskId = $taskNode.GetAttribute('TaskId')
                $display = $taskNode.GetAttribute('DisplayName')
                if ([string]::IsNullOrWhiteSpace($display)) { $display = $pkg.Name }
                $exeAttr = $node.GetAttribute('Executable')
                $cmd = if ($exeAttr) { Join-Path $pkg.InstallLocation $exeAttr } else { $pkg.InstallLocation }
                $stateVal = $null
                $regStatePath = Join-Path (Join-Path $appDataRoot $pkg.PackageFamilyName) $taskId
                if (Test-Path $regStatePath) {
                    $sv = (Get-ItemProperty -Path $regStatePath -Name State -ErrorAction SilentlyContinue).State
                    $stateVal = if ($sv -eq 2 -or $sv -eq 4) { 'enabled' } elseif ($sv -eq 1 -or $sv -eq 3 -or $sv -eq 0) { 'disabled' } else { 'unknown' }
                } else {
                    $enAttr = $taskNode.GetAttribute('Enabled')
                    $stateVal = if ($enAttr -ieq 'true') { 'enabled' } else { 'disabled' }
                }
                $msixItems.Add([pscustomobject]@{
                    id = "msix:$($pkg.PackageFamilyName):$taskId".ToLowerInvariant()
                    name = $display
                    source_kind = 'msix_startup_task'
                    tier = 'default'
                    scope = 'current_user'
                    state = $stateVal
                    control_capability = 'read_only'
                    location = "$($pkg.PackageFamilyName)\$taskId"
                    command = $cmd
                    publisher = $pkg.Publisher
                    triggers = @('logon')
                    requires_elevation = $false
                })
            }
        } catch {}
    }
} catch {
    $msixStatus = 'partial'
    $msixErr = $_.Exception.Message
}
$sources.Add([pscustomobject]@{ source_id='msix_startup_task'; source_kind='msix_startup_task'; tier='default'; status=$msixStatus; error_message=$msixErr; items=$msixItems })

# 4. Scheduled Tasks
$taskItems = New-Object System.Collections.Generic.List[object]
$taskStatus = 'complete'
$taskErr = $null
try {
    foreach ($t in (Get-ScheduledTask -ErrorAction Stop)) {
        $triggers = New-Object System.Collections.Generic.List[string]
        foreach ($tr in $t.Triggers) {
            $cn = $tr.CimClass.CimClassName
            if ($cn -match 'BootTrigger') { $triggers.Add('boot') }
            elseif ($cn -match 'LogonTrigger') { $triggers.Add('logon') }
            elseif ($cn -match 'TimeTrigger|CalendarTrigger|DailyTrigger|WeeklyTrigger|MonthlyTrigger') { $triggers.Add('time') }
            elseif ($cn -match 'EventTrigger') { $triggers.Add('event') }
            else { $triggers.Add('other') }
        }
        $hasStartupTrigger = ($triggers -contains 'boot') -or ($triggers -contains 'logon') -or ($triggers -contains 'time')
        $hasEventTrigger = ($triggers -contains 'event')
        if (-not $hasStartupTrigger -and -not ($includeAdvanced -and $hasEventTrigger)) { continue }
        $isSys = $t.TaskPath.ToLowerInvariant().StartsWith('\microsoft\windows\') -or $t.TaskPath.ToLowerInvariant() -eq '\microsoft\windows'
        $isAdv = $isSys -or (-not $hasStartupTrigger -and $hasEventTrigger)
        if ($isAdv -and -not $includeAdvanced) { continue }
        $act = $t.Actions | Select-Object -First 1
        $cmd = if ($act -and $act.Execute) {
            if ($act.Arguments) { "$($act.Execute) $($act.Arguments)" } else { "$($act.Execute)" }
        } else { "$($t.TaskPath)$($t.TaskName)" }
        $stateVal = if ($t.State -eq 'Disabled') { 'disabled' } else { 'enabled' }
        $cap = if ($isAdv) { 'read_only' } else { 'elevation_required' }
        $taskItems.Add([pscustomobject]@{
            id = "task:$($t.TaskPath)$($t.TaskName)".ToLowerInvariant()
            name = $t.TaskName
            source_kind = 'scheduled_task'
            tier = if ($isAdv) { 'advanced' } else { 'default' }
            task_folder = $t.TaskPath
            scope = 'machine'
            state = $stateVal
            control_capability = $cap
            location = "$($t.TaskPath)$($t.TaskName)"
            command = $cmd
            description = $t.Description
            triggers = @($triggers | Select-Object -Unique)
            requires_elevation = ($cap -eq 'elevation_required')
        })
    }
} catch {
    $taskStatus = 'partial'
    $taskErr = $_.Exception.Message
}
$sources.Add([pscustomobject]@{ source_id='scheduled_task'; source_kind='scheduled_task'; tier='default'; status=$taskStatus; error_message=$taskErr; items=$taskItems })

# 5. Windows Services
$svcItems = New-Object System.Collections.Generic.List[object]
$svcStatus = 'complete'
$svcErr = $null
try {
    foreach ($svc in (Get-CimInstance -ClassName Win32_Service -ErrorAction Stop)) {
        if ($svc.StartMode -notin @('Auto','Disabled')) { continue }
        $regPath = "HKLM:\SYSTEM\CurrentControlSet\Services\$($svc.Name)"
        $startType = if ($svc.StartMode -eq 'Auto') { 2 } else { 4 }
        $delayed = $false
        if (Test-Path $regPath) {
            $sp = Get-ItemProperty -Path $regPath -ErrorAction SilentlyContinue
            if ($null -ne $sp.Start) { $startType = [uint32]$sp.Start }
            if ($null -ne $sp.DelayedAutostart -and $sp.DelayedAutostart -eq 1) { $delayed = $true }
        }
        $pathLower = ([string]$svc.PathName).ToLowerInvariant()
        $isSystem = $pathLower -match '\\windows\\system32\\' -or $pathLower -match '\\windows\\syswow64\\'
        if ($isSystem -and -not $includeAdvanced) { continue }
        $cap = if ($isSystem) { 'system_protected' } else { 'elevation_required' }
        $svcItems.Add([pscustomobject]@{
            id = "service:$($svc.Name)".ToLowerInvariant()
            name = if ($svc.DisplayName) { $svc.DisplayName } else { $svc.Name }
            source_kind = 'windows_service'
            tier = if ($isSystem) { 'advanced' } else { 'default' }
            scope = 'machine'
            service_start_type = $startType
            service_delayed = $delayed
            control_capability = $cap
            location = $svc.Name
            command = [string]$svc.PathName
            description = $svc.Description
            triggers = @('boot')
            requires_elevation = ($cap -eq 'elevation_required')
        })
    }
} catch {
    $svcStatus = 'partial'
    $svcErr = $_.Exception.Message
}
$sources.Add([pscustomobject]@{ source_id='windows_service'; source_kind='windows_service'; tier='default'; status=$svcStatus; error_message=$svcErr; items=$svcItems })

# 6. Advanced autoruns (read-only)
if ($includeAdvanced) {
    $advItems = New-Object System.Collections.Generic.List[object]
    $advDefs = @(
        @{ Path='HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'; Names=@('Userinit','Shell'); Trigger='shell_load' },
        @{ Path='HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Windows'; Names=@('AppInit_DLLs'); Trigger='application_launch' },
        @{ Path='HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager'; Names=@('BootExecute'); Trigger='boot' },
        @{ Path='HKLM:\SYSTEM\CurrentControlSet\Control\Lsa'; Names=@('Authentication Packages','Notification Packages','Security Packages'); Trigger='boot' },
        @{ Path='HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ShellExecuteHooks'; Names=$null; Trigger='shell_load' },
        @{ Path='HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Browser Helper Objects'; Names=$null; Trigger='application_launch' },
        @{ Path='HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Drivers32'; Names=$null; Trigger='other' },
        @{ Path='HKLM:\SYSTEM\CurrentControlSet\Control\Print\Monitors'; Names=$null; Trigger='boot' },
        @{ Path='HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options'; Names=$null; Trigger='application_launch' }
    )
    foreach ($ad in $advDefs) {
        if (-not (Test-Path $ad.Path)) { continue }
        try {
            if ($ad.Names) {
                $item = Get-ItemProperty -Path $ad.Path -ErrorAction SilentlyContinue
                foreach ($n in $ad.Names) {
                    $val = $item.$n
                    if ($null -eq $val) { continue }
                    $str = ($val -join '; ').Trim()
                    if ([string]::IsNullOrWhiteSpace($str)) { continue }
                    $advItems.Add([pscustomobject]@{
                        id = "advanced:$($ad.Path):$n".ToLowerInvariant()
                        name = $n
                        source_kind = 'advanced_autorun'
                        tier = 'advanced'
                        scope = 'machine'
                        state = 'enabled'
                        control_capability = 'read_only'
                        location = "$($ad.Path)\$n"
                        command = $str
                        triggers = @($ad.Trigger)
                        requires_elevation = $false
                    })
                }
            } else {
                foreach ($sub in (Get-ChildItem -Path $ad.Path -ErrorAction SilentlyContinue)) {
                    $dbg = (Get-ItemProperty -Path $sub.PSPath -Name Debugger -ErrorAction SilentlyContinue).Debugger
                    if ($ad.Path -like '*Image File Execution Options*' -and [string]::IsNullOrWhiteSpace($dbg)) { continue }
                    $cmd = if ($dbg) { [string]$dbg } else { $sub.PSChildName }
                    $advItems.Add([pscustomobject]@{
                        id = "advanced:$($ad.Path):$($sub.PSChildName)".ToLowerInvariant()
                        name = $sub.PSChildName
                        source_kind = 'advanced_autorun'
                        tier = 'advanced'
                        scope = 'machine'
                        state = 'enabled'
                        control_capability = 'read_only'
                        location = $sub.PSPath.Replace('Microsoft.PowerShell.Core\Registry::','')
                        command = $cmd
                        triggers = @($ad.Trigger)
                        requires_elevation = $false
                    })
                }
            }
        } catch {}
    }
    $sources.Add([pscustomobject]@{ source_id='advanced_autorun'; source_kind='advanced_autorun'; tier='advanced'; status='complete'; error_message=$null; items=$advItems })
}

$sources | ConvertTo-Json -Depth 6 -Compress
"#;

    let json = run_powershell(script, &[("BT_INCLUDE_ADVANCED", include_flag)])?;
    decode_startup_inventory_json(&json, include_advanced, Utc::now()).map_err(CoreError::Host)
}

pub fn set_startup_item_enabled(item_id: &str, enabled: bool) -> Result<ToggleOutcome, CoreError> {
    let inventory = scan_startup_sources(true)?;
    let item = inventory
        .items
        .iter()
        .find(|i| i.id.eq_ignore_ascii_case(item_id))
        .ok_or_else(|| CoreError::NotFound(format!("startup item `{item_id}`")))?;

    if !can_toggle_capability(item.control_capability) {
        return Err(CoreError::AccessDenied(format!(
            "startup item `{}` is not toggleable ({:?})",
            item.id, item.control_capability
        )));
    }

    let previous_state = item.state;
    let target_state = if enabled {
        StartupState::Enabled
    } else {
        StartupState::Disabled
    };

    match item.source_kind {
        StartupSourceKind::RegistryRun => write_startup_approved_reg(item, enabled)?,
        StartupSourceKind::StartupFolder => write_startup_approved_folder(item, enabled)?,
        StartupSourceKind::ScheduledTask => toggle_scheduled_task(item, enabled)?,
        StartupSourceKind::WindowsService => toggle_service(item, enabled)?,
        other => {
            return Err(CoreError::Unsupported(format!(
                "toggling source kind `{other:?}` is not supported"
            )));
        }
    }

    let verified = scan_startup_sources(item.tier == boottime_core::StartupTier::Advanced)
        .ok()
        .and_then(|inv| {
            inv.items
                .into_iter()
                .find(|i| i.id.eq_ignore_ascii_case(&item.id))
                .map(|i| i.state == target_state)
        })
        .unwrap_or(false);

    Ok(ToggleOutcome {
        previous_state,
        new_state: target_state,
        verified,
        message: None,
    })
}

fn write_startup_approved_reg(item: &StartupItem, enabled: bool) -> Result<(), CoreError> {
    let key = if item.id.contains(":hklm32:") {
        r"HKLM\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32"
    } else if item.scope == StartupScope::Machine {
        r"HKLM\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
    } else {
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
    };
    let blob = encode_startup_approved(enabled, unix_to_filetime(Utc::now()));
    let hex = bytes_to_hex(&blob);
    run_command(
        "reg",
        &[
            "add",
            key,
            "/v",
            &item.name,
            "/t",
            "REG_BINARY",
            "/d",
            &hex,
            "/f",
        ],
        &[],
    )?;
    Ok(())
}

fn write_startup_approved_folder(item: &StartupItem, enabled: bool) -> Result<(), CoreError> {
    let key = if item.scope == StartupScope::Machine {
        r"HKLM\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder"
    } else {
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder"
    };
    let filename = Path::new(&item.location)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&item.name);
    let blob = encode_startup_approved(enabled, unix_to_filetime(Utc::now()));
    let hex = bytes_to_hex(&blob);
    run_command(
        "reg",
        &[
            "add",
            key,
            "/v",
            filename,
            "/t",
            "REG_BINARY",
            "/d",
            &hex,
            "/f",
        ],
        &[],
    )?;
    Ok(())
}

fn toggle_scheduled_task(item: &StartupItem, enabled: bool) -> Result<(), CoreError> {
    let (task_path, task_name) = match item.location.rfind('\\') {
        Some(idx) => (&item.location[..=idx], &item.location[idx + 1..]),
        None => ("\\", item.location.as_str()),
    };
    let verb = if enabled { "Enable" } else { "Disable" };
    let script = format!(
        "{verb}-ScheduledTask -TaskPath $env:BT_TASK_PATH -TaskName $env:BT_TASK_NAME | Out-Null"
    );
    run_powershell(
        &script,
        &[("BT_TASK_PATH", task_path), ("BT_TASK_NAME", task_name)],
    )?;
    Ok(())
}

fn toggle_service(item: &StartupItem, enabled: bool) -> Result<(), CoreError> {
    let mode = if enabled { "auto" } else { "disabled" };
    run_command("sc", &["config", &item.location, "start=", mode], &[])?;
    Ok(())
}

pub fn check_acl_status() -> Result<boottime_core::AclStatus, CoreError> {
    let sid = current_user_sid()?;
    let backup_path = default_acl_backup_path();
    let backup_exists = backup_path.exists();

    let output = run_command("wevtutil", &["gl", DIAG_PERF_CHANNEL], &[])?;
    let sddl = extract_sddl_from_wevtutil_gl(&output).ok_or_else(|| {
        CoreError::Host("channelAccess SDDL missing from `wevtutil gl` output".to_string())
    })?;

    let state = if sddl_has_read_ace(&sddl, &sid) {
        boottime_core::AclState::Granted
    } else {
        boottime_core::AclState::NotGranted
    };

    Ok(boottime_core::AclStatus {
        state,
        backup_exists,
        message: Some(format!(
            "channel `{DIAG_PERF_CHANNEL}` checked for SID `{sid}`"
        )),
    })
}

fn apply_eventlog_channel_sddl(sddl: &str) -> Result<(), CoreError> {
    let trimmed = sddl.trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '"' | '\''))
    {
        return Err(CoreError::InvalidField {
            field: "channelAccess".to_string(),
            value: sddl.to_string(),
        });
    }

    if is_process_elevated() {
        let ca_arg = format!("/ca:{trimmed}");
        run_command("wevtutil", &["sl", DIAG_PERF_CHANNEL, &ca_arg], &[])?;
        return Ok(());
    }

    // Non-elevated GUI: trigger UAC elevation for `wevtutil.exe sl ...` cleanly.
    let script = r#"
$proc = Start-Process -FilePath 'wevtutil.exe' `
    -ArgumentList @('sl', $env:BOOTTIME_EVENT_CHANNEL, ('/ca:' + $env:BOOTTIME_EVENT_SDDL)) `
    -Verb RunAs -WindowStyle Hidden -Wait -PassThru
if ($null -eq $proc -or $proc.ExitCode -ne 0) {
    $code = if ($null -eq $proc) { -1 } else { $proc.ExitCode }
    throw "wevtutil exited with code $code"
}
"#;
    run_powershell(
        script,
        &[
            ("BOOTTIME_EVENT_CHANNEL", DIAG_PERF_CHANNEL),
            ("BOOTTIME_EVENT_SDDL", trimmed),
        ],
    )?;
    Ok(())
}

pub fn grant_read_only_acl() -> Result<boottime_core::AclStatus, CoreError> {
    let sid = current_user_sid()?;
    let backup_path = default_acl_backup_path();
    let output = run_command("wevtutil", &["gl", DIAG_PERF_CHANNEL], &[])?;
    let current_sddl = extract_sddl_from_wevtutil_gl(&output).ok_or_else(|| {
        CoreError::Host("channelAccess SDDL missing from `wevtutil gl` output".to_string())
    })?;

    if sddl_has_read_ace(&current_sddl, &sid) {
        return Ok(boottime_core::AclStatus {
            state: boottime_core::AclState::Granted,
            backup_exists: backup_path.exists(),
            message: Some("read-only ACL is already granted for current user".to_string()),
        });
    }

    if !backup_path.exists() {
        if let Some(parent) = backup_path.parent() {
            fs::create_dir_all(parent).map_err(|err| {
                CoreError::Host(format!(
                    "failed to create ACL backup directory `{}`: {err}",
                    parent.display()
                ))
            })?;
        }
        fs::write(&backup_path, &current_sddl).map_err(|err| {
            CoreError::Host(format!(
                "failed to write ACL backup `{}`: {err}",
                backup_path.display()
            ))
        })?;
    }

    let updated_sddl = sddl_append_read_ace(&current_sddl, &sid);
    apply_eventlog_channel_sddl(&updated_sddl)?;

    Ok(boottime_core::AclStatus {
        state: boottime_core::AclState::Granted,
        backup_exists: backup_path.exists(),
        message: Some(format!(
            "granted read-only access (0x1) and saved backup at `{}`",
            backup_path.display()
        )),
    })
}

pub fn restore_acl_from_backup() -> Result<boottime_core::AclStatus, CoreError> {
    let backup_path = default_acl_backup_path();
    if backup_path.exists() {
        let original_sddl = fs::read_to_string(&backup_path).map_err(|err| {
            CoreError::Host(format!(
                "failed to read ACL backup `{}`: {err}",
                backup_path.display()
            ))
        })?;
        let trimmed = original_sddl.trim();
        if !trimmed.is_empty() {
            apply_eventlog_channel_sddl(trimmed)?;
            let _ = fs::remove_file(&backup_path);

            let sid = current_user_sid().ok();
            let state = sid
                .as_deref()
                .map(|s| {
                    if sddl_has_read_ace(trimmed, s) {
                        boottime_core::AclState::Granted
                    } else {
                        boottime_core::AclState::NotGranted
                    }
                })
                .unwrap_or(boottime_core::AclState::Unknown);

            return Ok(boottime_core::AclStatus {
                state,
                backup_exists: false,
                message: Some("restored original event-log SDDL from backup".to_string()),
            });
        }
    }

    // Fallback when backup file is absent: actively strip current user's read ACE from live SDDL.
    let sid = current_user_sid()?;
    let output = run_command("wevtutil", &["gl", DIAG_PERF_CHANNEL], &[])?;
    let current_sddl = extract_sddl_from_wevtutil_gl(&output).ok_or_else(|| {
        CoreError::Host("channelAccess SDDL missing from `wevtutil gl` output".to_string())
    })?;

    if !sddl_has_read_ace(&current_sddl, &sid) {
        return Ok(boottime_core::AclStatus {
            state: boottime_core::AclState::NotGranted,
            backup_exists: false,
            message: Some("read-only event-log access is already revoked".to_string()),
        });
    }

    let stripped_sddl = sddl_remove_read_ace(&current_sddl, &sid);
    apply_eventlog_channel_sddl(&stripped_sddl)?;

    Ok(boottime_core::AclStatus {
        state: boottime_core::AclState::NotGranted,
        backup_exists: false,
        message: Some("revoked read-only event-log access for current user".to_string()),
    })
}

const HKCU_RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const HKCU_STARTUP_APPROVED_RUN_KEY: &str =
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

fn hkcu_aumid_key() -> String {
    format!(r"HKCU\Software\Classes\AppUserModelId\{BOOTTIME_AUMID}")
}

fn hkcu_notif_settings_key() -> String {
    format!(
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\{BOOTTIME_AUMID}"
    )
}

fn hkcu_protocol_key() -> String {
    format!(r"HKCU\Software\Classes\{BOOTTIME_URI_SCHEME}")
}

struct ComGuard {
    uninitialize: bool,
}

impl ComGuard {
    fn init_mta() -> Self {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let uninitialize = hr.is_ok();
        Self { uninitialize }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.uninitialize {
            use windows::Win32::System::Com::CoUninitialize;
            unsafe {
                CoUninitialize();
            }
        }
    }
}

pub(crate) fn set_current_process_aumid(aumid: &str) {
    use windows::core::HSTRING;
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    let wide = HSTRING::from(aumid);
    let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(&wide) };
}

pub(crate) fn query_startup_registration() -> (StartupRegistrationState, Option<String>) {
    let run_out = run_command(
        "reg",
        &["query", HKCU_RUN_KEY, "/v", BOOTTIME_RUN_VALUE_NAME],
        &[],
    )
    .ok();
    let command = run_out
        .as_deref()
        .and_then(|out| parse_reg_query_string_value(out, BOOTTIME_RUN_VALUE_NAME));

    if command.is_none() {
        return (StartupRegistrationState::NotRegistered, None);
    }

    let approved_out = run_command(
        "reg",
        &[
            "query",
            HKCU_STARTUP_APPROVED_RUN_KEY,
            "/v",
            BOOTTIME_RUN_VALUE_NAME,
        ],
        &[],
    )
    .ok();
    let approved_state = approved_out
        .as_deref()
        .and_then(|out| parse_reg_query_binary_hex(out, BOOTTIME_RUN_VALUE_NAME))
        .map(|bytes| decode_startup_approved(&bytes));

    let state = match approved_state {
        Some(StartupState::Disabled) => StartupRegistrationState::Disabled,
        _ => StartupRegistrationState::Enabled,
    };
    (state, command)
}

pub(crate) fn set_startup_registration(
    exe_path: &str,
    enabled: bool,
) -> Result<(StartupRegistrationState, Option<String>), CoreError> {
    let command = format_startup_run_command(exe_path);
    run_command(
        "reg",
        &[
            "add",
            HKCU_RUN_KEY,
            "/v",
            BOOTTIME_RUN_VALUE_NAME,
            "/t",
            "REG_SZ",
            "/d",
            &command,
            "/f",
        ],
        &[],
    )?;

    let filetime = if enabled {
        0
    } else {
        unix_to_filetime(Utc::now())
    };
    let blob_hex = bytes_to_hex(&encode_startup_approved(enabled, filetime));
    run_command(
        "reg",
        &[
            "add",
            HKCU_STARTUP_APPROVED_RUN_KEY,
            "/v",
            BOOTTIME_RUN_VALUE_NAME,
            "/t",
            "REG_BINARY",
            "/d",
            &blob_hex,
            "/f",
        ],
        &[],
    )?;

    let state = if enabled {
        StartupRegistrationState::Enabled
    } else {
        StartupRegistrationState::Disabled
    };
    Ok((state, Some(command)))
}

pub(crate) fn query_hibernate_resume_task() -> (StartupRegistrationState, Option<String>) {
    let Ok(output) = Command::new("schtasks")
        .args(["/Query", "/TN", BOOTTIME_HIBERNATE_TASK_NAME, "/XML"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return (StartupRegistrationState::NotRegistered, None);
    };
    if !output.status.success() {
        return (StartupRegistrationState::NotRegistered, None);
    }
    let xml = decode_schtasks_output(&output.stdout);
    parse_schtasks_query_xml_state(&xml)
}

pub(crate) fn set_hibernate_resume_task(
    exe_path: &str,
    enabled: bool,
) -> Result<(StartupRegistrationState, Option<String>), CoreError> {
    if !enabled {
        let _ = run_command(
            "schtasks",
            &["/Delete", "/TN", BOOTTIME_HIBERNATE_TASK_NAME, "/F"],
            &[],
        );
        return Ok((StartupRegistrationState::NotRegistered, None));
    }

    let xml = build_hibernate_resume_task_xml(exe_path);
    let utf16_bytes = encode_utf16le_bom(&xml);
    let tmp_path = std::env::temp_dir().join(format!(
        "boottime-hibernate-task-{}-{}.xml",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    fs::write(&tmp_path, &utf16_bytes)
        .map_err(|err| CoreError::Host(format!("failed to write temporary task XML: {err}")))?;

    let tmp_str = tmp_path.to_string_lossy().into_owned();
    let create_res = run_command(
        "schtasks",
        &[
            "/Create",
            "/TN",
            BOOTTIME_HIBERNATE_TASK_NAME,
            "/XML",
            &tmp_str,
            "/F",
        ],
        &[],
    );
    let _ = fs::remove_file(&tmp_path);
    create_res?;

    Ok((
        StartupRegistrationState::Enabled,
        Some(format_hibernate_resume_task_command(exe_path)),
    ))
}

pub(crate) fn ensure_windows_identity(
    exe_path: &str,
    icon_png_path: &str,
) -> Result<(), CoreError> {
    let aumid_key = hkcu_aumid_key();
    // Use the raw filesystem path for Win32 AppUserModelId IconUri so both Settings and Toast
    // Action Center load the transparent PNG directly with no background pill.
    run_command(
        "reg",
        &[
            "add",
            &aumid_key,
            "/v",
            "DisplayName",
            "/t",
            "REG_SZ",
            "/d",
            "BootTime",
            "/f",
        ],
        &[],
    )?;
    run_command(
        "reg",
        &[
            "add",
            &aumid_key,
            "/v",
            "IconUri",
            "/t",
            "REG_SZ",
            "/d",
            icon_png_path,
            "/f",
        ],
        &[],
    )?;
    run_command(
        "reg",
        &[
            "add",
            &aumid_key,
            "/v",
            "IconBackgroundColor",
            "/t",
            "REG_SZ",
            "/d",
            "0",
            "/f",
        ],
        &[],
    )?;
    run_command(
        "reg",
        &[
            "add",
            &aumid_key,
            "/v",
            "ShowInSettings",
            "/t",
            "REG_DWORD",
            "/d",
            "1",
            "/f",
        ],
        &[],
    )?;

    // Remove any synthetic Notification Settings stub created by BootTime v3.3-v3.5.1 so
    // WpnUserService owns the key and the Windows 11 Settings toggle persists properly.
    let notif_key = hkcu_notif_settings_key();
    if let Ok(out) = run_command("reg", &["query", &notif_key], &[]) {
        if crate::helpers::is_synthetic_notification_settings_stub(&out) {
            let _ = run_command("reg", &["delete", &notif_key, "/f"], &[]);
        }
    }

    // Register per-user `boottime://` URI scheme for Toast click activation.
    let proto_key = hkcu_protocol_key();
    let proto_cmd_key = format!(r"{proto_key}\shell\open\command");
    let proto_icon_key = format!(r"{proto_key}\DefaultIcon");
    let exe_trimmed = exe_path.trim().trim_matches('"');
    let proto_cmd = format!("\"{exe_trimmed}\" \"%1\"");
    let proto_icon = format!("\"{exe_trimmed}\",0");

    run_command(
        "reg",
        &[
            "add",
            &proto_key,
            "/ve",
            "/t",
            "REG_SZ",
            "/d",
            "URL:BootTime Protocol",
            "/f",
        ],
        &[],
    )?;
    run_command(
        "reg",
        &[
            "add",
            &proto_key,
            "/v",
            "URL Protocol",
            "/t",
            "REG_SZ",
            "/d",
            "",
            "/f",
        ],
        &[],
    )?;
    let _ = run_command(
        "reg",
        &[
            "add",
            &proto_icon_key,
            "/ve",
            "/t",
            "REG_SZ",
            "/d",
            &proto_icon,
            "/f",
        ],
        &[],
    );
    run_command(
        "reg",
        &[
            "add",
            &proto_cmd_key,
            "/ve",
            "/t",
            "REG_SZ",
            "/d",
            &proto_cmd,
            "/f",
        ],
        &[],
    )?;

    // Best-effort: stamp PKEY_AppUserModel_ID onto BootTime Start Menu shortcuts on an STA thread.
    stamp_start_menu_shortcuts_aumid();
    Ok(())
}

fn stamp_start_menu_shortcuts_aumid() {
    let handle = std::thread::spawn(|| {
        use windows::Win32::System::Com::{
            CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
        };
        use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

        let com_hr =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        let mut dirs = Vec::new();
        if let Some(appdata) = std::env::var_os("APPDATA") {
            dirs.push(
                Path::new(&appdata)
                    .join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs"),
            );
        }
        if let Some(progdata) = std::env::var_os("ProgramData") {
            dirs.push(
                Path::new(&progdata)
                    .join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs"),
            );
        }
        let mut stamped_any = false;
        for dir in dirs {
            if visit_shortcuts_and_stamp(&dir, 0) {
                stamped_any = true;
            }
        }
        if stamped_any {
            unsafe {
                SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
            }
        }
        if com_hr.is_ok() {
            unsafe {
                CoUninitialize();
            }
        }
    });
    let _ = handle.join();
}

fn visit_shortcuts_and_stamp(dir: &Path, depth: usize) -> bool {
    if depth > 2 {
        return false;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    let mut stamped_any = false;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if visit_shortcuts_and_stamp(&path, depth + 1) {
                stamped_any = true;
            }
            continue;
        }
        let is_boottime_lnk = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
            && path
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.to_ascii_lowercase().contains("boottime"));
        if is_boottime_lnk && set_shortcut_aumid(&path, BOOTTIME_AUMID).is_ok() {
            stamped_any = true;
        }
    }
    stamped_any
}

fn set_shortcut_aumid(lnk_path: &Path, aumid: &str) -> windows::core::Result<()> {
    use windows::core::HSTRING;
    use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
    use windows::Win32::System::Com::IBindCtx;
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::UI::Shell::PropertiesSystem::{
        IPropertyStore, SHGetPropertyStoreFromParsingName, GPS_READWRITE,
    };

    let path_str = HSTRING::from(lnk_path.as_os_str());
    let store: IPropertyStore =
        unsafe { SHGetPropertyStoreFromParsingName(&path_str, None::<&IBindCtx>, GPS_READWRITE)? };
    let propvar = PROPVARIANT::from(aumid);
    unsafe {
        store.SetValue(&PKEY_AppUserModel_ID, &propvar)?;
        store.Commit()?;
    }
    Ok(())
}

pub(crate) fn unregister_windows_integration() -> Result<(), CoreError> {
    // Delete ONLY BootTime's own HKCU entries and scheduled task; never touch third-party items.
    let _ = run_command(
        "schtasks",
        &["/Delete", "/TN", BOOTTIME_HIBERNATE_TASK_NAME, "/F"],
        &[],
    );
    let _ = run_command(
        "reg",
        &["delete", HKCU_RUN_KEY, "/v", BOOTTIME_RUN_VALUE_NAME, "/f"],
        &[],
    );
    let _ = run_command(
        "reg",
        &[
            "delete",
            HKCU_STARTUP_APPROVED_RUN_KEY,
            "/v",
            BOOTTIME_RUN_VALUE_NAME,
            "/f",
        ],
        &[],
    );
    let aumid_key = hkcu_aumid_key();
    let _ = run_command("reg", &["delete", &aumid_key, "/f"], &[]);
    let notif_key = hkcu_notif_settings_key();
    let _ = run_command("reg", &["delete", &notif_key, "/f"], &[]);
    let proto_key = hkcu_protocol_key();
    let _ = run_command("reg", &["delete", &proto_key, "/f"], &[]);
    Ok(())
}

pub(crate) fn query_notification_integration() -> (bool, Option<bool>) {
    let aumid_key = hkcu_aumid_key();
    let identity_registered = run_command("reg", &["query", &aumid_key, "/v", "DisplayName"], &[])
        .ok()
        .and_then(|out| parse_reg_query_string_value(&out, "DisplayName"))
        .is_some();

    let winrt_enabled = {
        use windows::core::HSTRING;
        use windows::UI::Notifications::{NotificationSetting, ToastNotificationManager};
        let _com = ComGuard::init_mta();
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(BOOTTIME_AUMID))
            .and_then(|notifier| notifier.Setting())
            .ok()
            .map(|setting| setting == NotificationSetting::Enabled)
    };

    let notifications_enabled = match winrt_enabled {
        Some(val) => Some(val),
        None => {
            let notif_key = hkcu_notif_settings_key();
            run_command("reg", &["query", &notif_key, "/v", "Enabled"], &[])
                .ok()
                .and_then(|out| parse_reg_query_dword_value(&out, "Enabled"))
                .map(|val| val != 0)
        }
    };

    (identity_registered, notifications_enabled)
}

pub(crate) fn prime_windows_notification_handler() -> Result<(), CoreError> {
    use windows::core::HSTRING;
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{
        NotificationSetting, ToastNotification, ToastNotificationManager,
    };

    let _com = ComGuard::init_mta();
    let aumid = HSTRING::from(BOOTTIME_AUMID);
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&aumid)
        .map_err(|err| CoreError::Host(format!("failed to create Toast notifier: {err}")))?;

    if let Ok(setting) = notifier.Setting() {
        if setting != NotificationSetting::Enabled {
            return Ok(());
        }
    }

    let doc = XmlDocument::new()
        .map_err(|err| CoreError::Host(format!("failed to create Toast XML document: {err}")))?;
    let silent_xml = "<toast><visual><binding template=\"ToastGeneric\"><text>BootTime</text></binding></visual><audio silent=\"true\"/></toast>";
    doc.LoadXml(&HSTRING::from(silent_xml))
        .map_err(|err| CoreError::Host(format!("failed to load silent Toast XML: {err}")))?;
    let toast = ToastNotification::CreateToastNotification(&doc)
        .map_err(|err| CoreError::Host(format!("failed to build silent Toast: {err}")))?;
    let tag = HSTRING::from("boottime-init");
    let group = HSTRING::from("boottime-init");
    toast
        .SetSuppressPopup(true)
        .map_err(|err| CoreError::Host(format!("failed to suppress Toast popup: {err}")))?;
    toast
        .SetTag(&tag)
        .map_err(|err| CoreError::Host(format!("failed to set Toast tag: {err}")))?;
    toast
        .SetGroup(&group)
        .map_err(|err| CoreError::Host(format!("failed to set Toast group: {err}")))?;
    notifier
        .Show(&toast)
        .map_err(|err| CoreError::Host(format!("failed to register WPN handler: {err}")))?;

    std::thread::sleep(std::time::Duration::from_millis(150));
    if let Ok(history) = ToastNotificationManager::History() {
        let _ = history.RemoveGroupedTagWithId(&tag, &group, &aumid);
    }
    Ok(())
}

pub(crate) fn is_process_elevated() -> bool {
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let mut token = HANDLE::default();
    let opened = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
    if opened.is_err() {
        return false;
    }
    let mut elevation = TOKEN_ELEVATION::default();
    let mut returned_len: u32 = 0;
    let queried = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            Some((&mut elevation as *mut TOKEN_ELEVATION).cast::<c_void>()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned_len,
        )
    };
    let _ = unsafe { CloseHandle(token) };
    queried.is_ok() && elevation.TokenIsElevated != 0
}

pub(crate) fn relaunch_as_admin(exe_path: &str, args: &[String]) -> Result<(), CoreError> {
    let exe_trimmed = exe_path.trim().trim_matches('"').to_string();
    let params = crate::helpers::build_runas_arguments(args);

    let handle = std::thread::spawn(move || -> Result<(), CoreError> {
        use windows::core::{HSTRING, PCWSTR};
        use windows::Win32::System::Com::{
            CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
        };
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let com_hr =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        let op = HSTRING::from("runas");
        let file = HSTRING::from(exe_trimmed.as_str());
        let parameters = HSTRING::from(params.as_str());
        let res =
            unsafe { ShellExecuteW(None, &op, &file, &parameters, PCWSTR::null(), SW_SHOWNORMAL) };
        if com_hr.is_ok() {
            unsafe {
                CoUninitialize();
            }
        }
        let code = res.0 as isize;
        if code <= 32 {
            if code == 5 {
                return Err(CoreError::Host(
                    "Administrator elevation (UAC) was cancelled or denied".to_string(),
                ));
            }
            return Err(CoreError::Host(format!(
                "ShellExecuteW(runas) failed to launch `{exe_trimmed}` (code {code})"
            )));
        }
        Ok(())
    });

    handle
        .join()
        .map_err(|_| CoreError::Host("elevation launcher thread panicked".to_string()))?
}

pub(crate) fn send_boot_notification(payload: &BootNotificationPayload) -> Result<(), CoreError> {
    use windows::core::HSTRING;
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

    let _com = ComGuard::init_mta();
    let xml = format_toast_xml(payload);
    let doc = XmlDocument::new()
        .map_err(|err| CoreError::Host(format!("failed to create Toast XML document: {err}")))?;
    doc.LoadXml(&HSTRING::from(xml))
        .map_err(|err| CoreError::Host(format!("failed to load Toast XML: {err}")))?;
    let toast = ToastNotification::CreateToastNotification(&doc)
        .map_err(|err| CoreError::Host(format!("failed to build ToastNotification: {err}")))?;
    let notifier =
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(BOOTTIME_AUMID))
            .map_err(|err| CoreError::Host(format!("failed to create Toast notifier: {err}")))?;
    notifier
        .Show(&toast)
        .map_err(|err| CoreError::Host(format!("failed to display Toast notification: {err}")))?;
    Ok(())
}

pub(crate) fn open_windows_settings(uri: &str) -> Result<(), CoreError> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let op = HSTRING::from("open");
    let file = HSTRING::from(uri);
    let res = unsafe {
        ShellExecuteW(
            None,
            &op,
            &file,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err(CoreError::Host(format!(
            "ShellExecuteW failed to open `{uri}` (code {})",
            res.0 as isize
        )));
    }
    Ok(())
}

pub(crate) fn open_external_url(url: &str) -> Result<(), CoreError> {
    open_windows_settings(url)
}

pub(crate) fn query_system_appearance() -> boottime_core::SystemAppearance {
    let build = run_command(
        "reg",
        &[
            "query",
            r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "/v",
            "CurrentBuildNumber",
        ],
        &[],
    )
    .ok()
    .and_then(|out| parse_reg_query_string_value(&out, "CurrentBuildNumber"))
    .and_then(|raw| crate::helpers::parse_windows_build_number(&raw));

    if !build.is_some_and(crate::helpers::is_windows_11_build) {
        return crate::helpers::build_system_appearance(build, None, None, None, None);
    }

    let dwm_out = run_command(
        "reg",
        &["query", r"HKCU\Software\Microsoft\Windows\DWM"],
        &[],
    )
    .ok();
    let dwm_accent = dwm_out
        .as_deref()
        .and_then(|out| parse_reg_query_dword_value(out, "AccentColor"));
    let dwm_colorization = dwm_out
        .as_deref()
        .and_then(|out| parse_reg_query_dword_value(out, "ColorizationColor"));

    let accent_out = run_command(
        "reg",
        &[
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent",
        ],
        &[],
    )
    .ok();
    let explorer_accent = accent_out
        .as_deref()
        .and_then(|out| parse_reg_query_dword_value(out, "AccentColorMenu"));
    let palette = accent_out
        .as_deref()
        .and_then(|out| parse_reg_query_binary_hex(out, "AccentPalette"));

    crate::helpers::build_system_appearance(
        build,
        dwm_accent,
        explorer_accent,
        palette.as_deref(),
        dwm_colorization,
    )
}

pub(crate) fn fetch_release(tag: Option<&str>) -> Result<boottime_core::ReleaseInfo, CoreError> {
    let mut urls: Vec<String> = Vec::new();
    match tag.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => {
            urls.push(format!(
                "https://api.github.com/repos/{}/releases/tags/{raw}",
                boottime_core::GITHUB_REPO
            ));
            if !raw.starts_with('v') && !raw.starts_with('V') {
                urls.push(format!(
                    "https://api.github.com/repos/{}/releases/tags/v{raw}",
                    boottime_core::GITHUB_REPO
                ));
            }
        }
        None => {
            urls.push(boottime_core::GITHUB_RELEASES_API_LATEST.to_string());
        }
    }

    let script = r#"
try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
} catch {}
$req = [System.Net.HttpWebRequest]::Create($env:BOOTTIME_RELEASE_URL)
$req.UserAgent = 'BootTime-Updater'
$req.Accept = 'application/vnd.github+json'
$req.AllowAutoRedirect = $true
$req.Timeout = 15000
$req.ReadWriteTimeout = 15000
$resp = $req.GetResponse()
try {
    $stream = $resp.GetResponseStream()
    try {
        $reader = New-Object System.IO.StreamReader($stream, [System.Text.Encoding]::UTF8)
        try {
            [Console]::Out.Write($reader.ReadToEnd())
        } finally {
            $reader.Close()
        }
    } finally {
        $stream.Close()
    }
} finally {
    $resp.Close()
}
"#;

    let mut last_err = None;
    for url in &urls {
        match run_powershell(script, &[("BOOTTIME_RELEASE_URL", url.as_str())]) {
            Ok(body) => {
                return boottime_core::parse_github_release_json(&body);
            }
            Err(err) => {
                last_err = Some(err);
            }
        }
    }

    Err(last_err.unwrap_or_else(|| CoreError::Host("failed to fetch GitHub release".to_string())))
}

fn is_elevated_boottime_gui_running() -> bool {
    if is_process_elevated() {
        return false;
    }
    let script = r#"
$procs = @(Get-Process -Name 'BootTime' -ErrorAction SilentlyContinue)
foreach ($p in $procs) {
    try {
        $null = $p.Handle
    } catch [System.ComponentModel.Win32Exception] {
        [Console]::Out.WriteLine('ELEVATED')
        break
    } catch [System.UnauthorizedAccessException] {
        [Console]::Out.WriteLine('ELEVATED')
        break
    } catch {}
}
"#;
    run_powershell(script, &[])
        .map(|out| out.contains("ELEVATED"))
        .unwrap_or(false)
}

fn cleanup_stale_update_temp_dirs() {
    use std::time::{Duration, SystemTime};
    let Ok(entries) = fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    let cutoff = Duration::from_secs(3600);
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if !name_str.starts_with("boottime-update-") {
            continue;
        }
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let stale = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|mtime| now.duration_since(mtime).ok())
            .is_some_and(|age| age > cutoff);
        if stale {
            let _ = fs::remove_dir_all(&path);
        }
    }
}

pub(crate) fn apply_update(
    request: &boottime_core::UpdateApplyRequest,
) -> Result<boottime_core::UpdateApplyOutcome, CoreError> {
    let mut noop = |_p: boottime_core::UpdateProgress| {};
    apply_update_with_progress(request, &mut noop)
}

pub(crate) fn apply_update_with_progress(
    request: &boottime_core::UpdateApplyRequest,
    on_progress: &mut dyn FnMut(boottime_core::UpdateProgress),
) -> Result<boottime_core::UpdateApplyOutcome, CoreError> {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;

    use boottime_core::{
        parse_sha256_sums_for_asset, sha256_file, InstallEdition, UpdateApplyOutcome,
        UpdateProgress, UpdateProgressStage, GITHUB_DOWNLOAD_PREFIX,
    };

    let known_total_bytes = request
        .release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(&request.asset_name))
        .map(|a| a.size)
        .filter(|&s| s > 0);

    let emit = |cb: &mut dyn FnMut(UpdateProgress),
                stage: UpdateProgressStage,
                percent: Option<u8>,
                downloaded_bytes: u64,
                total_bytes: Option<u64>| {
        cb(UpdateProgress {
            stage,
            percent,
            downloaded_bytes,
            total_bytes,
            asset_name: request.asset_name.clone(),
        });
    };

    emit(
        on_progress,
        UpdateProgressStage::Preparing,
        Some(3),
        0,
        known_total_bytes,
    );
    cleanup_stale_update_temp_dirs();

    if !request.asset_url.starts_with(GITHUB_DOWNLOAD_PREFIX) {
        return Err(CoreError::InvalidField {
            field: "asset_url".to_string(),
            value: request.asset_url.clone(),
        });
    }
    if !request.checksums_url.starts_with(GITHUB_DOWNLOAD_PREFIX) {
        return Err(CoreError::InvalidField {
            field: "checksums_url".to_string(),
            value: request.checksums_url.clone(),
        });
    }

    let temp_dir = std::env::temp_dir().join(format!(
        "boottime-update-{}-{}",
        std::process::id(),
        Utc::now().timestamp_millis()
    ));
    fs::create_dir_all(&temp_dir)
        .map_err(|err| CoreError::Host(format!("failed to create update temp dir: {err}")))?;

    let cleanup = |dir: &Path| {
        let _ = fs::remove_dir_all(dir);
    };

    let sums_path = temp_dir.join("SHA256SUMS.txt");
    let asset_path = temp_dir.join(&request.asset_name);
    let sums_str = sums_path.to_string_lossy().into_owned();
    let asset_str = asset_path.to_string_lossy().into_owned();

    emit(
        on_progress,
        UpdateProgressStage::DownloadingChecksums,
        Some(6),
        0,
        known_total_bytes,
    );

    let sums_script = r#"
try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
} catch {}
$req = [System.Net.HttpWebRequest]::Create($env:BOOTTIME_SUMS_URL)
$req.UserAgent = 'BootTime-Updater'
$req.AllowAutoRedirect = $true
$req.Timeout = 30000
$req.ReadWriteTimeout = 30000
$resp = $req.GetResponse()
try {
    $inStream = $resp.GetResponseStream()
    try {
        $outStream = [System.IO.File]::Create($env:BOOTTIME_SUMS_PATH)
        try {
            $inStream.CopyTo($outStream)
        } finally {
            $outStream.Close()
        }
    } finally {
        $inStream.Close()
    }
} finally {
    $resp.Close()
}
"#;
    if let Err(err) = run_powershell(
        sums_script,
        &[
            ("BOOTTIME_SUMS_URL", request.checksums_url.as_str()),
            ("BOOTTIME_SUMS_PATH", sums_str.as_str()),
        ],
    ) {
        cleanup(&temp_dir);
        return Err(err);
    }

    emit(
        on_progress,
        UpdateProgressStage::DownloadingAsset,
        Some(10),
        0,
        known_total_bytes,
    );

    let download_script = r#"
$ErrorActionPreference = 'Stop'
try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
} catch {}
$req = [System.Net.HttpWebRequest]::Create($env:BOOTTIME_ASSET_URL)
$req.UserAgent = 'BootTime-Updater'
$req.AllowAutoRedirect = $true
$req.Timeout = 120000
$req.ReadWriteTimeout = 120000
$resp = $req.GetResponse()
try {
    $total = [int64]$resp.ContentLength
    if ($total -lt 0) { $total = 0 }
    $inStream = $resp.GetResponseStream()
    try {
        $outStream = [System.IO.File]::Create($env:BOOTTIME_ASSET_PATH)
        try {
            $buffer = New-Object byte[] 65536
            [int64]$downloaded = 0
            $sw = [System.Diagnostics.Stopwatch]::StartNew()
            [int64]$lastReportMs = -200
            while (($read = $inStream.Read($buffer, 0, $buffer.Length)) -gt 0) {
                $outStream.Write($buffer, 0, $read)
                $downloaded += $read
                $elapsed = $sw.ElapsedMilliseconds
                if (($elapsed - $lastReportMs) -ge 120) {
                    [Console]::Out.WriteLine("PROGRESS:${downloaded}:${total}")
                    [Console]::Out.Flush()
                    $lastReportMs = $elapsed
                }
            }
            [Console]::Out.WriteLine("PROGRESS:${downloaded}:${total}")
            [Console]::Out.Flush()
        } finally {
            $outStream.Close()
        }
    } finally {
        $inStream.Close()
    }
} finally {
    $resp.Close()
}
"#;

    let mut dl_cmd = new_powershell_command();
    dl_cmd
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            download_script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .env("BOOTTIME_ASSET_URL", request.asset_url.as_str())
        .env("BOOTTIME_ASSET_PATH", asset_str.as_str())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match dl_cmd.spawn() {
        Ok(c) => c,
        Err(err) => {
            cleanup(&temp_dir);
            return Err(CoreError::Host(format!(
                "failed to start update download: {err}"
            )));
        }
    };

    let mut last_downloaded: u64 = 0;
    let mut observed_total: Option<u64> = known_total_bytes;

    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            let trimmed = line.trim();
            if let Some((dl, maybe_total)) = crate::helpers::parse_update_progress_line(trimmed) {
                last_downloaded = dl;
                let total = maybe_total.or(known_total_bytes);
                observed_total = total;
                let pct = crate::helpers::compute_download_stage_percent(dl, total);
                emit(
                    on_progress,
                    UpdateProgressStage::DownloadingAsset,
                    Some(pct),
                    dl,
                    total,
                );
            }
        }
    }

    let status = match child.wait() {
        Ok(s) => s,
        Err(err) => {
            cleanup(&temp_dir);
            return Err(CoreError::Host(format!(
                "failed waiting for update download: {err}"
            )));
        }
    };

    if !status.success() {
        let mut stderr_msg = String::new();
        if let Some(mut stderr) = child.stderr.take() {
            use std::io::Read;
            let _ = stderr.read_to_string(&mut stderr_msg);
        }
        cleanup(&temp_dir);
        let detail = stderr_msg.trim();
        return Err(CoreError::Host(if detail.is_empty() {
            format!("update download failed (exit {status})")
        } else {
            format!("update download failed: {detail}")
        }));
    }

    emit(
        on_progress,
        UpdateProgressStage::VerifyingChecksum,
        Some(90),
        last_downloaded,
        observed_total,
    );

    let actual_hash = match sha256_file(&asset_path) {
        Ok(h) => h,
        Err(err) => {
            cleanup(&temp_dir);
            return Err(CoreError::Host(format!(
                "fail-closed: could not compute SHA-256 for `{}`: {err}",
                request.asset_name
            )));
        }
    };

    let sums_content = match fs::read_to_string(&sums_path) {
        Ok(c) => c,
        Err(err) => {
            cleanup(&temp_dir);
            return Err(CoreError::Host(format!(
                "fail-closed: could not read SHA256SUMS.txt: {err}"
            )));
        }
    };

    let expected_hash = match parse_sha256_sums_for_asset(&sums_content, &request.asset_name) {
        Ok(h) => h,
        Err(err) => {
            cleanup(&temp_dir);
            return Err(err);
        }
    };

    if actual_hash != expected_hash {
        cleanup(&temp_dir);
        return Err(CoreError::Host(format!(
            "fail-closed: SHA-256 mismatch for `{}` (expected {expected_hash}, got {actual_hash})",
            request.asset_name
        )));
    }

    if request.edition == InstallEdition::FullInstalled {
        use windows::core::{HSTRING, PCWSTR};
        use windows::Win32::System::Com::{
            CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
        };
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        emit(
            on_progress,
            UpdateProgressStage::Launching,
            Some(97),
            last_downloaded,
            observed_total,
        );

        let params = crate::helpers::build_nsis_update_args(request.launched_from_gui);
        let verb = if !request.launched_from_gui && is_elevated_boottime_gui_running() {
            "runas"
        } else {
            "open"
        };
        let com_hr =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        let op = HSTRING::from(verb);
        let file = HSTRING::from(asset_path.as_os_str());
        let parameters = HSTRING::from(params);
        let res =
            unsafe { ShellExecuteW(None, &op, &file, &parameters, PCWSTR::null(), SW_SHOWNORMAL) };
        if com_hr.is_ok() {
            unsafe {
                CoUninitialize();
            }
        }
        if (res.0 as isize) <= 32 {
            cleanup(&temp_dir);
            return Err(CoreError::Host(format!(
                "ShellExecuteW({verb}) failed to launch installer `{}` (code {})",
                request.asset_name, res.0 as isize
            )));
        }

        emit(
            on_progress,
            UpdateProgressStage::Completed,
            Some(100),
            last_downloaded,
            observed_total,
        );

        let message = if request.launched_from_gui {
            format!(
                "Verified {} and started one-click in-place update to v{}. BootTime will restart automatically.",
                request.asset_name, request.release.version
            )
        } else {
            format!(
                "Verified {} and launched one-click in-place updater for v{} (progress window auto-closes in a few seconds).",
                request.asset_name, request.release.version
            )
        };

        return Ok(UpdateApplyOutcome {
            applied_version: request.release.version.clone(),
            edition: request.edition,
            asset_name: request.asset_name.clone(),
            sha256: expected_hash,
            requires_restart: true,
            message,
        });
    }

    let extract_dir = temp_dir.join("extracted");
    emit(
        on_progress,
        UpdateProgressStage::Extracting,
        Some(94),
        last_downloaded,
        observed_total,
    );

    let extract_str = extract_dir.to_string_lossy().into_owned();
    let extract_script = match request.edition {
        InstallEdition::FullPortable => {
            r#"
Add-Type -AssemblyName System.IO.Compression.FileSystem
if (Test-Path -LiteralPath $env:BOOTTIME_EXTRACT_DIR) {
    Remove-Item -LiteralPath $env:BOOTTIME_EXTRACT_DIR -Recurse -Force
}
[System.IO.Compression.ZipFile]::ExtractToDirectory($env:BOOTTIME_ASSET_PATH, $env:BOOTTIME_EXTRACT_DIR)
$gui = Join-Path $env:BOOTTIME_EXTRACT_DIR 'BootTime.exe'
$cli = Join-Path $env:BOOTTIME_EXTRACT_DIR 'bin\boottime.exe'
if (-not (Test-Path -LiteralPath $gui) -or -not (Test-Path -LiteralPath $cli)) {
    throw 'Downloaded portable archive is missing BootTime.exe or bin\boottime.exe.'
}
"#
        }
        InstallEdition::CliOnly => {
            r#"
Add-Type -AssemblyName System.IO.Compression.FileSystem
if (Test-Path -LiteralPath $env:BOOTTIME_EXTRACT_DIR) {
    Remove-Item -LiteralPath $env:BOOTTIME_EXTRACT_DIR -Recurse -Force
}
[System.IO.Compression.ZipFile]::ExtractToDirectory($env:BOOTTIME_ASSET_PATH, $env:BOOTTIME_EXTRACT_DIR)
$cli = Get-ChildItem -LiteralPath $env:BOOTTIME_EXTRACT_DIR -Recurse -Filter 'boottime.exe' | Select-Object -First 1
if (-not $cli) {
    throw 'Downloaded CLI archive is missing boottime.exe.'
}
"#
        }
        InstallEdition::FullInstalled => "",
    };
    if let Err(err) = run_powershell(
        extract_script,
        &[
            ("BOOTTIME_ASSET_PATH", asset_str.as_str()),
            ("BOOTTIME_EXTRACT_DIR", extract_str.as_str()),
        ],
    ) {
        cleanup(&temp_dir);
        return Err(err);
    }

    let script_path = temp_dir.join("apply-update.ps1");
    let script_body = crate::helpers::build_update_swapper_script(request.edition);
    if let Err(err) = fs::write(&script_path, script_body) {
        cleanup(&temp_dir);
        return Err(CoreError::Host(format!(
            "failed to write update helper script: {err}"
        )));
    }

    emit(
        on_progress,
        UpdateProgressStage::Launching,
        Some(97),
        last_downloaded,
        observed_total,
    );

    // Use CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP (never DETACHED_PROCESS, which Win32
    // forbids combining with CREATE_NO_WINDOW and breaks powershell.exe execution).
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    let mut cmd = new_powershell_command();
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
    ])
    .arg(&script_path)
    .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP)
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .env("BOOTTIME_PARENT_PID", request.current_pid.to_string())
    .env("BOOTTIME_ASSET_PATH", &asset_path)
    .env("BOOTTIME_EXTRACT_DIR", &extract_dir)
    .env("BOOTTIME_TARGET_DIR", &request.target_dir)
    .env("BOOTTIME_TEMP_DIR", &temp_dir)
    .env(
        "BOOTTIME_RELAUNCH_GUI",
        if request.launched_from_gui { "1" } else { "0" },
    );

    if let Err(err) = cmd.spawn() {
        cleanup(&temp_dir);
        return Err(CoreError::Host(format!(
            "failed to launch update helper: {err}"
        )));
    }

    emit(
        on_progress,
        UpdateProgressStage::Completed,
        Some(100),
        last_downloaded,
        observed_total,
    );

    let message = match request.edition {
        InstallEdition::FullPortable => format!(
            "Verified {} and scheduled portable in-place update to v{}.",
            request.asset_name, request.release.version
        ),
        InstallEdition::CliOnly => format!(
            "Verified {} and scheduled CLI + MCP update to v{}.",
            request.asset_name, request.release.version
        ),
        InstallEdition::FullInstalled => format!(
            "Verified {} and launched installer for v{}.",
            request.asset_name, request.release.version
        ),
    };

    Ok(UpdateApplyOutcome {
        applied_version: request.release.version.clone(),
        edition: request.edition,
        asset_name: request.asset_name.clone(),
        sha256: expected_hash,
        requires_restart: true,
        message,
    })
}
