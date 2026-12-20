#Requires -Version 7.0
<#
.SYNOPSIS
Checks, tests and installs the BootTime module.

.DESCRIPTION
Tasks (run in the order given):

  Bootstrap  Install the build dependencies (Pester 6, PSScriptAnalyzer) for the current user.
  Analyze    Lint src, tests and this script with PSScriptAnalyzer, and validate the module manifest.
  Test       Run the unit and scenario tests with code coverage. Reports are written to out\.
  Check      Analyze, then Test. This is the default.
  Install    Copy the module into the current user's PowerShell module folder.
  Update     Upgrade the installed module to the version in src, then remove the older installed versions.
  Uninstall  Remove the installed module (all versions).
  Clean      Delete out\.

Run it in a fresh session so no other Pester version is loaded:  pwsh -NoProfile -File ./build.ps1

.PARAMETER Task
The tasks to run. Default: Check.

.PARAMETER Output
Pester output detail for the Test task: None, Normal, Detailed or Diagnostic. Default: Normal.

.EXAMPLE
./build.ps1

Lint and test.

.EXAMPLE
./build.ps1 Test -Output Detailed

Run the tests and list every test.

.EXAMPLE
./build.ps1 Check, Install

Lint and test, then install the module for the current user.

.EXAMPLE
./build.ps1 Check, Update

Lint and test, then upgrade the installed module to this version.
#>
[CmdletBinding()]
param(
    [Parameter(Position = 0)]
    [ValidateSet('Bootstrap', 'Analyze', 'Test', 'Check', 'Install', 'Update', 'Uninstall', 'Clean')]
    [string[]]$Task = @('Check'),

    [ValidateSet('None', 'Normal', 'Detailed', 'Diagnostic')]
    [string]$Output = 'Normal'
)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'

$root = $PSScriptRoot
$moduleName = 'BootTime'
$moduleDir = Join-Path $root "src\$moduleName"
$manifestPath = Join-Path $moduleDir "$moduleName.psd1"
$settingsPath = Join-Path $root 'PSScriptAnalyzerSettings.psd1'
$outDir = Join-Path $root 'out'
# The only code the tests do not run is the thin wrappers that read the real system; they are mocked everywhere.
$coverageTarget = 95
$requirements = @(
    @{ Name = 'Pester'; MinimumVersion = '6.0.0' }
    @{ Name = 'PSScriptAnalyzer'; MinimumVersion = '1.21.0' }
)

function Write-Step {
    param([string]$Message)
    Write-Host "==> $Message" -ForegroundColor Cyan
}

function Import-BuildDependency {
    # Imports the newest installed version of a build dependency, or explains how to get it.
    param([string]$Name, [version]$MinimumVersion)

    $loaded = Get-Module -Name $Name | Where-Object { $_.Version -lt $MinimumVersion }
    if ($loaded) {
        throw "$Name $($loaded[0].Version) is already loaded in this session, but $MinimumVersion or newer is needed. Run the build in a new session: pwsh -NoProfile -File ./build.ps1"
    }
    $available = Get-Module -Name $Name -ListAvailable | Where-Object { $_.Version -ge $MinimumVersion } |
        Sort-Object -Property Version -Descending | Select-Object -First 1
    if (-not $available) {
        throw "$Name $MinimumVersion or newer is not installed. Run: ./build.ps1 Bootstrap"
    }
    Import-Module -Name $available.Path -Force -Global
}

function Get-UserModulePath {
    # The current user's module folder from PSModulePath (it follows a redirected Documents folder).
    $documents = [Environment]::GetFolderPath('MyDocuments')
    $fromPath = $env:PSModulePath -split [IO.Path]::PathSeparator |
        Where-Object { $_ -and $_.StartsWith($documents, [StringComparison]::OrdinalIgnoreCase) } | Select-Object -First 1
    if ($fromPath) { return $fromPath }
    Join-Path $documents 'PowerShell\Modules'
}

function Invoke-Bootstrap {
    Write-Step 'Installing build dependencies for the current user'
    foreach ($req in $requirements) {
        $have = Get-Module -Name $req.Name -ListAvailable | Where-Object { $_.Version -ge [version]$req.MinimumVersion }
        if ($have) {
            Write-Host "    $($req.Name) $(($have | Sort-Object Version -Descending)[0].Version) is installed."
            continue
        }
        if (Get-Command -Name Install-PSResource -ErrorAction SilentlyContinue) {
            Install-PSResource -Name $req.Name -Version "[$($req.MinimumVersion),)" -Scope CurrentUser -TrustRepository
        }
        else {
            # -SkipPublisherCheck: Windows ships an old Pester signed by a different publisher.
            Install-Module -Name $req.Name -MinimumVersion $req.MinimumVersion -Scope CurrentUser -Force -SkipPublisherCheck
        }
        Write-Host "    Installed $($req.Name)."
    }
}

