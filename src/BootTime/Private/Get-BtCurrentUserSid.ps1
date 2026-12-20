function Get-BtCurrentUserSid {
    <#
    .SYNOPSIS
    Returns the SID of the account running the command.
    #>
    [CmdletBinding()]
    [OutputType([string])]
    param()

    [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
}
