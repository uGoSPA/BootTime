# BootTime Windows CLI + MCP Installer (zero UAC).
#
# One-liner:
#   irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/cli.ps1 | iex
#
# Pin version:
#   $env:BOOTTIME_VERSION = 'v3.0.0'
#   irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/cli.ps1 | iex
#
# Direct invocation:
#   .\cli.ps1 [-Version <tag>]

[CmdletBinding()]
param(
    [Parameter(Mandatory = $false)]
    [string]$Version
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$localInstaller = if (-not [string]::IsNullOrWhiteSpace($PSScriptRoot)) {
    Join-Path $PSScriptRoot 'install.ps1'
} else {
    ''
}

if ($localInstaller -and (Test-Path -LiteralPath $localInstaller)) {
    $forwardArgs = @{ CliOnly = $true }
    if (-not [string]::IsNullOrWhiteSpace($Version)) {
        $forwardArgs.Version = $Version
    }
    & $localInstaller @forwardArgs
    return
}

$prevCliOnly = $env:BOOTTIME_CLI_ONLY
$prevFull = $env:BOOTTIME_INSTALL_FULL
$prevVersion = $env:BOOTTIME_VERSION

try {
    $env:BOOTTIME_CLI_ONLY = '1'
    Remove-Item Env:\BOOTTIME_INSTALL_FULL -ErrorAction SilentlyContinue
    if (-not [string]::IsNullOrWhiteSpace($Version)) {
        $env:BOOTTIME_VERSION = $Version
    }
    Invoke-Expression (Invoke-RestMethod -Uri 'https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.ps1' -UseBasicParsing)
} finally {
    if ($null -eq $prevCliOnly) {
        Remove-Item Env:\BOOTTIME_CLI_ONLY -ErrorAction SilentlyContinue
    } else {
        $env:BOOTTIME_CLI_ONLY = $prevCliOnly
    }
    if ($null -eq $prevFull) {
        Remove-Item Env:\BOOTTIME_INSTALL_FULL -ErrorAction SilentlyContinue
    } else {
        $env:BOOTTIME_INSTALL_FULL = $prevFull
    }
    if ($null -eq $prevVersion) {
        Remove-Item Env:\BOOTTIME_VERSION -ErrorAction SilentlyContinue
    } else {
        $env:BOOTTIME_VERSION = $prevVersion
    }
}
