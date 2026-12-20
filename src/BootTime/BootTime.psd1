@{
    RootModule           = 'BootTime.psm1'
    ModuleVersion        = '1.1.0'
    GUID                 = '3e5ec999-2359-4101-ba76-30aa606e0e5e'
    Author               = 'Jiaze Xiao'
    Copyright            = '(c) 2026 Jiaze Xiao. All rights reserved.'
    Description          = 'Shows how long Windows took to boot (time to desktop, time after desktop, BIOS time) and, with -Verbose, which startup items ran before and after the desktop appeared. Reads only the built-in Windows event logs.'
    PowerShellVersion    = '7.0'
    CompatiblePSEditions = @('Core')
    FunctionsToExport    = @('Get-BootTime')
    CmdletsToExport      = @()
    VariablesToExport    = @()
    AliasesToExport      = @('boottime')
    PrivateData          = @{
        PSData = @{
            Tags         = @('Windows', 'Boot', 'Startup', 'Performance', 'EventLog')
            ReleaseNotes = 'See CHANGELOG.md.'
        }
    }
}
