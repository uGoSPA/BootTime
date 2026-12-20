function Write-BtSlowSection {
    <#
    .SYNOPSIS
    Prints the items that slowed a boot (type, name, total and delay in seconds).
    #>
    [CmdletBinding()]
    param(
        [AllowEmptyCollection()]
        [object[]]$Item = @(),

        [Parameter(Mandatory)]
        [hashtable]$Text
    )

    if ($Item.Count -eq 0) {
        Write-Host $Text.NoSlow
        return
    }
    $rows = foreach ($s in $Item) {
        [pscustomobject]@{
            $Text.ColKind    = $s.Kind
            $Text.ColName    = $s.Name
            $Text.ColSlowTot = '{0:N1}' -f $s.Total
            $Text.ColDelay   = '{0:N1}' -f $s.Delay
        }
    }
    Write-BtTable -Data $rows -TextColumn $Text.ColKind, $Text.ColName -NumberColumn $Text.ColSlowTot, $Text.ColDelay
}
