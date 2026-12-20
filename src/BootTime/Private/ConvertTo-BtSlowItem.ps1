function ConvertTo-BtSlowItem {
    <#
    .SYNOPSIS
    Converts a Diagnostics-Performance event 101-110 (something that slowed the boot) into a slowdown item.
    .DESCRIPTION
    Boot is the event's StartTime text, which equals the BootStartTime of the boot it belongs to.
    Windows records no start time for each item, so placement is by type: drivers, services, core
    initialization, prefetching, policy, devices and the session manager run before the desktop appears;
    apps (101) and background prefetching (106) cannot be placed (Placed = $false).
    #>
    [CmdletBinding()]
    [OutputType([pscustomobject])]
    param(
        [Parameter(Mandatory)]
        [object]$EventRecord,

        [Parameter(Mandatory)]
        [hashtable]$Kinds
    )

    $unplaced = 101, 106
    $d = ConvertFrom-BtEventData -EventRecord $EventRecord
    $label = $d['Name']
    if ($d['FriendlyName'] -and $d['FriendlyName'] -ne $d['Name']) { $label = "$($d['FriendlyName']) ($($d['Name']))" }

    [pscustomobject]@{
        Boot   = $d['StartTime']
        Placed = [int]$EventRecord.Id -notin $unplaced
        Kind   = $Kinds[[int]$EventRecord.Id]
        Name   = $label
        Total  = [double]$d['TotalTime'] / 1000
        Delay  = [double]$d['DegradationTime'] / 1000
    }
}
