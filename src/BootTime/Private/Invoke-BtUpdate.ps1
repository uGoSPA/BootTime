function Invoke-BtUpdate {
    <#
    .SYNOPSIS
    Upgrades an installed BootTime to the latest GitHub release and removes the older installed versions.
    .DESCRIPTION
    Only an installed copy (<module folder>\BootTime\<version>) is updated; a copy loaded from anywhere else,
    such as a git working copy, is left alone. The new version is installed beside the running one before the
    older versions are removed, so a failed download or a bad package leaves the current version in place.
    .OUTPUTS
    The path of the new version's manifest when it was installed; nothing otherwise.
    #>
    [CmdletBinding()]
    [OutputType([string])]
    param(
        [Parameter(Mandatory)]
        [hashtable]$Text,

        [Parameter(Mandatory)]
        [version]$CurrentVersion,

        # The folder the running module was loaded from.
        [Parameter(Mandatory)]
        [string]$ModuleBase,

        # owner/name of the GitHub repository that publishes the releases.
        [Parameter(Mandatory)]
        [string]$Repository
    )

    $base = $ModuleBase.TrimEnd('\', '/')
    $moduleRoot = Split-Path -Path $base -Parent
    $folderVersion = $null
    $isInstalled = [version]::TryParse((Split-Path -Path $base -Leaf), [ref]$folderVersion) -and
    $folderVersion -eq $CurrentVersion -and (Split-Path -Path $moduleRoot -Leaf) -eq 'BootTime'
    if (-not $isInstalled) {
        Write-Host ($Text.UpdNotInstalled -f $base) -ForegroundColor Yellow
        return
    }

    Write-Host ($Text.UpdChecking -f $Repository)
    try {
        $latest = Get-BtLatestRelease -Repository $Repository
    }
    catch {
        Write-Warning ($Text.UpdCheckFailed -f $_.Exception.Message)
        return
    }
    if (-not $latest.Version) {
        Write-Warning ($Text.UpdBadTag -f $latest.Tag)
        return
    }
    if ($latest.Version -le $CurrentVersion) {
        Write-Host ($Text.UpdUpToDate -f $CurrentVersion, $latest.Version)
        return
    }

    Write-Host ($Text.UpdDownloading -f $latest.Version)
    $target = Join-Path -Path $moduleRoot -ChildPath $latest.Version.ToString()
    $work = Join-Path -Path ([IO.Path]::GetTempPath()) -ChildPath "BootTime-update-$([guid]::NewGuid().ToString('N'))"
    $copying = $false
    try {
        $null = New-Item -Path $work -ItemType Directory -Force
        $archive = Join-Path -Path $work -ChildPath 'release.zip'
        $expanded = Join-Path -Path $work -ChildPath 'release'
        Invoke-WebRequest -Uri $latest.ArchiveUrl -OutFile $archive -ErrorAction Stop
        Expand-Archive -Path $archive -DestinationPath $expanded -ErrorAction Stop

        # The source archive holds the whole repository in one top folder; the module is its src\BootTime.
        $source = @(Get-ChildItem -Path $expanded -Filter 'BootTime.psd1' -Recurse -File |
                Where-Object { $_.Directory.Name -eq 'BootTime' -and $_.Directory.Parent.Name -eq 'src' })
        if ($source.Count -ne 1 -or
            [string](Import-PowerShellDataFile -Path $source[0].FullName).ModuleVersion -ne $latest.Version.ToString()) {
            throw ($Text.UpdBadPackage -f $latest.Tag, $latest.Version)
        }

        if (Test-Path -Path $target) { Remove-Item -Path $target -Recurse -Force -ErrorAction Stop }
        $copying = $true
        Copy-Item -Path $source[0].Directory.FullName -Destination $target -Recurse -ErrorAction Stop
    }
    catch {
        if ($copying -and (Test-Path -Path $target)) { Remove-Item -Path $target -Recurse -Force -ErrorAction SilentlyContinue }
        Write-Warning ($Text.UpdFailed -f $_.Exception.Message, $CurrentVersion)
        return
    }
    finally {
        Remove-Item -Path $work -Recurse -Force -ErrorAction SilentlyContinue
    }

    foreach ($folder in @(Get-ChildItem -Path $moduleRoot -Directory)) {
        $old = $null
        if ([version]::TryParse($folder.Name, [ref]$old) -and $old -lt $latest.Version) {
            try {
                Remove-Item -Path $folder.FullName -Recurse -Force -ErrorAction Stop
            }
            catch {
                Write-Warning ($Text.UpdOldLeft -f $folder.FullName, $_.Exception.Message)
            }
        }
    }
    Write-Host ($Text.UpdDone -f $CurrentVersion, $latest.Version) -ForegroundColor Green
    Join-Path -Path $target -ChildPath 'BootTime.psd1'
}
