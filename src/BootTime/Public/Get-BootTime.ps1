function Get-BootTime {
    <#
    .SYNOPSIS
    Shows how long Windows took to boot, read from the built-in Windows event logs.

    .DESCRIPTION
    Prints a table with, for each boot: the boot start, the time until the desktop appeared, the time after
    the desktop until the system settled, the total, and the number of logon startup apps counted by Windows.
    The current boot start and the last BIOS/UEFI time are shown above the table.

    With -Verbose, each listed boot also gets its startup items, split at the moment the desktop appeared:
    commands launched from the logon Run registry keys (for the boot logon of the current account only) and
    the items Windows reported as slowing the boot. When the logs cannot establish the commands, the reason is
    shown instead of a "none" verdict.

    Output is written to the host and is localized: Chinese for zh-* UI cultures, English otherwise.

    Data sources:
      Microsoft-Windows-Diagnostics-Performance/Operational  event 100 (timings), 101-110 (slowdowns)
      Microsoft-Windows-Shell-Core/Operational               event 62170 (logon anchor), 9705-9708 (Run keys)

    .PARAMETER Count
    How many of the most recent boots to list (1-1000). Default: 1. Alias: -c.

    .PARAMETER Average
    Also show the average of the most recent N boots (1-1000). Without -Count only the average row is shown.
    Alias: -a.

    .PARAMETER Help
    Show a short localized usage summary, with the module version and the project link, and exit. Alias: -h.

    .PARAMETER Version
    Show the module version and exit. -Help takes precedence.

    .PARAMETER Update
    Upgrade an installed BootTime to the latest release on GitHub: download it, install it beside the running
    version, remove the older installed versions and switch the current session to the new version. A copy
    loaded from anywhere other than <module folder>\BootTime\<version> (such as a git working copy) is left
    alone. Cannot be combined with -Count, -Average or -v; -Help and -Version take precedence.

    .PARAMETER V
    Short form of -Verbose: also list the startup items. Declared so that -v keeps meaning -Verbose instead of
    being taken as an abbreviation of -Version.

    .EXAMPLE
    boottime

    The most recent boot.

    .EXAMPLE
    boottime -c 5 -a 10

    The last 5 boots, plus the average of the last 10.

    .EXAMPLE
    boottime -v

    The most recent boot with its startup items before and after the desktop appeared.

    .EXAMPLE
    boottime -Version

    The installed version of BootTime.

    .EXAMPLE
    boottime -Update

    Upgrade the installed BootTime to the latest release.

    .NOTES
    The Diagnostics-Performance record of a boot is written only after the boot finished and the system went
    idle; until then the command notes that the current boot is not recorded yet.
    #>
    [CmdletBinding(DefaultParameterSetName = 'Show')]
    [Alias('boottime')]
    param(
        [Parameter(ParameterSetName = 'Show', Position = 0)]
        [Alias('c')]
        [ValidateRange(1, 1000)]
        [int]$Count = 1,

        [Parameter(ParameterSetName = 'Show', Position = 1)]
        [Alias('a')]
        [ValidateRange(1, 1000)]
        [int]$Average,

        [Alias('h')]
        [switch]$Help,

        [switch]$Version,

        [Parameter(ParameterSetName = 'Update', Mandatory)]
        [switch]$Update,

        # Without an exact match PowerShell would resolve -v to -Version (it prefers declared parameters over
        # common ones such as -Verbose), so -v gets its own hidden switch.
        [Parameter(ParameterSetName = 'Show', DontShow)]
        [switch]$V
    )

    # -Verbose is the "show details" switch here; keep inner commands from printing their own VERBOSE lines.
    $detail = $V.IsPresent -or ($VerbosePreference -eq 'Continue')
    $VerbosePreference = 'SilentlyContinue'

    $t = Get-BtText
    $module = $MyInvocation.MyCommand.Module
    if ($Help) {
        Write-Host (($t.Help -join [Environment]::NewLine) -f $module.Version, $module.ProjectUri)
        return
    }
    if ($Version) {
        Write-Host ($t.VersionText -f $module.Version)
        return
    }
    if ($Update) {
        $manifest = Invoke-BtUpdate -Text $t -CurrentVersion $module.Version -ModuleBase $module.ModuleBase `
            -Repository $module.ProjectUri.AbsolutePath.Trim('/')
        if ($manifest) {
            # The running version's files are gone now, so move this session over to the new version.
            try {
                Import-Module -Name $manifest -Global -Force -ErrorAction Stop
                Remove-Module -ModuleInfo $module -Force -ErrorAction Stop
            }
            catch {
                Write-Warning ($t.UpdReloadFailed -f $_.Exception.Message)
            }
        }
        return
    }

    $showRows = $detail -or $PSBoundParameters.ContainsKey('Count') -or -not $PSBoundParameters.ContainsKey('Average')
    $needed = [math]::Max($Count, $Average)

    $perfLog = 'Microsoft-Windows-Diagnostics-Performance/Operational'
    try {
        $events = @(Get-WinEvent -FilterHashtable @{ LogName = $perfLog; Id = 100 } -MaxEvents $needed -ErrorAction Stop)
    }
    catch {
        if ($_.FullyQualifiedErrorId -like 'NoMatchingEventsFound*' -or $_.Exception.Message -match 'No events were found') {
            Write-Warning $t.NoEvents
        }
        else {
            Write-Warning ($t.ReadFailed -f $_.Exception.Message)
        }
        return
    }

    $lastBoot = Get-BtLastBootTime
    $firmwareMs = Get-BtFirmwareTime

    Write-Host ($t.LastBoot -f $lastBoot)
    if ($firmwareMs) { Write-Host ($t.Bios -f ($firmwareMs / 1000)) }
    $pending = $events.Count -gt 0 -and $lastBoot -gt $events[0].TimeCreated
    if ($pending) { Write-Host $t.Pending -ForegroundColor Yellow }

    $records = @($events | ForEach-Object { ConvertTo-BtBootRecord -EventRecord $_ })

    $rows = @()
    if ($showRows) {
        foreach ($r in @($records | Select-Object -First $Count)) {
            $rows += ConvertTo-BtSummaryRow -Text $t -Label $r.Start.ToString('yyyy-MM-dd HH:mm') -Main $r.Main -Post $r.Post -Total $r.Total -Apps $r.Apps
        }
    }
    if ($Average) {
        $sample = @($records | Select-Object -First $Average)
        if ($sample.Count -lt $Average) { Write-Host ($t.TooFew -f $sample.Count) -ForegroundColor Yellow }
        $mean = Get-BtAverage -Record $sample
        $rows += ConvertTo-BtSummaryRow -Text $t -Label ($t.AvgLabel -f $sample.Count) -Main $mean.Main -Post $mean.Post -Total $mean.Total -Apps $mean.Apps
    }
    Write-BtTable -Data $rows -TextColumn $t.ColStart -NumberColumn $t.ColMain, $t.ColPost, $t.ColTotal, $t.ColApps

    if (-not $detail) { return }

    $shown = @($records | Select-Object -First $Count)
    $oldest = $shown[-1].Start

    $kinds = $t.Kinds
    $slow = @(Get-WinEvent -FilterHashtable @{ LogName = $perfLog; Id = @($kinds.Keys); StartTime = $oldest } -ErrorAction SilentlyContinue |
            ForEach-Object { ConvertTo-BtSlowItem -EventRecord $_ -Kinds $kinds })

    $shellLog = 'Microsoft-Windows-Shell-Core/Operational'
    $me = Get-BtCurrentUserSid
    $shellOldest = $null
    $shellOk = $false
    $anchors = @()
    $runEvents = @()
    try {
        $shellOldest = (Get-WinEvent -LogName $shellLog -Oldest -MaxEvents 1 -ErrorAction Stop).TimeCreated
    }
    catch {
        $shellOldest = $null
    }
    if ($shellOldest) {
        $anchorRead = Read-BtShellLog -Filter @{ LogName = $shellLog; Id = 62170; Data = 'AllLogonTasks'; StartTime = $oldest }
        $runRead = Read-BtShellLog -Filter @{ LogName = $shellLog; Id = 9705, 9706, 9707, 9708; StartTime = $oldest }
        if ($anchorRead.Ok -and $runRead.Ok) {
            $shellOk = $true
            $anchors = @($anchorRead.Events | ForEach-Object { ConvertTo-BtShellEvent -EventRecord $_ } |
                    Where-Object { $_.Task -eq 'AllLogonTasks' } | Sort-Object Time, Rec)
            $runEvents = @($runRead.Events | ForEach-Object { ConvertTo-BtShellEvent -EventRecord $_ } | Sort-Object Time, Rec)
        }
    }

    for ($i = 0; $i -lt $shown.Count; $i++) {
        $r = $shown[$i]
        $next = [datetime]::MaxValue
        if ($i -gt 0) { $next = $shown[$i - 1].Start }
        elseif ($pending) { $next = $lastBoot }
        $desktop = $r.Start.AddSeconds($r.Main)

        Write-Host ''
        if ($r.StartKnown) { Write-Host ($t.VHeaderAt -f $r.Start, $desktop) -ForegroundColor Cyan }
        else { Write-Host ($t.VHeader -f $r.Start) -ForegroundColor Cyan }

        $res = Resolve-BtStartup -Record $r -NextBoot $next -Anchor $anchors -RunEvent $runEvents `
            -ShellReadable $shellOk -ShellOldest $shellOldest -UserSid $me
        $bootSlow = @($slow | Where-Object { $_.Boot -eq $r.StartRaw } | Sort-Object Delay -Descending)

        Write-Host $t.PreTitle -ForegroundColor Green
        Write-Host $t.RunTitle
        Write-BtRunSection -Part $res.Pre -Desktop $desktop -Text $t -ShellOldest $shellOldest
        Write-Host $t.SlowTitle
        Write-BtSlowSection -Item @($bootSlow | Where-Object { $_.Placed }) -Text $t

        Write-Host ''
        Write-Host $t.PostTitle -ForegroundColor Green
        if ($res.Post.State -eq 'Ok') { Write-Host ($t.RunTitleAt -f $res.Post.At) } else { Write-Host $t.RunTitle }
        Write-BtRunSection -Part $res.Post -Desktop $desktop -Text $t -ShellOldest $shellOldest -After

        Write-Host ''
        Write-Host $t.UnkTitle -ForegroundColor Green
        Write-Host $t.SlowApp
        Write-BtSlowSection -Item @($bootSlow | Where-Object { -not $_.Placed }) -Text $t
    }

    Write-Host ''
    Write-Host $t.Footnote -ForegroundColor DarkGray
}
