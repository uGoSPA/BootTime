# Fake Windows event logs for the BootTime tests and the scenario harness.
#
# A "world" is a set of fake events plus the few system values BootTime reads (current boot time, firmware time,
# current user SID). Invoke-FakeWinEvent answers Get-WinEvent queries against a world with the same filtering,
# ordering and error behavior as the real cmdlet for the queries BootTime makes.

function Get-FakeLogName {
    [CmdletBinding()]
    [OutputType([string])]
    param(
        [Parameter(Mandatory)]
        [ValidateSet('Performance', 'Shell')]
        [string]$Log
    )

    switch ($Log) {
        'Performance' { 'Microsoft-Windows-Diagnostics-Performance/Operational' }
        'Shell' { 'Microsoft-Windows-Shell-Core/Operational' }
    }
}

function Get-FakeSid {
    <#
    .SYNOPSIS
    A fixed, well-formed SID for the account running BootTime, or (-Other) for another account.
    #>
    [CmdletBinding()]
    [OutputType([string])]
    param(
        [switch]$Other
    )

    if ($Other) { 'S-1-5-21-1000000001-1000000002-1000000003-1002' } else { 'S-1-5-21-1000000001-1000000002-1000000003-1001' }
}

function ConvertTo-FakeIsoTime {
    <#
    .SYNOPSIS
    Formats a time the way Diagnostics-Performance events store BootStartTime / StartTime (ISO 8601, UTC).
    #>
    [CmdletBinding()]
    [OutputType([string])]
    param(
        [Parameter(Mandatory)]
        [datetime]$Time
    )

    $Time.ToUniversalTime().ToString('o', [System.Globalization.CultureInfo]::InvariantCulture)
}

