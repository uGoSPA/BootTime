function Get-BtRunCommand {
    <#
    .SYNOPSIS
    Collects the Run-key commands that started within [From, To) and how long each took to launch.
    .DESCRIPTION
    Event 9707 is "command started", 9708 is "command finished". A 9708 is paired with the earliest open
    9707 of the same process and command line, and may fall after To. Commands without a matching 9708
    keep Took = $null.
    #>
    [CmdletBinding()]
    [OutputType([pscustomobject])]
    param(
        [AllowEmptyCollection()]
        [object[]]$ShellEvent = @(),

        [Parameter(Mandatory)]
        [datetime]$From,

        [Parameter(Mandatory)]
        [datetime]$To
    )

    $list = [System.Collections.Generic.List[object]]::new()
    foreach ($ev in $ShellEvent) {
        if ($ev.Id -eq 9707) {
            if ($ev.Time -ge $From -and $ev.Time -lt $To) {
                $list.Add([pscustomobject]@{ Cmd = $ev.Cmd; Proc = $ev.ProcId; Began = $ev.Time; Took = $null })
            }
        }
        elseif ($ev.Id -eq 9708) {
            $open = $list | Where-Object { $_.Proc -eq $ev.ProcId -and $_.Cmd -eq $ev.Cmd -and $null -eq $_.Took } | Select-Object -First 1
            if ($open) { $open.Took = ($ev.Time - $open.Began).TotalSeconds }
        }
    }
    $list
}
