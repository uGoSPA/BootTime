# Shared setup for the Pester tests. Dot-source it from a BeforeAll block:
#     BeforeAll { . (Join-Path $PSScriptRoot '..\TestHelpers.ps1') }
# It imports the module from src (not an installed copy) and loads the fake event log fixtures.

Import-Module (Join-Path (Split-Path -Parent $PSScriptRoot) 'src\BootTime\BootTime.psd1') -Force
. (Join-Path $PSScriptRoot 'Fixtures\FakeEventLog.ps1')
. (Join-Path $PSScriptRoot 'Fixtures\Scenarios.ps1')

function Get-BtTestText {
    <#
    .SYNOPSIS
    The resource table of one language, for building expected output in a language-neutral way.
    #>
    [CmdletBinding()]
    [OutputType([hashtable])]
    param(
        [Parameter(Mandatory)]
        [ValidateSet('en-US', 'zh-CN')]
        [string]$Culture
    )

    Import-PowerShellDataFile -Path (Join-Path (Split-Path -Parent $PSScriptRoot) "src\BootTime\$Culture\BootTime.Resources.psd1")
}

function Invoke-BtPrivate {
    <#
    .SYNOPSIS
    Calls one of the module's private functions with the given parameters.
    #>
    [CmdletBinding()]
    param(
        [Parameter(Mandatory, Position = 0)]
        [string]$Name,

        [Parameter(Position = 1)]
        [hashtable]$Parameters = @{}
    )

    InModuleScope -ModuleName BootTime -Parameters @{ CommandName = $Name; Splat = $Parameters } -ScriptBlock {
        param($CommandName, $Splat)
        & $CommandName @Splat
    }
}

function ConvertTo-BtCapture {
    <#
    .SYNOPSIS
    Sorts everything a command wrote (all streams merged) into host text, warnings and other output.
    .OUTPUTS
    Lines (host messages), Text (the lines joined with LF), Warnings (messages) and Stray (anything else).
    #>
    [CmdletBinding()]
    [OutputType([pscustomobject])]
    param(
        [AllowEmptyCollection()]
        [object[]]$Record = @()
    )

    $lines = [System.Collections.Generic.List[string]]::new()
    $warnings = [System.Collections.Generic.List[string]]::new()
    $stray = [System.Collections.Generic.List[object]]::new()
    foreach ($item in $Record) {
        if ($item -is [System.Management.Automation.InformationRecord]) { $lines.Add([string]$item.MessageData) }
        elseif ($item -is [System.Management.Automation.WarningRecord]) { $warnings.Add($item.Message) }
        else { $stray.Add($item) }
    }
    [pscustomobject]@{
        Lines    = $lines
        Text     = ($lines -join "`n") -replace "`r`n", "`n"
        Warnings = $warnings
        Stray    = $stray
    }
}

function Invoke-BtScenario {
    <#
    .SYNOPSIS
    Runs Get-BootTime against a scenario's fake world in the given UI culture and captures what it wrote.
    .DESCRIPTION
    Must be called inside an It block: it mocks the commands that read the system for that test.
    The mock bodies run while this function is still on the call stack, so they see its $Scenario.
    #>
    [CmdletBinding()]
    [OutputType([pscustomobject])]
    param(
        [Parameter(Mandatory)]
        [object]$Scenario,

        [Parameter(Mandatory)]
        [string]$Culture,

        [hashtable]$Arguments
    )

    $splat = if ($PSBoundParameters.ContainsKey('Arguments')) { $Arguments } else { $Scenario.Arguments }
    Mock -ModuleName BootTime -CommandName Get-WinEvent -MockWith { Invoke-FakeWinEvent -World $Scenario.World @PesterBoundParameters }
    Mock -ModuleName BootTime -CommandName Get-BtLastBootTime -MockWith { $Scenario.World.LastBoot }
    Mock -ModuleName BootTime -CommandName Get-BtFirmwareTime -MockWith { $Scenario.World.FirmwareMs }
    Mock -ModuleName BootTime -CommandName Get-BtCurrentUserSid -MockWith { $Scenario.World.UserSid }

    $saved = [System.Globalization.CultureInfo]::CurrentUICulture
    try {
        [System.Globalization.CultureInfo]::CurrentUICulture = [System.Globalization.CultureInfo]::GetCultureInfo($Culture)
        $record = @(Get-BootTime @splat *>&1)
    }
    finally {
        [System.Globalization.CultureInfo]::CurrentUICulture = $saved
    }
    ConvertTo-BtCapture -Record $record
}

function Get-BtSection {
    <#
    .SYNOPSIS
    The part of a text from the first occurrence of From up to the next occurrence of To (or the end).
    #>
    [CmdletBinding()]
    [OutputType([string])]
    param(
        [Parameter(Mandatory)]
        [string]$Text,

        [Parameter(Mandatory)]
        [string]$From,

        [string]$To
    )

    $begin = $Text.IndexOf($From, [System.StringComparison]::Ordinal)
    if ($begin -lt 0) { throw "Section start '$From' not found." }
    $end = if ($To) { $Text.IndexOf($To, $begin + $From.Length, [System.StringComparison]::Ordinal) } else { -1 }
    if ($end -lt 0) { $end = $Text.Length }
    $Text.Substring($begin, $end - $begin)
}

function Get-BtRowPattern {
    <#
    .SYNOPSIS
    A regex that matches one table row made of the given cells (in order, separated by spaces).
    #>
    [CmdletBinding()]
    [OutputType([string])]
    param(
        [Parameter(Mandatory)]
        [string[]]$Cell
    )

    '(?m)^' + (($Cell | ForEach-Object { [regex]::Escape($_) }) -join '\s+') + '\s*$'
}

function Format-BtNumber {
    <#
    .SYNOPSIS
    Formats seconds the way BootTime prints them (one decimal, current culture).
    #>
    [CmdletBinding()]
    [OutputType([string])]
    param(
        [Parameter(Mandatory, Position = 0)]
        [double]$Value
    )

    '{0:N1}' -f $Value
}
