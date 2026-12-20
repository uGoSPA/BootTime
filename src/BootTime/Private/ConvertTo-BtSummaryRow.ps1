function ConvertTo-BtSummaryRow {
    <#
    .SYNOPSIS
    Builds one row of the summary table, with localized column names and formatted numbers.
    #>
    [CmdletBinding()]
    [OutputType([pscustomobject])]
    param(
        [Parameter(Mandatory)]
        [hashtable]$Text,

        [Parameter(Mandatory)]
        [string]$Label,

        [double]$Main,
        [double]$Post,
        [double]$Total,
        [double]$Apps
    )

    $appsFormat = if ($Apps -eq [math]::Floor($Apps)) { '{0:N0}' } else { '{0:N1}' }
    [pscustomobject][ordered]@{
        $Text.ColStart = $Label
        $Text.ColMain  = '{0:N1}' -f $Main
        $Text.ColPost  = '{0:N1}' -f $Post
        $Text.ColTotal = '{0:N1}' -f $Total
        $Text.ColApps  = $appsFormat -f $Apps
    }
}
