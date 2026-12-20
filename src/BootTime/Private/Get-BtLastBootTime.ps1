function Get-BtLastBootTime {
    <#
    .SYNOPSIS
    Returns when the current boot started (Win32_OperatingSystem.LastBootUpTime).
    #>
    [CmdletBinding()]
    [OutputType([datetime])]
    param()

    (Get-CimInstance -ClassName Win32_OperatingSystem).LastBootUpTime
}
