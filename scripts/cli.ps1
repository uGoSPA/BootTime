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

$__btMain = {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory = $false)]
        [string]$Version
    )

    Set-StrictMode -Version Latest
    $ErrorActionPreference = 'Stop'

    if ($env:BOOTTIME_SCRIPT_SYNTAX_CHECK -eq '1') {
        return
    }

    $scriptDir = $null
    if (Test-Path -LiteralPath 'Variable:\PSScriptRoot') {
        $scriptDir = $PSScriptRoot
    }
    $localInstaller = if (-not [string]::IsNullOrWhiteSpace($scriptDir)) {
        Join-Path $scriptDir 'install.ps1'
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
        try {
            [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        } catch {
            # Older/newer runtimes may manage TLS defaults automatically.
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
