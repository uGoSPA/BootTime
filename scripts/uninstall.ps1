# BootTime Windows Uninstaller.
#
# Safety guarantee:
#   This script NEVER re-enables Windows startup items that the user previously disabled.
#
# Usage:
#   .\uninstall.ps1           Remove binaries and PATH entry (preserve user data/history)
#   .\uninstall.ps1 -Purge    Also restore event-log ACL (if applicable) and delete user data
#
# Environment variable (for piped execution):
#   $env:BOOTTIME_PURGE = '1'
#   irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/uninstall.ps1 | iex

$__btMain = {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory = $false)]
        [switch]$Purge
    )

    Set-StrictMode -Version Latest
    $ErrorActionPreference = 'Stop'

    if ($env:BOOTTIME_SCRIPT_SYNTAX_CHECK -eq '1') {
        return
    }

    function Test-TruthyEnvValue {
        param([string]$Value)
        if ([string]::IsNullOrWhiteSpace($Value)) {
            return $false
        }
        return @('1', 'true', 'yes', 'on') -contains $Value.Trim().ToLowerInvariant()
    }

    function Stop-BootTimeProcesses {
        $names = @('BootTime', 'boottime')
        $procs = @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $names -contains $_.ProcessName })
        foreach ($proc in $procs) {
            try {
                if ($proc.MainWindowHandle -ne [IntPtr]::Zero) {
                    [void]$proc.CloseMainWindow()
                }
            } catch {
                # Process may have already exited.
            }
        }

        if ($procs.Count -gt 0) {
            Start-Sleep -Milliseconds 500
        }

        foreach ($proc in $procs) {
            try {
                if (-not $proc.HasExited) {
                    Write-Host "Stopping process $($proc.ProcessName) (PID $($proc.Id))..."
                    Stop-Process -Id $proc.Id -Force -ErrorAction Stop
                }
            } catch {
                # Ignore processes that already exited.
            }
        }
    }

    function Remove-UserPathEntry {
        param([Parameter(Mandatory = $true)][string]$Directory)

        $normalizedTarget = $Directory.Trim().TrimEnd('\')
        $currentUserPath = [Environment]::GetEnvironmentVariable('Path', 'User')
        if (-not [string]::IsNullOrEmpty($currentUserPath)) {
            $entries = @($currentUserPath -split ';')
            $kept = @()
            $removed = $false
            foreach ($entry in $entries) {
                $trimmed = $entry.Trim()
                if ($trimmed -eq '') {
                    continue
                }
                if ($trimmed.TrimEnd('\').Equals($normalizedTarget, [System.StringComparison]::OrdinalIgnoreCase)) {
                    $removed = $true
                    continue
                }
                $kept += $entry
            }
            if ($removed) {
                [Environment]::SetEnvironmentVariable('Path', ($kept -join ';'), 'User')
                Write-Host "Removed '$normalizedTarget' from User PATH."
            }
        }

        if (-not [string]::IsNullOrEmpty($env:PATH)) {
            $sessionKept = @()
            foreach ($entry in ($env:PATH -split ';')) {
                $trimmed = $entry.Trim()
                if ($trimmed -eq '') {
                    continue
                }
                if ($trimmed.TrimEnd('\').Equals($normalizedTarget, [System.StringComparison]::OrdinalIgnoreCase)) {
                    continue
                }
                $sessionKept += $entry
            }
            $env:PATH = $sessionKept -join ';'
        }
    }

    function Remove-BootTimeOwnWindowsRegistration {
        # Remove ONLY BootTime's own HKCU entries, optional Hibernate Resume scheduled task,
        # and materialized notification icon.
        # NEVER re-enable or modify third-party Windows startup items that the user disabled.
        try {
            & schtasks.exe /Delete /TN 'BootTime Hibernate Resume' /F 2>$null | Out-Null
        } catch {
            # Ignore when task was never registered.
        }
        $aumid = 'io.github.ugospa.boottime'
        $runValues = @(
            @{ Path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'; Name = 'BootTime' },
            @{ Path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'; Name = 'BootTime' }
        )
        foreach ($entry in $runValues) {
            if (Test-Path -LiteralPath $entry.Path) {
                Remove-ItemProperty -LiteralPath $entry.Path -Name $entry.Name -ErrorAction SilentlyContinue
            }
        }

        $keys = @(
            "HKCU:\Software\Classes\AppUserModelId\$aumid",
            "HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\$aumid",
            'HKCU:\Software\Classes\boottime'
        )
        foreach ($key in $keys) {
            if (Test-Path -LiteralPath $key) {
                Remove-Item -LiteralPath $key -Recurse -Force -ErrorAction SilentlyContinue
            }
        }

        if (-not [string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) {
            $iconFile = Join-Path $env:LOCALAPPDATA 'BootTime\icons\boottime.png'
            if (Test-Path -LiteralPath $iconFile) {
                Remove-Item -LiteralPath $iconFile -Force -ErrorAction SilentlyContinue
            }
            $iconDir = Split-Path -Parent $iconFile
            if ((Test-Path -LiteralPath $iconDir) -and (@(Get-ChildItem -LiteralPath $iconDir -Force -ErrorAction SilentlyContinue).Count -eq 0)) {
                Remove-Item -LiteralPath $iconDir -Force -ErrorAction SilentlyContinue
            }
        }
    }

    # Reject non-Windows PowerShell Core hosts clearly.
    if ($PSVersionTable.PSEdition -eq 'Core' -and -not $IsWindows) {
        throw 'BootTime is a Windows tool and cannot be uninstalled on this operating system.'
    }

    $doPurge = $Purge.IsPresent -or (Test-TruthyEnvValue -Value $env:BOOTTIME_PURGE)

    if ([string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) {
        throw 'LOCALAPPDATA environment variable is not set.'
    }

    $localRoot = Join-Path $env:LOCALAPPDATA 'BootTime'
    $binDir = Join-Path $localRoot 'bin'
    $binExe = Join-Path $binDir 'boottime.exe'
    $roamingRoot = if (-not [string]::IsNullOrWhiteSpace($env:APPDATA)) {
        Join-Path $env:APPDATA 'BootTime'
    } else {
        ''
    }

    # 1. Gracefully stop any running BootTime / boottime processes.
    Stop-BootTimeProcesses

    # 1b. Cleanly remove ONLY BootTime's own Windows startup, identity, notification, and URI scheme entries.
    Remove-BootTimeOwnWindowsRegistration

    # 2. If purging, restore original Event Log ACL BEFORE deleting data directories.
    if ($doPurge -and (Test-Path -LiteralPath $binExe)) {
        Write-Host 'Restoring Diagnostics-Performance/Operational event-log ACL (if backup exists)...'
        try {
            & $binExe setup-acl --restore
            if ($LASTEXITCODE -ne 0) {
                Write-Warning "boottime.exe setup-acl --restore exited with code $LASTEXITCODE. Continuing uninstall."
            }
        } catch {
            Write-Warning "Could not restore event-log ACL: $($_.Exception.Message). Continuing uninstall."
        }
    }

    # 3. Remove CLI binary directory.
    if (Test-Path -LiteralPath $binDir) {
        Remove-Item -LiteralPath $binDir -Recurse -Force
        Write-Host "Removed '$binDir'."
    } else {
        Write-Host "No BootTime bin directory found at '$binDir'."
    }

    # 4. Cleanly remove bin directory from User PATH (exact normalized match only).
    Remove-UserPathEntry -Directory $binDir

    # 5. Remove user data directories when -Purge is requested, or clean up empty root.
    if ($doPurge) {
        foreach ($dir in @($roamingRoot, $localRoot)) {
            if ($dir -and (Test-Path -LiteralPath $dir)) {
                Remove-Item -LiteralPath $dir -Recurse -Force
                Write-Host "Removed data directory '$dir'."
            }
        }
    } else {
        if (Test-Path -LiteralPath $localRoot) {
            $remaining = @(Get-ChildItem -LiteralPath $localRoot -Force -ErrorAction SilentlyContinue)
            if ($remaining.Count -eq 0) {
                Remove-Item -LiteralPath $localRoot -Force
                Write-Host "Removed empty directory '$localRoot'."
            } else {
                Write-Host "Preserved user data in '$localRoot' (re-run with -Purge to delete)."
            }
        }
        if ($roamingRoot -and (Test-Path -LiteralPath $roamingRoot)) {
            Write-Host "Preserved user data in '$roamingRoot' (re-run with -Purge to delete)."
        }
    }

    Write-Host 'Uninstall complete. Previously disabled Windows startup items were NOT modified.'
}

try {
    if ($null -ne $MyInvocation.MyCommand -and $MyInvocation.MyCommand.CommandType -eq 'ExternalScript') {
        & $__btMain @args
    } else {
        & $__btMain
    }
} finally {
    Remove-Variable -Name '__btMain' -ErrorAction SilentlyContinue
}
