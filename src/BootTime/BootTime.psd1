@{
    RootModule           = 'BootTime.psm1'
    ModuleVersion        = '2.0.1'
    GUID                 = '3e5ec999-2359-4101-ba76-30aa606e0e5e'
    Author               = 'Jiaze Xiao'
    Copyright            = '(c) 2026 Jiaze Xiao. Licensed under MIT + NO CLAUDE License (MITNC-1.0).'
    Description          = 'Shows how long Windows took to boot (time to desktop, time after desktop, BIOS time) and, with -Verbose, which startup items ran before and after the desktop appeared. Reads only the built-in Windows event logs; -Update upgrades it to the latest GitHub release.'
    PowerShellVersion    = '7.0'
    CompatiblePSEditions = @('Core')
    FunctionsToExport    = @('Get-BootTime')
    CmdletsToExport      = @()
    VariablesToExport    = @()
    AliasesToExport      = @('boottime')
    PrivateData          = @{
        PSData = @{
            Tags         = @('Windows', 'Boot', 'Startup', 'Performance', 'EventLog')
            ProjectUri   = 'https://github.com/uGoSPA/BootTime'
            LicenseUri   = 'https://github.com/uGoSPA/BootTime/blob/main/LICENSE'
            ReleaseNotes = 'See https://github.com/uGoSPA/BootTime/blob/main/CHANGELOG.md'
        }
    }
}