function Invoke-Analyze {
    Write-Step 'Validating the module manifest'
    $manifest = Test-ModuleManifest -Path $manifestPath
    $public = @(Get-ChildItem -Path (Join-Path $moduleDir 'Public') -Filter *.ps1 | ForEach-Object BaseName | Sort-Object)
    $exported = @($manifest.ExportedFunctions.Keys | Sort-Object)
    if (Compare-Object -ReferenceObject $public -DifferenceObject $exported) {
        throw "FunctionsToExport ($($exported -join ', ')) does not match the files in Public ($($public -join ', '))."
    }
    Write-Host "    $moduleName $($manifest.Version), exports $($exported -join ', ')."

    Write-Step 'Running PSScriptAnalyzer'
    Import-BuildDependency -Name PSScriptAnalyzer -MinimumVersion ($requirements | Where-Object Name -EQ 'PSScriptAnalyzer').MinimumVersion
    $findings = @(
        Invoke-ScriptAnalyzer -Path (Join-Path $root 'src') -Recurse -Settings $settingsPath
        Invoke-ScriptAnalyzer -Path (Join-Path $root 'tests') -Recurse -Settings $settingsPath
        Invoke-ScriptAnalyzer -Path $PSCommandPath -Settings $settingsPath
    )
    if ($findings.Count -gt 0) {
        $findings | Sort-Object ScriptPath, Line |
            Format-Table -Property Severity, RuleName, @{ Name = 'File'; Expression = { [IO.Path]::GetRelativePath($root, $_.ScriptPath) } }, Line, Message -AutoSize -Wrap |
            Out-String -Width 200 | Write-Host
        throw "PSScriptAnalyzer reported $($findings.Count) finding(s)."
    }
    Write-Host '    No findings.'
}

function Invoke-Test {
    param([string]$Verbosity)

    Write-Step 'Running the tests'
    Import-BuildDependency -Name Pester -MinimumVersion ($requirements | Where-Object Name -EQ 'Pester').MinimumVersion
    $null = New-Item -Path $outDir -ItemType Directory -Force

    $config = New-PesterConfiguration
    $config.Run.Path = Join-Path $root 'tests'
    $config.Run.PassThru = $true
    $config.Output.Verbosity = $Verbosity
    $config.TestResult.Enabled = $true
    $config.TestResult.OutputFormat = 'NUnitXml'
    $config.TestResult.OutputPath = Join-Path $outDir 'testResults.xml'
    $config.CodeCoverage.Enabled = $true
    $config.CodeCoverage.Path = @(Get-ChildItem -Path $moduleDir -Recurse -Include *.ps1, *.psm1 | ForEach-Object FullName)
    $config.CodeCoverage.OutputFormat = 'JaCoCo'
    $config.CodeCoverage.OutputPath = Join-Path $outDir 'coverage.xml'
    $config.CodeCoverage.CoveragePercentTarget = $coverageTarget

    # The tests import the module from src; put back whatever copy this session had loaded before.
    $previous = Get-Module -Name $moduleName | Select-Object -First 1
    try {
        $result = Invoke-Pester -Configuration $config
    }
    finally {
        Remove-Module -Name $moduleName -Force -ErrorAction SilentlyContinue
        if ($previous) {
            $previousManifest = Join-Path $previous.ModuleBase "$moduleName.psd1"
            Import-Module -Name $(if (Test-Path -Path $previousManifest) { $previousManifest } else { $previous.Path }) -Global -Force
        }
    }

    if ($result.CodeCoverage) {
        Write-Host ('    Code coverage: {0:N1}% ({1} of {2} commands)' -f $result.CodeCoverage.CoveragePercent,
            $result.CodeCoverage.CommandsExecutedCount, $result.CodeCoverage.CommandsAnalyzedCount)
    }
    if ($result.Result -ne 'Passed') {
        throw "Tests did not pass: $($result.FailedCount) failed, $($result.FailedBlocksCount) block(s) and $($result.FailedContainersCount) file(s) failed."
    }
    if ($result.CodeCoverage -and $result.CodeCoverage.CoveragePercent -lt $coverageTarget) {
        throw "Code coverage $('{0:N1}' -f $result.CodeCoverage.CoveragePercent)% is below the $coverageTarget% target."
    }
}

