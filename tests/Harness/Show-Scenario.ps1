<#
.SYNOPSIS
Runs Get-BootTime against a fake event log scenario and prints its real, colored console output.

.DESCRIPTION
For trying out changes and reviewing output by eye, without touching the real event logs. The module is
imported from src, and the commands that read the system (Get-WinEvent, the boot time, the firmware time
and the current user SID) are replaced inside the module with fakes that answer from the scenario's world.
The module is unloaded again afterwards; a BootTime module that was loaded before is re-imported.

The scenarios are defined in tests\Fixtures\Scenarios.ps1 and shared with the Pester scenario tests.

.PARAMETER Name
The scenario to run. Omit it (or use -List) to list the scenarios.

.PARAMETER Culture
The UI culture to render with, for example en-US or zh-CN. Default: the current UI culture.

.PARAMETER Arguments
Parameters for Get-BootTime that replace the scenario's own, for example @{ Count = 2; Average = 5 }.

.PARAMETER List
List the scenarios with their descriptions.

.EXAMPLE
./tests/Harness/Show-Scenario.ps1 -List

.EXAMPLE
./tests/Harness/Show-Scenario.ps1 typical -Culture zh-CN

.EXAMPLE
./tests/Harness/Show-Scenario.ps1 history -Arguments @{ Average = 3 }
#>
[CmdletBinding(DefaultParameterSetName = 'Run')]
param(
    [Parameter(ParameterSetName = 'Run', Position = 0)]
    [string]$Name,

    [Parameter(ParameterSetName = 'Run')]
    [string]$Culture = [System.Globalization.CultureInfo]::CurrentUICulture.Name,

    [Parameter(ParameterSetName = 'Run')]
    [hashtable]$Arguments,

    [Parameter(ParameterSetName = 'List')]
    [switch]$List
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
. (Join-Path $root 'tests\Fixtures\FakeEventLog.ps1')
. (Join-Path $root 'tests\Fixtures\Scenarios.ps1')

if ($List -or -not $Name) {
    Get-BtScenario | Format-Table -Property Name, Description -Wrap
    return
}

$scenario = Get-BtScenario -Name $Name
$World = $scenario.World
$splat = if ($PSBoundParameters.ContainsKey('Arguments')) { $Arguments } else { $scenario.Arguments }

# Commands are looked up in the module's scope first, so these functions take the place of the real ones.
# The script blocks belong to this script, so they see $World and the fixture functions while it runs.
$fakes = @{
    'Get-WinEvent'         = {
        [CmdletBinding()]
        param([hashtable[]]$FilterHashtable, [string[]]$LogName, [switch]$Oldest, [long]$MaxEvents)
        Invoke-FakeWinEvent -World $World @PSBoundParameters
    }
    'Get-BtLastBootTime'   = { $World.LastBoot }
    'Get-BtFirmwareTime'   = { $World.FirmwareMs }
    'Get-BtCurrentUserSid' = { $World.UserSid }
}

$previous = Get-Module -Name BootTime | Select-Object -First 1
$savedCulture = [System.Globalization.CultureInfo]::CurrentUICulture
try {
    $module = Import-Module (Join-Path $root 'src\BootTime\BootTime.psd1') -Force -PassThru
    & $module { param($Functions) foreach ($key in $Functions.Keys) { Set-Item -Path "function:script:$key" -Value $Functions[$key] } } $fakes

    $display = ($splat.GetEnumerator() | ForEach-Object { if ($_.Value -is [bool]) { "-$($_.Key)" } else { "-$($_.Key) $($_.Value)" } }) -join ' '
    Write-Host "== $($scenario.Name) [$Culture]: Get-BootTime $display" -ForegroundColor Magenta
    Write-Host "   $($scenario.Description)" -ForegroundColor DarkGray
    Write-Host ''

    [System.Globalization.CultureInfo]::CurrentUICulture = [System.Globalization.CultureInfo]::GetCultureInfo($Culture)
    Get-BootTime @splat
}
finally {
    [System.Globalization.CultureInfo]::CurrentUICulture = $savedCulture
    Remove-Module -Name BootTime -Force -ErrorAction SilentlyContinue
    if ($previous) {
        $manifest = Join-Path $previous.ModuleBase 'BootTime.psd1'
        Import-Module $(if (Test-Path $manifest) { $manifest } else { $previous.Path }) -Global -Force
    }
}
