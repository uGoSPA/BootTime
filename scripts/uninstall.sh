#!/bin/sh
# BootTime Windows Uninstaller for Git Bash / MSYS2 / Cygwin.
#
# Safety guarantee:
#   This script NEVER re-enables Windows startup items that the user previously disabled.
#
# Usage:
#   sh scripts/uninstall.sh            Remove binaries and PATH entry (preserve user data)
#   sh scripts/uninstall.sh --purge    Also restore event-log ACL (if applicable) and delete data
#
# Environment variable:
#   BOOTTIME_PURGE=1 sh scripts/uninstall.sh

set -eu

PURGE="${BOOTTIME_PURGE:-0}"

usage() {
    cat <<'EOF'
Usage: uninstall.sh [--purge]

Uninstalls BootTime on Windows from Git Bash, MSYS2, or Cygwin.
Never re-enables Windows startup items that the user previously disabled.

Options:
  --purge       Restore the original event-log ACL (if backup exists) and delete
                %APPDATA%\BootTime and %LOCALAPPDATA%\BootTime data directories.
                Can also be set via BOOTTIME_PURGE=1.
  -h, --help    Show this help message.
EOF
}

die() {
    printf 'Error: %s\n' "$1" >&2
    exit 1
}

is_truthy() {
    case "$(printf '%s' "${1:-}" | tr '[:upper:]' '[:lower:]')" in
        1|true|yes|on) return 0 ;;
        *) return 1 ;;
    esac
}

while [ $# -gt 0 ]; do
    case "$1" in
        --purge)
            PURGE="1"
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            die "Unknown option: $1 (try --help)"
            ;;
    esac
done

# Ensure we are running inside a Windows shell (Git Bash / MSYS2 / Cygwin).
UNAME_S="$(uname -s 2>/dev/null || echo unknown)"
case "$UNAME_S" in
    MINGW*|MSYS*|CYGWIN*) ;;
    *)
        if [ "${OS:-}" != "Windows_NT" ]; then
            die "BootTime targets Windows. Run this script in Git Bash, MSYS2, or Cygwin on Windows (detected: $UNAME_S)."
        fi
        ;;
esac

to_posix_path() {
    if command -v cygpath >/dev/null 2>&1; then
        cygpath -u "$1"
    else
        printf '%s' "$1"
    fi
}

to_win_path() {
    if command -v cygpath >/dev/null 2>&1; then
        cygpath -w "$1"
    else
        printf '%s' "$1"
    fi
}

stop_boottime_processes() {
    if command -v powershell.exe >/dev/null 2>&1; then
        powershell.exe -NoProfile -NonInteractive -Command '
            $names = @("BootTime", "boottime")
            $procs = @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $names -contains $_.ProcessName })
            foreach ($p in $procs) {
                try { if ($p.MainWindowHandle -ne [IntPtr]::Zero) { [void]$p.CloseMainWindow() } } catch {}
            }
            if ($procs.Count -gt 0) { Start-Sleep -Milliseconds 500 }
            foreach ($p in $procs) {
                try { if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction Stop } } catch {}
            }
        ' >/dev/null 2>&1 || true
    fi
}

remove_user_path_entry() {
    win_dir="$1"
    command -v powershell.exe >/dev/null 2>&1 || {
        printf "Warning: powershell.exe not found; remove '%s' from your Windows User PATH manually.\n" "$win_dir" >&2
        return 0
    }
    BOOTTIME_BIN_DIR="$win_dir" powershell.exe -NoProfile -NonInteractive -Command '
        $ErrorActionPreference = "Stop"
        $target = $env:BOOTTIME_BIN_DIR.Trim().TrimEnd("\")
        $current = [Environment]::GetEnvironmentVariable("Path", "User")
        if ([string]::IsNullOrEmpty($current)) { exit 0 }
        $kept = @()
        $removed = $false
        foreach ($entry in ($current -split ";")) {
            $trimmed = $entry.Trim()
            if ($trimmed -eq "") { continue }
            if ($trimmed.TrimEnd("\").Equals($target, [System.StringComparison]::OrdinalIgnoreCase)) {
                $removed = $true
                continue
            }
            $kept += $entry
        }
        if ($removed) {
            [Environment]::SetEnvironmentVariable("Path", ($kept -join ";"), "User")
            Write-Host "Removed $target from User PATH."
        }
    '
}

[ -n "${LOCALAPPDATA:-}" ] || die "LOCALAPPDATA environment variable is not set."
LOCALAPPDATA_POSIX="$(to_posix_path "$LOCALAPPDATA")"
LOCAL_ROOT="${LOCALAPPDATA_POSIX}/BootTime"
BIN_DIR="${LOCAL_ROOT}/bin"
BIN_EXE="${BIN_DIR}/boottime.exe"
BIN_DIR_WIN="$(to_win_path "$BIN_DIR")"

ROAMING_ROOT=""
if [ -n "${APPDATA:-}" ]; then
    ROAMING_ROOT="$(to_posix_path "$APPDATA")/BootTime"
fi

# 1. Gracefully stop any running BootTime / boottime processes.
stop_boottime_processes

# 2. If purging, restore original Event Log ACL BEFORE deleting data directories.
if is_truthy "$PURGE" && [ -f "$BIN_EXE" ]; then
    printf 'Restoring Diagnostics-Performance/Operational event-log ACL (if backup exists)...\n'
    if ! "$BIN_EXE" setup-acl --restore; then
        printf 'Warning: boottime.exe setup-acl --restore failed. Continuing uninstall.\n' >&2
    fi
fi

# 3. Remove CLI binary directory.
if [ -d "$BIN_DIR" ]; then
    rm -rf "$BIN_DIR"
    printf 'Removed %s.\n' "$BIN_DIR_WIN"
else
    printf 'No BootTime bin directory found at %s.\n' "$BIN_DIR_WIN"
fi

# 4. Cleanly remove bin directory from User PATH (exact normalized match only).
remove_user_path_entry "$BIN_DIR_WIN"

# 5. Remove data directories when --purge is requested, or clean up empty root.
if is_truthy "$PURGE"; then
    if [ -n "$ROAMING_ROOT" ] && [ -d "$ROAMING_ROOT" ]; then
        rm -rf "$ROAMING_ROOT"
        printf 'Removed data directory %s.\n' "$(to_win_path "$ROAMING_ROOT")"
    fi
    if [ -d "$LOCAL_ROOT" ]; then
        rm -rf "$LOCAL_ROOT"
        printf 'Removed data directory %s.\n' "$(to_win_path "$LOCAL_ROOT")"
    fi
else
    if [ -d "$LOCAL_ROOT" ]; then
        if rmdir "$LOCAL_ROOT" 2>/dev/null; then
            printf 'Removed empty directory %s.\n' "$(to_win_path "$LOCAL_ROOT")"
        else
            printf 'Preserved user data in %s (re-run with --purge to delete).\n' "$(to_win_path "$LOCAL_ROOT")"
        fi
    fi
    if [ -n "$ROAMING_ROOT" ] && [ -d "$ROAMING_ROOT" ]; then
        printf 'Preserved user data in %s (re-run with --purge to delete).\n' "$(to_win_path "$ROAMING_ROOT")"
    fi
fi

printf 'Uninstall complete. Previously disabled Windows startup items were NOT modified.\n'