function Copy-BuildModule {
    # Replaces the folder at Target with a fresh copy of src\BootTime.
    param([string]$Target)

    if (Test-Path -Path $Target) { Remove-Item -Path $Target -Recurse -Force }
    $null = New-Item -Path $Target -ItemType Directory -Force
    Copy-Item -Path (Join-Path $moduleDir '*') -Destination $Target -Recurse
}

function Get-InstalledModuleVersion {
    # The versions installed under ModuleRoot: one subfolder per version that holds the manifest.
    param([string]$ModuleRoot)

    if (-not (Test-Path -Path $ModuleRoot -PathType Container)) { return }
    foreach ($folder in Get-ChildItem -Path $ModuleRoot -Directory) {
        $version = $null
        if ([version]::TryParse($folder.Name, [ref]$version) -and (Test-Path -Path (Join-Path $folder.FullName "$moduleName.psd1"))) {
            [pscustomobject]@{ Version = $version; Path = $folder.FullName }
        }
    }
}

function Invoke-Install {
    $version = (Import-PowerShellDataFile -Path $manifestPath).ModuleVersion
    $target = Join-Path (Get-UserModulePath) "$moduleName\$version"
    Write-Step "Installing $moduleName $version to $target"
    Copy-BuildModule -Target $target
    Write-Host "    Installed. In a new PowerShell 7 window, run boottime; the module loads automatically."
    Write-Host '    If your profile imports the module from src, remove that line, or both copies will compete.' -ForegroundColor Yellow
}

function Invoke-Update {
    $version = [version](Import-PowerShellDataFile -Path $manifestPath).ModuleVersion
    $moduleRoot = Join-Path (Get-UserModulePath) $moduleName
    Write-Step "Updating $moduleName in $moduleRoot to $version"

    $installed = @(Get-InstalledModuleVersion -ModuleRoot $moduleRoot | Sort-Object -Property Version)
    if ($installed.Count -eq 0) {
        Write-Host '    Not installed, so there is nothing to update. Run: ./build.ps1 Install' -ForegroundColor Yellow
        return
    }
    $newer = @($installed | Where-Object { $_.Version -gt $version })
    if ($newer.Count -gt 0) {
        throw "The installed version $($newer.Version -join ', ') is newer than the source ($version). To go back to $version, run: ./build.ps1 Uninstall, Install"
    }
    $older = @($installed | Where-Object { $_.Version -lt $version })
    if ($older.Count -eq 0) {
        Write-Host "    $version is already installed. To reinstall it, run: ./build.ps1 Install"
        return
    }

    # Copy the new version first, so a failure leaves the old one in place.
    Copy-BuildModule -Target (Join-Path $moduleRoot $version)
    Write-Host "    Installed $version."
    foreach ($old in $older) {
        Get-Module -Name $moduleName |
            Where-Object { $_.ModuleBase.TrimEnd('\').Equals($old.Path.TrimEnd('\'), [StringComparison]::OrdinalIgnoreCase) } |
            Remove-Module -Force
        Remove-Item -Path $old.Path -Recurse -Force
        Write-Host "    Removed $($old.Version)."
    }
    Write-Host "    Updated $($older.Version -join ', ') to $version. Open a new PowerShell 7 window to use it."
}

function Invoke-Uninstall {
    $target = Join-Path (Get-UserModulePath) $moduleName
    Write-Step "Removing $target"
    Get-Module -Name $moduleName | Where-Object { $_.ModuleBase.StartsWith($target, [StringComparison]::OrdinalIgnoreCase) } |
        Remove-Module -Force
    if (Test-Path -Path $target) {
        Remove-Item -Path $target -Recurse -Force
        Write-Host '    Removed.'
    }
    else {
        Write-Host '    Not installed.'
    }
}

function Invoke-Clean {
    Write-Step "Removing $outDir"
    if (Test-Path -Path $outDir) { Remove-Item -Path $outDir -Recurse -Force }
}

foreach ($name in $Task) {
    switch ($name) {
        'Bootstrap' { Invoke-Bootstrap }
        'Analyze' { Invoke-Analyze }
        'Test' { Invoke-Test -Verbosity $Output }
        'Check' { Invoke-Analyze; Invoke-Test -Verbosity $Output }
        'Install' { Invoke-Install }
        'Update' { Invoke-Update }
        'Uninstall' { Invoke-Uninstall }
        'Clean' { Invoke-Clean }
    }
}
Write-Host 'Build succeeded.' -ForegroundColor Green
