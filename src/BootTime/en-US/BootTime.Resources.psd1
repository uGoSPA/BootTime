# English text for BootTime. Keys must match zh-CN\BootTime.Resources.psd1 (checked by the tests).
@{
    NoEvents      = 'No boot records found. The current account may lack read access to the log, or the log was cleared.'
    ReadFailed    = 'Failed to read boot records: {0}'
    LastBoot      = 'Current boot started: {0:yyyy-MM-dd HH:mm:ss}'
    Bios          = 'Last BIOS time: {0:N1} s'
    Pending       = 'Note: the record for the current boot has not been written yet (Windows writes it after boot finishes and the system goes idle).'
    TooFew        = 'Only {0} record(s) found; the average uses {0}.'
    AvgLabel      = 'Average (last {0})'
    ColStart      = 'Boot start'
    ColMain       = 'To desktop (s)'
    ColPost       = 'After desktop (s)'
    ColTotal      = 'Total (s)'
    ColApps       = 'Startup apps'
    VHeader       = '> {0:yyyy-MM-dd HH:mm} boot'
    VHeaderAt     = '> {0:yyyy-MM-dd HH:mm} boot (desktop appeared at {1:HH:mm:ss})'
    PreTitle      = '[Before the desktop appeared]'
    PostTitle     = '[After the desktop appeared]'
    UnkTitle      = '[Cannot tell before or after]'
    RunTitle      = 'Commands launched from logon Run registry keys:'
    RunTitleAt    = 'Commands launched from logon Run registry keys (the {0:HH:mm:ss} logon):'
    SlowTitle     = 'System components that slowed startup (drivers, services, policy, etc.; Windows boot performance events):'
    SlowApp       = 'Apps that slowed startup (Windows records no start time for them, so it cannot tell whether they ran before or after the desktop appeared):'
    NoRun         = '  None. Run-key commands are launched by the desktop shell after the desktop has appeared.'
    NoRunPost     = '  None. This logon launched no Run-key commands.'
    NoRunOld      = '  This boot is older than the log retention (log only goes back to {0:yyyy-MM-dd HH:mm}); its startup commands cannot be confirmed, so none are listed.'
    NoRunLog      = '  Cannot read the Shell-Core log (no permission, or it is empty); startup commands unavailable.'
    NoBoot        = '  This boot record has no boot start time, so it cannot be matched to a logon; none listed.'
    NoSession     = '  No logon record for the moment the desktop appeared on this boot was found in the log (it may have been cleared or events were lost); cannot tell whether there were any, so none listed.'
    LateOnly      = '  No logon record for the moment the desktop appeared on this boot; only a later logon at {0:HH:mm:ss} (sign-out/in or user switch), which is not the boot logon, so none listed.'
    Ambiguous     = '  {0} logons around the time the desktop appeared ({1}); cannot tell which one was the boot logon, so none listed.'
    OtherUser     = '  The boot logon ({0:HH:mm:ss}) was a different account; its startup commands are not listed.'
    Later         = '  This boot had {0} later logon(s) (sign-out/in or user switch); commands they launched are not counted.'
    NoSlow        = '  No slowdown items were recorded.'
    ListSeparator = ', '
    ColCmd        = 'Command'
    ColAfter      = 'After desktop (s)'
    ColTook       = 'Took (s)'
    ColKind       = 'Type'
    ColName       = 'Name'
    ColSlowTot    = 'Total (s)'
    ColDelay      = 'Delay (s)'
    Kinds         = @{
        101 = 'App'
        102 = 'Driver'
        103 = 'Service'
        104 = 'Core system'
        105 = 'Prefetch'
        106 = 'Background prefetch'
        107 = 'Machine policy'
        108 = 'User policy'
        109 = 'Device'
        110 = 'Session manager'
    }
    Footnote      = 'Note: items are split at the moment the desktop appeared (boot start + time to desktop). Logon Run-key commands are launched by the desktop shell after the desktop appears, so the "before" list is usually empty; the "after" list only has commands from this boot''s logon (current account), not from later sign-outs/ins or user switches; when the log cannot confirm it, the reason is shown instead of a "none" verdict. "After desktop" is how many seconds after the desktop appeared the command was started; "Took" is how long the logon process took to launch it, not until the app was fully ready. Windows records no start time for each slowdown item: drivers, services, core initialization, prefetching, policy, devices and the session manager belong to the system startup stage before the desktop; apps and background prefetching cannot be placed, so they are listed separately. "Startup apps" is a count of logon startup apps kept by Windows without a list, so it may differ from the number of commands listed.'
    VersionText     = 'boottime version {0}'
    UpdNotInstalled = 'This boottime is loaded from {0}, which is not an installed copy, so it was not changed. To update a git working copy, run git pull in it.'
    UpdChecking     = 'Checking the latest release of {0} on GitHub...'
    UpdCheckFailed  = 'Could not get the latest release from GitHub: {0}'
    UpdBadTag       = 'The latest release is tagged {0}, which is not a version number; nothing was changed.'
    UpdUpToDate     = 'boottime {0} is up to date (latest release: {1}).'
    UpdDownloading  = 'Downloading and installing boottime {0}...'
    UpdBadPackage   = 'release {0} does not contain BootTime {1}'
    UpdFailed       = 'Update failed: {0}. boottime {1} is still installed.'
    UpdOldLeft      = 'Could not remove the old version at {0}: {1}'
    UpdDone         = 'Updated boottime {0} to {1}.'
    UpdReloadFailed = 'Could not switch this window to the new version ({0}). Open a new PowerShell window to use it.'
    # {0} is the module version, {1} the project link.
    Help          = @(
        'Usage: boottime [flags]',
        '',
        'BootTime v{0}: shows how long Windows took to boot, read from the built-in event logs.',
        '',
        'Flags:',
        '  -c, -Count <N>      List the last N boots (1-1000, default 1).',
        '  -a, -Average <N>    Add the average of the last N boots (1-1000); without -c only the average is shown.',
        '  -v, -Verbose        Also list each boot''s startup items, before and after the desktop appeared.',
        '  -h, -Help           Show this help.',
        '      -Version        Display the version of boottime.',
        '',
        'Maintenance:',
        '      -Update         Upgrade boottime to the latest release on GitHub.',
        '',
        'Columns:',
        '  To desktop          From boot (kernel start) until the desktop appeared.',
        '  After desktop       From the desktop appearing until the system settles to idle.',
        '  Total               The two added together.',
        '  Startup apps        Number of logon startup apps counted by Windows (no list is kept).',
        '',
        'Run "Get-Help Get-BootTime -Full" for more information.',
        '',
        'Additional help available at {1}'
    )
}
