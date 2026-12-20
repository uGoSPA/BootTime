function ConvertTo-BtShellEvent {
    <#
    .SYNOPSIS
    Converts a Shell-Core event (62170 logon anchor, 9705-9708 Run/RunOnce processing) into a plain object.
    #>
    [CmdletBinding()]
    [OutputType([pscustomobject])]
    param(
        [Parameter(Mandatory)]
        [object]$EventRecord
    )

    $d = ConvertFrom-BtEventData -EventRecord $EventRecord
    [pscustomobject]@{
        Id     = [int]$EventRecord.Id
        Time   = $EventRecord.TimeCreated
        Rec    = $EventRecord.RecordId
        ProcId = $EventRecord.ProcessId
        Sid    = if ($EventRecord.UserId) { [string]$EventRecord.UserId.Value } else { $null }
        Cmd    = ([string]$d['Command'] -replace '"', '').Trim()
        Task   = $d['TaskName']
    }
}
