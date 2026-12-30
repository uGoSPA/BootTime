# BootTime Windows Installer (Full desktop GUI + CLI + MCP by default, or CLI-only with -CliOnly).
#
# Full desktop installer (default, verified via SHA256SUMS.txt):
#   irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.ps1 | iex
#
# CLI + MCP only (zero UAC):
#   irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/cli.ps1 | iex
#
# Pin version or select CLI-only mode via environment variables:
#   $env:BOOTTIME_VERSION = 'v3.0.0'
#   $env:BOOTTIME_CLI_ONLY = '1'
#   irm https://raw.githubusercontent.com/uGoSPA/BootTime/main/scripts/install.ps1 | iex
#
# Direct invocation:
#   .\install.ps1 [-Version <tag>] [-CliOnly] [-Full]

$__btMain = {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory = $false)]
        [string]$Version,

        [Parameter(Mandatory = $false)]
        [switch]$CliOnly,

        [Parameter(Mandatory = $false)]
        [switch]$Full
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

    function Get-BootTimeArch {
        $rawArch = $null
        try {
            $runtimeInfoType = 'System.Runtime.InteropServices.RuntimeInformation' -as [type]
            if ($runtimeInfoType) {
                $osArchProp = $runtimeInfoType.GetProperty('OSArchitecture')
                if ($osArchProp) {
                    $rawArch = [string]$osArchProp.GetValue($null, $null)
                }
            }
        } catch {
            $rawArch = $null
        }

        if ([string]::IsNullOrWhiteSpace($rawArch)) {
            if (-not [string]::IsNullOrWhiteSpace($env:PROCESSOR_ARCHITEW6432)) {
                $rawArch = $env:PROCESSOR_ARCHITEW6432
            } else {
                $rawArch = $env:PROCESSOR_ARCHITECTURE
            }
        }

        switch -Regex ($rawArch.Trim()) {
            '^(?i)(arm64|aarch64)$' { return 'arm64' }
            '^(?i)(x64|amd64|x86_64)$' { return 'x64' }
            default {
                throw "Unsupported Windows architecture '$rawArch'. Supported architectures: x64, arm64."
            }
        }
    }

    function Get-ExpectedSha256 {
        param(
            [Parameter(Mandatory = $true)][string]$SumsPath,
            [Parameter(Mandatory = $true)][string]$AssetName
        )

        $matchesFound = @()
        foreach ($line in (Get-Content -LiteralPath $SumsPath -Encoding UTF8)) {
            $trimmed = $line.Trim()
            if ([string]::IsNullOrWhiteSpace($trimmed) -or $trimmed.StartsWith('#')) {
                continue
            }
            if ($trimmed -match '^([0-9a-fA-F]{64})\s+\*?(.+)$') {
                $hash = $Matches[1].ToLowerInvariant()
                $file = $Matches[2].Trim()
                if ($file.StartsWith('./') -or $file.StartsWith('.\')) {
                    $file = $file.Substring(2)
                }
                if ($file.Equals($AssetName, [System.StringComparison]::OrdinalIgnoreCase)) {
                    $matchesFound += $hash
                }
            }
        }

        if ($matchesFound.Count -eq 0) {
            throw "Fail-closed: SHA256SUMS.txt does not contain an entry for '$AssetName'."
        }
        $uniqueHashes = @($matchesFound | Select-Object -Unique)
        if ($uniqueHashes.Count -gt 1) {
            throw "Fail-closed: SHA256SUMS.txt contains conflicting hashes for '$AssetName'."
        }
        return $uniqueHashes[0]
    }

    function Get-FileSha256Hex {
        param([Parameter(Mandatory = $true)][string]$LiteralPath)

        $sha = [System.Security.Cryptography.SHA256]::Create()
        $stream = [System.IO.File]::OpenRead($LiteralPath)
        try {
            $bytes = $sha.ComputeHash($stream)
            return ([System.BitConverter]::ToString($bytes)).Replace('-', '').ToLowerInvariant()
        } finally {
            $stream.Close()
            $sha.Dispose()
        }
    }

    function Add-UserPathEntry {
        param([Parameter(Mandatory = $true)][string]$Directory)

        $normalizedTarget = $Directory.Trim().TrimEnd('\')
        $currentUserPath = [Environment]::GetEnvironmentVariable('Path', 'User')
        if ($null -eq $currentUserPath) {
            $currentUserPath = ''
        }

        $entries = @($currentUserPath -split ';' | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne '' })
        $alreadyPresent = $false
        foreach ($entry in $entries) {
            if ($entry.TrimEnd('\').Equals($normalizedTarget, [System.StringComparison]::OrdinalIgnoreCase)) {
                $alreadyPresent = $true
                break
            }
        }

        if (-not $alreadyPresent) {
            $entries += $normalizedTarget
            [Environment]::SetEnvironmentVariable('Path', ($entries -join ';'), 'User')
            Write-Host "Added '$normalizedTarget' to User PATH."
        } else {
            Write-Host "'$normalizedTarget' is already in User PATH."
        }

        $sessionEntries = @($env:PATH -split ';' | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne '' })
        $inSession = $false
        foreach ($entry in $sessionEntries) {
            if ($entry.TrimEnd('\').Equals($normalizedTarget, [System.StringComparison]::OrdinalIgnoreCase)) {
                $inSession = $true
                break
            }
        }
        if (-not $inSession) {
            $env:PATH = if ([string]::IsNullOrWhiteSpace($env:PATH)) {
                $normalizedTarget
            } else {
                "$env:PATH;$normalizedTarget"
            }
        }
    }

    function Stop-BootTimeAtPath {
        param([Parameter(Mandatory = $true)][string]$ExePath)

        $normalizedExe = $ExePath.TrimEnd('\')
        $procs = @(Get-Process -Name 'boottime' -ErrorAction SilentlyContinue)
        foreach ($proc in $procs) {
            $procPath = $null
            try {
                $procPath = $proc.Path
            } catch {
                $procPath = $null
            }
            if ($procPath -and $procPath.Equals($normalizedExe, [System.StringComparison]::OrdinalIgnoreCase)) {
                Write-Host "Stopping running process: $procPath (PID $($proc.Id))"
                try {
                    Stop-Process -Id $proc.Id -Force -ErrorAction Stop
                } catch {
                    Write-Warning "Could not stop PID $($proc.Id): $($_.Exception.Message)"
                }
            }
        }
    }

    # Reject non-Windows PowerShell Core hosts clearly.
    if ($PSVersionTable.PSEdition -eq 'Core' -and -not $IsWindows) {
        throw 'BootTime is a Windows tool and cannot be installed on this operating system.'
    }

    # Ensure TLS 1.2 for Windows PowerShell 5.1.
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    } catch {
        # Older/newer runtimes may manage TLS defaults automatically.
    }

    $repo = 'uGoSPA/BootTime'
    $resolvedVersion = if (-not [string]::IsNullOrWhiteSpace($Version)) {
        $Version.Trim()
    } elseif (-not [string]::IsNullOrWhiteSpace($env:BOOTTIME_VERSION)) {
        $env:BOOTTIME_VERSION.Trim()
    } else {
        ''
    }

    # Full desktop installer is the default mode; -Full / BOOTTIME_INSTALL_FULL remain accepted aliases.
    $explicitFull = $Full.IsPresent -or (Test-TruthyEnvValue -Value $env:BOOTTIME_INSTALL_FULL)
    $requestCliOnly = $CliOnly.IsPresent -or (Test-TruthyEnvValue -Value $env:BOOTTIME_CLI_ONLY)
    $installFull = if ($requestCliOnly -and -not $explicitFull) { $false } else { $true }

    $arch = Get-BootTimeArch
    $headers = @{
        'User-Agent' = 'BootTime-Installer'
        'Accept'     = 'application/vnd.github+json'
    }

    $release = $null
    if ($resolvedVersion) {
        $candidateTags = @($resolvedVersion)
        if (-not $resolvedVersion.StartsWith('v')) {
            $candidateTags += "v$resolvedVersion"
        }
        foreach ($tag in $candidateTags) {
            $apiUrl = "https://api.github.com/repos/$repo/releases/tags/$tag"
            try {
                $release = Invoke-RestMethod -Uri $apiUrl -Headers $headers
                break
            } catch {
                $release = $null
            }
        }
        if (-not $release) {
            throw "Could not find GitHub release for version '$resolvedVersion' in $repo."
        }
    } else {
        $apiUrl = "https://api.github.com/repos/$repo/releases/latest"
        $release = Invoke-RestMethod -Uri $apiUrl -Headers $headers
    }

    $tagName = [string]$release.tag_name
    if ([string]::IsNullOrWhiteSpace($tagName)) {
        throw "GitHub release metadata for $repo did not include a tag_name."
    }
    $ver = $tagName -replace '^v', ''

    $assetName = if ($installFull) {
        "BootTime_${ver}_${arch}-setup.exe"
    } else {
        "BootTime_${ver}_${arch}-cli.zip"
    }

    $targetAsset = @($release.assets | Where-Object { $_.name -eq $assetName }) | Select-Object -First 1
    $sumsAsset = @($release.assets | Where-Object { $_.name -eq 'SHA256SUMS.txt' }) | Select-Object -First 1

    if (-not $sumsAsset) {
        throw "Fail-closed: release '$tagName' is missing SHA256SUMS.txt; refusing to install unverified binary."
    }
    if (-not $targetAsset) {
        $available = @($release.assets | ForEach-Object { $_.name }) -join ', '
        throw "Release '$tagName' does not contain '$assetName'. Available assets: $available"
    }

    $tempDir = Join-Path ([System.IO.Path]::GetTempPath()) ('boottime-install-' + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Force -Path $tempDir | Out-Null

    try {
        $sumsPath = Join-Path $tempDir 'SHA256SUMS.txt'
        $assetPath = Join-Path $tempDir $assetName

        Write-Host "Downloading BootTime $tagName ($arch)..."
        Invoke-WebRequest -Uri $sumsAsset.browser_download_url -OutFile $sumsPath -Headers @{ 'User-Agent' = 'BootTime-Installer' } -UseBasicParsing
        Invoke-WebRequest -Uri $targetAsset.browser_download_url -OutFile $assetPath -Headers @{ 'User-Agent' = 'BootTime-Installer' } -UseBasicParsing

        Write-Host "Verifying SHA-256 checksum for $assetName..."
        $expectedHash = Get-ExpectedSha256 -SumsPath $sumsPath -AssetName $assetName
        $actualHash = Get-FileSha256Hex -LiteralPath $assetPath
        if ($actualHash -ne $expectedHash) {
            throw "Fail-closed: SHA-256 mismatch for '$assetName'. Expected: $expectedHash, Actual: $actualHash"
        }
        Write-Host "SHA-256 verified ($actualHash)."

        if ($installFull) {
            $existingUninst = if (-not [string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) {
                Join-Path $env:LOCALAPPDATA 'BootTime\uninstall.exe'
            } else {
                $null
            }
            $isUpgrade = ($existingUninst -and (Test-Path -LiteralPath $existingUninst)) -or (Test-Path -LiteralPath 'HKCU:\Software\uGoSPA\BootTime')
            if ($isUpgrade) {
                Write-Host "Upgrading existing BootTime installation in place ($assetName)..."
                $proc = Start-Process -FilePath $assetPath -ArgumentList @('/P', '/UPDATE') -Wait -PassThru
            } else {
                Write-Host "Launching BootTime setup installer ($assetName)..."
                $proc = Start-Process -FilePath $assetPath -Wait -PassThru
            }
            if ($proc.ExitCode -ne 0) {
                throw "Installer exited with code $($proc.ExitCode)."
            }
            Write-Host "BootTime $tagName installer finished."
        } else {
            if ([string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) {
                throw 'LOCALAPPDATA environment variable is not set.'
            }

            $installDir = Join-Path $env:LOCALAPPDATA 'BootTime\bin'
            $extractDir = Join-Path $tempDir 'extracted'
            New-Item -ItemType Directory -Force -Path $installDir | Out-Null
            if (Test-Path -LiteralPath $extractDir) {
                Remove-Item -LiteralPath $extractDir -Recurse -Force
            }

            Add-Type -AssemblyName System.IO.Compression.FileSystem
            [System.IO.Compression.ZipFile]::ExtractToDirectory($assetPath, $extractDir)

            $extractedExe = Get-ChildItem -LiteralPath $extractDir -Recurse -Filter 'boottime.exe' | Select-Object -First 1
            if (-not $extractedExe) {
                throw "Downloaded archive '$assetName' did not contain boottime.exe."
            }

            $targetExe = Join-Path $installDir 'boottime.exe'
            Stop-BootTimeAtPath -ExePath $targetExe
            Copy-Item -LiteralPath $extractedExe.FullName -Destination $targetExe -Force

            # Copy companion docs/skill if present in archive root.
            $extractedRoot = $extractedExe.Directory.FullName
            foreach ($docName in @('README.md', 'LICENSE')) {
                $docSrc = Join-Path $extractedRoot $docName
                if (Test-Path -LiteralPath $docSrc) {
                    Copy-Item -LiteralPath $docSrc -Destination (Join-Path $installDir $docName) -Force
                }
            }
            $skillSrc = Join-Path $extractedRoot 'skills'
            if (Test-Path -LiteralPath $skillSrc) {
                $skillDst = Join-Path $installDir 'skills'
                if (Test-Path -LiteralPath $skillDst) {
                    Remove-Item -LiteralPath $skillDst -Recurse -Force
                }
                Copy-Item -LiteralPath $skillSrc -Destination $skillDst -Recurse -Force
            }

            Add-UserPathEntry -Directory $installDir

            Write-Host ''
            Write-Host "Installed BootTime $tagName CLI to: $targetExe"
            Write-Host 'Next steps:'
            Write-Host '  boottime --version      Verify installation (restart terminal if not found)'
            Write-Host '  boottime setup-acl      Optional: grant read-only Event Log access for non-elevated reads'
            Write-Host '  boottime --mcp          Run read-only stdio MCP server for AI agents'
            Write-Host '  Run install.ps1 without -CliOnly to install the full desktop GUI.'
        }
    } finally {
        if (Test-Path -LiteralPath $tempDir) {
            Remove-Item -LiteralPath $tempDir -Recurse -Force -ErrorAction SilentlyContinue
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
