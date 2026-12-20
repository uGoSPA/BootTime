function Write-BtTable {
    <#
    .SYNOPSIS
    Prints objects as a table to the host, with the number columns right-aligned.
    .DESCRIPTION
    The table is rendered to text first so it prints in order with the surrounding Write-Host lines.
    #>
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)]
        [object[]]$Data,

        [string[]]$TextColumn = @(),

        [string[]]$NumberColumn = @()
    )

    $columns = @($TextColumn)
    foreach ($name in $NumberColumn) {
        $columns += @{ Name = $name; Expression = [scriptblock]::Create("`$_.'$($name -replace "'", "''")'"); Alignment = 'Right' }
    }
    Write-Host ($Data | Format-Table -Property $columns -AutoSize | Out-String).TrimEnd()
}
