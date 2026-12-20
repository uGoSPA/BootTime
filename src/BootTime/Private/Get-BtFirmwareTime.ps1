function Get-BtFirmwareTime {
    <#
    .SYNOPSIS
    Returns the firmware (BIOS/UEFI POST) time of the last boot in milliseconds, or $null when Windows did
    not record it.
    #>
    [CmdletBinding()]
    [OutputType([int])]
    param()

    $key = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power'
    $value = Get-ItemProperty -Path $key -Name FwPOSTTime -ErrorAction SilentlyContinue
    if ($value) { $value.FwPOSTTime } else { $null }
}