function New-FakeEvent {
    <#
    .SYNOPSIS
    Creates an object shaped like System.Diagnostics.Eventing.Reader.EventLogRecord for the members BootTime uses.
    #>
    [Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSUseShouldProcessForStateChangingFunctions', '', Justification = 'Builds in-memory test data; changes no system state.')]
    [CmdletBinding()]
    [OutputType([pscustomobject])]
    param(
        [Parameter(Mandatory)]
        [string]$LogName,

        [Parameter(Mandatory)]
        [int]$Id,

        [Parameter(Mandatory)]
        [datetime]$TimeCreated,

        [System.Collections.IDictionary]$Data = @{},

        [int]$ProcessId = 4,

        [string]$UserSid,

        [long]$RecordId = 0
    )

    $names = @($Data.Keys | Sort-Object)
    $escape = { param($value) [System.Security.SecurityElement]::Escape([string]$value) }
    $inner = ($names | ForEach-Object { '<Data Name="{0}">{1}</Data>' -f (& $escape $_), (& $escape $Data[$_]) }) -join ''
    $userId = $null
    if ($UserSid) { $userId = [System.Security.Principal.SecurityIdentifier]::new($UserSid) }

    $record = [pscustomobject]@{
        LogName     = $LogName
        Id          = $Id
        TimeCreated = $TimeCreated
        RecordId    = $RecordId
        ProcessId   = $ProcessId
        UserId      = $userId
        DataValues  = @($names | ForEach-Object { [string]$Data[$_] })
        Xml         = "<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><EventData>$inner</EventData></Event>"
    }
    $record | Add-Member -MemberType ScriptMethod -Name ToXml -Value { $this.Xml }
    $record
}

function New-FakeWorld {
    <#
    .SYNOPSIS
    Builds a fake world from short descriptions of boots, logons, Run-key events and slowdown items.
    .PARAMETER Boots
    @{ Start; Main = 27; Post = 48.2; Total = Main + Post; Wait = 2.1; Apps = 6; NoStart; StartText }
    Main/Post/Total/Wait are in seconds. NoStart leaves BootStartTime out; StartText replaces it verbatim.
    .PARAMETER Anchors
    Logon anchors (Shell-Core 62170): @{ Time; Proc = 4000; Task = 'AllLogonTasks'; Sid = current user }
    .PARAMETER Runs
    Run-key events (Shell-Core 9705-9708): @{ Id; Time; Proc = 4000; Cmd; Sid = current user }
    .PARAMETER Slow
    Slowdown items (Diagnostics-Performance 101-110): @{ Id; Boot; Name; Friendly; Total; Delay }
    Boot is the Start of the boot the item belongs to.
    .PARAMETER LastBoot
    When the current boot started. Default: the newest boot's Start (its record is already written).
    .PARAMETER ShellOldest
    Time of the oldest retained Shell-Core event; older Shell-Core events are dropped.
    Default: one day before the earliest time in the world.
    .PARAMETER FirmwareMs
    Last firmware (BIOS/UEFI) time in ms; $null when Windows did not record it.
    #>
    [Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSUseShouldProcessForStateChangingFunctions', '', Justification = 'Builds in-memory test data; changes no system state.')]
    [CmdletBinding()]
    [OutputType([pscustomobject])]
    param(
        [hashtable[]]$Boots = @(),
        [hashtable[]]$Anchors = @(),
        [hashtable[]]$Runs = @(),
        [hashtable[]]$Slow = @(),
        [Nullable[datetime]]$LastBoot,
        [Nullable[datetime]]$ShellOldest,
        [switch]$ShellUnreadable,
        [switch]$BootLogDenied,
        [AllowNull()]
        [object]$FirmwareMs = 3000,
        [string]$UserSid = (Get-FakeSid)
    )

    $get = { param([hashtable]$Table, [string]$Key, $Default) if ($Table.ContainsKey($Key)) { $Table[$Key] } else { $Default } }
    $perf = Get-FakeLogName -Log Performance
    $shell = Get-FakeLogName -Log Shell
    $perfEvents = [System.Collections.Generic.List[object]]::new()
    $shellEvents = [System.Collections.Generic.List[object]]::new()

    foreach ($b in $Boots) {
        $main = [double](& $get $b 'Main' 27)
        $post = [double](& $get $b 'Post' 48.2)
        $data = [ordered]@{
            MainPathBootTime      = [long][math]::Round($main * 1000)
            BootPostBootTime      = [long][math]::Round($post * 1000)
            BootTime              = [long][math]::Round([double](& $get $b 'Total' ($main + $post)) * 1000)
            UserLogonWaitDuration = [long][math]::Round([double](& $get $b 'Wait' 2.1) * 1000)
            BootNumStartupApps    = & $get $b 'Apps' 6
        }
        if ($b.ContainsKey('StartText')) { $data.BootStartTime = $b.StartText }
        elseif (-not (& $get $b 'NoStart' $false)) { $data.BootStartTime = ConvertTo-FakeIsoTime -Time $b.Start }
        $perfEvents.Add((New-FakeEvent -LogName $perf -Id 100 -TimeCreated $b.Start.AddSeconds($main + $post + 60) -Data $data))
    }

    foreach ($s in $Slow) {
        $data = [ordered]@{
            StartTime       = ConvertTo-FakeIsoTime -Time $s.Boot
            Name            = $s.Name
            TotalTime       = [long][math]::Round([double]$s.Total * 1000)
            DegradationTime = [long][math]::Round([double]$s.Delay * 1000)
        }
        if ($s.ContainsKey('Friendly')) { $data.FriendlyName = $s.Friendly }
        $perfEvents.Add((New-FakeEvent -LogName $perf -Id $s.Id -TimeCreated $s.Boot.AddSeconds(150) -Data $data))
    }

    foreach ($a in $Anchors) {
        $shellEvents.Add((New-FakeEvent -LogName $shell -Id 62170 -TimeCreated $a.Time -ProcessId (& $get $a 'Proc' 4000) `
                    -UserSid (& $get $a 'Sid' $UserSid) -Data @{ TaskName = & $get $a 'Task' 'AllLogonTasks'; LogonType = 20 }))
    }

    foreach ($r in $Runs) {
        $data = @{}
        if ($r.ContainsKey('Cmd')) { $data.Command = $r.Cmd }
        else { $data.KeyName = 'HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run' }
        $shellEvents.Add((New-FakeEvent -LogName $shell -Id $r.Id -TimeCreated $r.Time -ProcessId (& $get $r 'Proc' 4000) `
                    -UserSid (& $get $r 'Sid' $UserSid) -Data $data))
    }

    $times = @($Boots | ForEach-Object { $_.Start }) + @($shellEvents | ForEach-Object { $_.TimeCreated })
    if ($null -eq $LastBoot) {
        $LastBoot = if ($Boots.Count) { ($Boots | ForEach-Object { $_.Start } | Measure-Object -Maximum).Maximum } else { [datetime]'2026-12-20T01:32:20' }
    }
    if ($null -eq $ShellOldest) {
        $earliest = if ($times.Count) { ($times | Measure-Object -Minimum).Minimum } else { $LastBoot }
        $ShellOldest = ([datetime]$earliest).AddDays(-1)
    }
    $kept = @($shellEvents | Where-Object { $_.TimeCreated -ge $ShellOldest })
    $filler = New-FakeEvent -LogName $shell -Id 62171 -TimeCreated $ShellOldest -Data @{ TaskName = 'Filler' }

    $all = [System.Collections.Generic.List[object]]::new()
    foreach ($group in @($perfEvents), (@($filler) + $kept)) {
        $id = 1000
        foreach ($e in @($group | Sort-Object -Property TimeCreated -Stable)) {
            $e.RecordId = $id++
            $all.Add($e)
        }
    }

    [pscustomobject]@{
        Events          = $all
        LastBoot        = [datetime]$LastBoot
        FirmwareMs      = $FirmwareMs
        UserSid         = $UserSid
        ShellUnreadable = [bool]$ShellUnreadable
        BootLogDenied   = [bool]$BootLogDenied
    }
}

function Invoke-FakeWinEvent {
    <#
    .SYNOPSIS
    Answers a Get-WinEvent call from a fake world.
    .DESCRIPTION
    Supports -FilterHashtable with LogName, Id, StartTime and Data (matches any data value), and -LogName.
    Events come newest first (oldest first with -Oldest), limited by -MaxEvents. Like the real cmdlet, an
    empty result and access denial are reported as non-terminating errors, which -ErrorAction Stop turns into
    exceptions with the same FullyQualifiedErrorId prefix.
    #>
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)]
        [object]$World,

        [hashtable[]]$FilterHashtable,

        [string[]]$LogName,

        [switch]$Oldest,

        [long]$MaxEvents = -1
    )

    $filter = if ($FilterHashtable) { $FilterHashtable[0] } else { @{ LogName = $LogName } }
    foreach ($key in $filter.Keys) {
        if ($key -notin 'LogName', 'Id', 'StartTime', 'Data') { throw "Invoke-FakeWinEvent: unsupported filter key '$key'." }
    }
    $log = @($filter['LogName'])[0]

    $denied = ($World.ShellUnreadable -and $log -eq (Get-FakeLogName -Log Shell)) -or
    ($World.BootLogDenied -and $log -eq (Get-FakeLogName -Log Performance))
    if ($denied) {
        $PSCmdlet.WriteError([System.Management.Automation.ErrorRecord]::new(
                [System.UnauthorizedAccessException]::new('Attempted to perform an unauthorized operation.'),
                'System.UnauthorizedAccessException,Microsoft.PowerShell.Commands.GetWinEventCommand',
                [System.Management.Automation.ErrorCategory]::NotSpecified, $null))
        return
    }

    $ids = $null
    if ($filter.ContainsKey('Id')) { $ids = @($filter['Id'] | ForEach-Object { [int]$_ }) }
    $start = $null
    if ($filter.ContainsKey('StartTime')) { $start = [datetime]$filter['StartTime'] }
    $values = $null
    if ($filter.ContainsKey('Data')) { $values = @($filter['Data'] | ForEach-Object { [string]$_ }) }

    $found = foreach ($e in $World.Events) {
        if ($e.LogName -ne $log) { continue }
        if ($null -ne $ids -and $e.Id -notin $ids) { continue }
        if ($null -ne $start -and $e.TimeCreated -lt $start) { continue }
        if ($null -ne $values -and -not ($e.DataValues | Where-Object { $_ -in $values })) { continue }
        $e
    }
    $found = @($found | Sort-Object -Property TimeCreated, RecordId -Descending:(-not $Oldest))
    if ($MaxEvents -gt 0) { $found = @($found | Select-Object -First $MaxEvents) }

    if ($found.Count -eq 0) {
        $PSCmdlet.WriteError([System.Management.Automation.ErrorRecord]::new(
                [System.Exception]::new('No events were found that match the specified selection criteria.'),
                'NoMatchingEventsFound,Microsoft.PowerShell.Commands.GetWinEventCommand',
                [System.Management.Automation.ErrorCategory]::ObjectNotFound, $null))
        return
    }
    $found
}
