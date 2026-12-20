function Write-BtRunSection {
    <#
    .SYNOPSIS
    Prints one part (before or after the desktop) of a boot's Run-key commands, or the reason they cannot
    be established.
    #>
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)]
        [hashtable]$Part,

        [Parameter(Mandatory)]
        [datetime]$Desktop,

        [Parameter(Mandatory)]
        [hashtable]$Text,

        [switch]$After,

        [AllowNull()]
        [object]$ShellOldest
    )

    if ($Part.State -ne 'Ok') {
        $why = switch ($Part.State) {
            'LogUnreadable' { $Text.NoRunLog }
            'NoBoot' { $Text.NoBoot }
            'OutOfRange' { $Text.NoRunOld -f $ShellOldest }
            'NoSession' { $Text.NoSession }
            'LateOnly' { $Text.LateOnly -f $Part.At }
            'Ambiguous' { $Text.Ambiguous -f $Part.Times.Count, (($Part.Times | ForEach-Object { $_.ToString('HH:mm:ss') }) -join $Text.ListSeparator) }
            'OtherUser' { $Text.OtherUser -f $Part.At }
            default { throw "Unknown startup state '$($Part.State)'." }
        }
        Write-Host $why -ForegroundColor Yellow
        return
    }

    if ($Part.Commands.Count -eq 0) {
        Write-Host $(if ($After) { $Text.NoRunPost } else { $Text.NoRun })
    }
    else {
        $rows = foreach ($c in $Part.Commands) {
            $took = if ($null -ne $c.Took) { '{0:N1}' -f $c.Took } else { '?' }
            if ($After) {
                [pscustomobject]@{ $Text.ColCmd = $c.Cmd; $Text.ColAfter = '{0:N1}' -f ($c.Began - $Desktop).TotalSeconds; $Text.ColTook = $took }
            }
            else {
                [pscustomobject]@{ $Text.ColCmd = $c.Cmd; $Text.ColTook = $took }
            }
        }
        if ($After) { Write-BtTable -Data $rows -TextColumn $Text.ColCmd -NumberColumn $Text.ColAfter, $Text.ColTook }
        else { Write-BtTable -Data $rows -TextColumn $Text.ColCmd -NumberColumn $Text.ColTook }
    }
    if ($After -and $Part.Later -gt 0) { Write-Host ($Text.Later -f $Part.Later) -ForegroundColor DarkGray }
}
