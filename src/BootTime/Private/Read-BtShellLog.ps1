function Read-BtShellLog {
    <#
    .SYNOPSIS
    Reads Shell-Core events. "No matching events" is an empty result; any other error (no permission,
    missing log, ...) means the log could not be read (Ok = $false).
    #>
    [CmdletBinding()]
    [OutputType([hashtable])]
    param(
        [Parameter(Mandatory)]
        [hashtable]$Filter
    )

    try {
        @{ Ok = $true; Events = @(Get-WinEvent -FilterHashtable $Filter -ErrorAction Stop) }
    }
    catch {
        @{ Ok = ($_.FullyQualifiedErrorId -like 'NoMatchingEventsFound*'); Events = @() }
    }
}
