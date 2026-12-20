function Get-BtAverage {
    <#
    .SYNOPSIS
    Averages the timing fields (Main, Post, Total, Apps) of a set of boot records.
    #>
    [CmdletBinding()]
    [OutputType([pscustomobject])]
    param(
        [Parameter(Mandatory)]
        [object[]]$Record
    )

    $mean = @{}
    foreach ($name in 'Main', 'Post', 'Total', 'Apps') {
        $mean[$name] = ($Record | Measure-Object -Property $name -Average).Average
    }
    [pscustomobject]$mean
}
