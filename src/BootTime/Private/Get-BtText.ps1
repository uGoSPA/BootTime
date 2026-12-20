function Get-BtText {
    <#
    .SYNOPSIS
    Returns the localized text table: Chinese for any zh* UI culture, English otherwise.
    #>
    [CmdletBinding()]
    [OutputType([hashtable])]
    param(
        [System.Globalization.CultureInfo]$Culture = [System.Globalization.CultureInfo]::CurrentUICulture
    )

    $name = if ($Culture.Name -like 'zh*') { 'zh-CN' } else { 'en-US' }
    Import-LocalizedData -BaseDirectory $script:ModuleRoot -FileName 'BootTime.Resources.psd1' -UICulture $name
}
