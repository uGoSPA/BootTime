function ConvertTo-BtBootRecord {
    <#
    .SYNOPSIS
    Converts a Diagnostics-Performance event 100 into a boot record (times in seconds).
    .DESCRIPTION
    Start is the boot start time from the event (BootStartTime, converted to local time). When that field is
    missing or unreadable, Start falls back to the time the event was written and StartKnown is $false, so the
    record cannot be matched to logon events.
    #>
    [CmdletBinding()]
    [OutputType([pscustomobject])]
    param(
        [Parameter(Mandatory)]
        [object]$EventRecord
    )

    $d = ConvertFrom-BtEventData -EventRecord $EventRecord
    $start = $EventRecord.TimeCreated
    $startKnown = $false
    if ($d['BootStartTime']) {
        try {
            $start = [DateTimeOffset]::Parse($d['BootStartTime'], [System.Globalization.CultureInfo]::InvariantCulture).LocalDateTime
            $startKnown = $true
        }
        catch {
            $startKnown = $false
        }
    }

    [pscustomobject]@{
        Start      = $start
        StartKnown = $startKnown
        StartRaw   = $d['BootStartTime']
        Main       = [double]$d['MainPathBootTime'] / 1000
        Post       = [double]$d['BootPostBootTime'] / 1000
        Total      = [double]$d['BootTime'] / 1000
        Wait       = [double]$d['UserLogonWaitDuration'] / 1000
        Apps       = [double]$d['BootNumStartupApps']
    }
}
