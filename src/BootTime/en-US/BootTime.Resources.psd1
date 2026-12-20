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
    VersionText   = 'boottime version {0}'
    # Printed by -h right after the first line of Help.
    HelpVersion   = 'Version: {0}'
    Help          = @(
        'boottime: show boot duration',
        '',
        'Usage:',
        '  boottime              last boot',
        '  boottime -c 5         details of the last 5 boots (-Count)',
        '  boottime -a 10        average of the last 10 boots (-Average; without -c only the average is shown)',
        '  boottime -c 5 -a 10   details and average together',
        '  boottime -v           also list each boot''s startup items, split into before/after the desktop appeared (-Verbose)',
        '  boottime -h           show this help (-Help)',
        '  boottime -Version     show the version',
        '',
        'Columns:',
        '  To desktop: from boot (kernel start) until the desktop appeared',
        '  After desktop: from the desktop appearing until the system settles to idle',
        '  Total: the two added together',
        '  Startup apps: number of logon startup apps counted by Windows (no list is kept)',
        '',
        '-c and -a accept 1 to 1000; -v can be combined with the other options.'
    )
}
