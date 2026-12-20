# Named scenarios shared by the scenario tests and the harness (tests\Harness\Show-Scenario.ps1).
# Requires FakeEventLog.ps1 to be loaded first.
#
# Times follow a real boot: the boot started 2026-12-20 01:32:20 and the desktop appeared 27 s later (01:32:47).

function Get-BtFakeBase {
    <#
    .SYNOPSIS
    The reference boot every scenario is built around.
    #>
    [CmdletBinding()]
    [OutputType([pscustomobject])]
    param()

    $start = [datetime]::SpecifyKind([datetime]'2026-12-20T01:32:20', 'Local')
    [pscustomobject]@{
        Start   = $start
        Main    = 27.0
        Wait    = 2.1
        Desktop = $start.AddSeconds(27)
    }
}

function New-FakeLogon {
    <#
    .SYNOPSIS
    Describes one logon: its AllLogonTasks anchor plus the Run-key processing of the logon's Explorer process
    (9705 start, a 9707/9708 pair per command, 9706 end) and, optionally, of the 32-bit helper process.
    .DESCRIPTION
    Commands start 1.1 s after the anchor, 0.5 s apart, and each takes 0.3 s to launch. Helper commands
    (process Proc + 1) start 1 s after the main ones end. Returns @{ Anchors; Runs } for New-FakeWorld.
    #>
    [Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSUseShouldProcessForStateChangingFunctions', '', Justification = 'Builds in-memory test data; changes no system state.')]
    [CmdletBinding()]
    [OutputType([hashtable])]
    param(
        [Parameter(Mandatory)]
        [datetime]$At,

        [Parameter(Mandatory)]
        [int]$Proc,

        [string[]]$Command = @(),

        [string[]]$Helper = @(),

        [string]$Sid = (Get-FakeSid)
    )

    $runs = [System.Collections.Generic.List[hashtable]]::new()
    $add = {
        param([int]$P, [string[]]$Commands, [datetime]$From)
        $t = $From
        $runs.Add(@{ Id = 9705; Time = $t; Proc = $P; Sid = $Sid })
        foreach ($c in $Commands) {
            $runs.Add(@{ Id = 9707; Time = $t.AddSeconds(0.1); Proc = $P; Cmd = $c; Sid = $Sid })
            $runs.Add(@{ Id = 9708; Time = $t.AddSeconds(0.4); Proc = $P; Cmd = $c; Sid = $Sid })
            $t = $t.AddSeconds(0.5)
        }
        $runs.Add(@{ Id = 9706; Time = $t; Proc = $P; Sid = $Sid })
        $t
    }
    $end = & $add $Proc $Command $At.AddSeconds(1)
    if ($Helper) { $null = & $add ($Proc + 1) $Helper $end.AddSeconds(1) }

    @{ Anchors = @(@{ Time = $At; Proc = $Proc; Sid = $Sid }); Runs = @($runs) }
}

function Join-FakeLogon {
    <#
    .SYNOPSIS
    Merges several New-FakeLogon results into one @{ Anchors; Runs }.
    #>
    [CmdletBinding()]
    [OutputType([hashtable])]
    param(
        [Parameter(Mandatory)]
        [hashtable[]]$Logon
    )

    @{
        Anchors = @($Logon | ForEach-Object { $_.Anchors })
        Runs    = @($Logon | ForEach-Object { $_.Runs })
    }
}

function Get-BtScenario {
    <#
    .SYNOPSIS
    Returns the named scenario (or all of them) with its fake world built.
    .OUTPUTS
    Objects with Name, Description, Arguments (splatted onto Get-BootTime) and World (see New-FakeWorld).
    #>
    [CmdletBinding()]
    [OutputType([pscustomobject])]
    param(
        [string]$Name
    )

    # The Build blocks run at the end of this function, so they see these values.
    $base = Get-BtFakeBase
    $S = $base.Start
    $D = $base.Desktop
    $other = Get-FakeSid -Other
    $detail = @{ Verbose = $true }

    $catalog = @(
        @{
            Name        = 'typical'
            Description = 'A normal boot: Run-key commands launched after the desktop, a 32-bit helper within the grace period, and slowdown items of every placement.'
            Arguments   = $detail
            Build       = {
                $logon = New-FakeLogon -At $D.AddSeconds(-1) -Proc 4000 -Helper 'Helper32.exe' -Command @(
                    '"C:\Program Files\Realtek\Audio\RtkAudUService64.exe" -background'
                    'vgtray.exe'
                    '"C:\Program Files (x86)\Internet Download Manager\IDMan.exe" /onboot')
                New-FakeWorld -Boots @{ Start = $S } -Anchors $logon.Anchors -Runs $logon.Runs -Slow @(
                    @{ Id = 101; Boot = $S; Name = 'MsMpEng.exe'; Friendly = 'Microsoft Defender Antimalware Service'; Total = 45.1; Delay = 40.1 }
                    @{ Id = 106; Boot = $S; Name = 'BgPrefetch'; Total = 9; Delay = 8 }
                    @{ Id = 102; Boot = $S; Name = 'vgk.sys'; Friendly = 'Vanguard'; Total = 3; Delay = 1.5 }
                    @{ Id = 103; Boot = $S; Name = 'Spooler'; Friendly = 'Print Spooler'; Total = 2.4; Delay = 1.2 })
            }
        }
        @{
            Name        = 'before-desktop'
            Description = 'Run-key commands started before the desktop appeared: launch-time pairing, unfinished commands, and the boundaries of the before-desktop window.'
            Arguments   = $detail
            Build       = {
                New-FakeWorld -Boots @{ Start = $S } -Anchors @{ Time = $D.AddSeconds(-1); Proc = 4000 } -Runs @(
                    @{ Id = 9707; Time = $S.AddSeconds(-5); Proc = 4000; Cmd = '"C:\Old\Golf.exe"' }
                    @{ Id = 9708; Time = $S.AddSeconds(-4); Proc = 4000; Cmd = '"C:\Old\Golf.exe"' }
                    @{ Id = 9707; Time = $D.AddSeconds(-5); Proc = 4000; Cmd = '"C:\Apps\Alpha.exe" -x' }
                    @{ Id = 9708; Time = $D.AddSeconds(-3); Proc = 4000; Cmd = '"C:\Apps\Alpha.exe" -x' }
                    @{ Id = 9707; Time = $D.AddSeconds(-2); Proc = 4000; Cmd = 'Bravo.exe' }
                    @{ Id = 9708; Time = $D.AddSeconds(4); Proc = 4000; Cmd = 'Bravo.exe' }
                    @{ Id = 9707; Time = $D.AddSeconds(-1.5); Proc = 4000; Cmd = 'Delta.exe' }
                    @{ Id = 9707; Time = $D.AddSeconds(-2.5); Proc = 4000; Cmd = 'Echo.exe' }
                    @{ Id = 9708; Time = $D.AddSeconds(-0.5); Proc = 5000; Cmd = 'Echo.exe' }
                    @{ Id = 9707; Time = $D; Proc = 4000; Cmd = 'Foxtrot.exe' }
                    @{ Id = 9707; Time = $D.AddSeconds(30); Proc = 4000; Cmd = 'Charlie.exe' }
                    @{ Id = 9708; Time = $D.AddSeconds(31); Proc = 4000; Cmd = 'Charlie.exe' })
            }
        }
        @{
            Name        = 'same-command-twice'
            Description = 'The same command launched once before and once after the desktop appeared is listed once in each part.'
            Arguments   = $detail
            Build       = {
                New-FakeWorld -Boots @{ Start = $S } -Anchors @{ Time = $D.AddSeconds(-1); Proc = 4000 } -Runs @(
                    @{ Id = 9707; Time = $D.AddSeconds(-4); Proc = 4000; Cmd = 'Alpha.exe' }
                    @{ Id = 9708; Time = $D.AddSeconds(-2); Proc = 4000; Cmd = 'Alpha.exe' }
                    @{ Id = 9707; Time = $D.AddSeconds(10); Proc = 4000; Cmd = 'Alpha.exe' }
                    @{ Id = 9708; Time = $D.AddSeconds(12); Proc = 4000; Cmd = 'Alpha.exe' })
            }
        }
        @{
            Name        = 'no-logon-record'
            Description = 'The log has Run-key events but no logon anchor for this boot: no "none" verdict, the reason is shown.'
            Arguments   = $detail
            Build       = {
                New-FakeWorld -Boots @{ Start = $S } -Runs @{ Id = 9707; Time = $D.AddSeconds(-3); Proc = 4000; Cmd = 'Alpha.exe' }
            }
        }
        @{
            Name        = 'foreign-anchors-only'
            Description = 'The only anchors are one from before the boot started and one for another task: neither counts as the boot logon.'
            Arguments   = $detail
            Build       = {
                New-FakeWorld -Boots @{ Start = $S } -Anchors @(
                    @{ Time = $S.AddSeconds(-1); Proc = 4000 }
                    @{ Time = $D.AddSeconds(-1); Proc = 4000; Task = 'OtherTask' }) -Runs @{ Id = 9707; Time = $D.AddSeconds(-3); Proc = 4000; Cmd = 'Alpha.exe' }
            }
        }
        @{
            Name        = 'logon-too-late'
            Description = 'The first logon is 1 s past the tolerance (desktop + logon wait + 30 s): it is reported as a later logon, nothing is listed.'
            Arguments   = $detail
            Build       = {
                New-FakeWorld -Boots @{ Start = $S } -Anchors @{ Time = $D.AddSeconds($base.Wait + 31); Proc = 4000 } `
                    -Runs @{ Id = 9707; Time = $D.AddSeconds(-3); Proc = 4000; Cmd = 'Alpha.exe' }
            }
        }
        @{
            Name        = 'logon-at-limit'
            Description = 'The logon is exactly at the tolerance limit (desktop + logon wait + 30 s): it still counts as the boot logon.'
            Arguments   = $detail
            Build       = {
                New-FakeWorld -Boots @{ Start = $S } -Anchors @{ Time = $D.AddSeconds($base.Wait + 30); Proc = 4000 } `
                    -Runs @{ Id = 9707; Time = $D.AddSeconds(-3); Proc = 4000; Cmd = 'Alpha.exe' }
            }
        }
        @{
            Name        = 'log-out-of-range'
            Description = 'The Shell-Core log only goes back to after this boot (old events were overwritten).'
            Arguments   = $detail
            Build       = {
                New-FakeWorld -Boots @{ Start = $S } -ShellOldest $S.AddDays(1) -Anchors @{ Time = $D.AddSeconds(-1); Proc = 4000 } `
                    -Runs @{ Id = 9707; Time = $D.AddSeconds(-3); Proc = 4000; Cmd = 'Alpha.exe' }
            }
        }
        @{
            Name        = 'log-starts-mid-logon'
            Description = 'The Shell-Core log starts in the middle of the boot logon: the partial group must not be listed as if complete.'
            Arguments   = $detail
            Build       = {
                $logon = New-FakeLogon -At $S.AddSeconds(30) -Proc 1000 -Command 'A.exe', 'B.exe'
                New-FakeWorld -Boots @{ Start = $S } -Anchors $logon.Anchors -Runs $logon.Runs -ShellOldest $S.AddSeconds(31.5)
            }
        }
        @{
            Name        = 'log-unreadable'
            Description = 'The Shell-Core log cannot be read (for example no permission).'
            Arguments   = $detail
            Build       = {
                New-FakeWorld -Boots @{ Start = $S } -ShellUnreadable -Anchors @{ Time = $D.AddSeconds(-1); Proc = 4000 } `
                    -Runs @{ Id = 9707; Time = $D.AddSeconds(-3); Proc = 4000; Cmd = 'Alpha.exe' }
            }
        }
        @{
            Name        = 'no-boot-start'
            Description = 'The boot record has no BootStartTime: the record time is used for the row and no logon can be matched.'
            Arguments   = $detail
            Build       = {
                New-FakeWorld -Boots @{ Start = $S; NoStart = $true } -LastBoot $S -Anchors @{ Time = $D.AddSeconds(-1); Proc = 4000 } `
                    -Runs @{ Id = 9707; Time = $D.AddSeconds(-3); Proc = 4000; Cmd = 'Alpha.exe' }
            }
        }
        @{
            Name        = 'slow-items'
            Description = 'One slowdown item of every type, plus one from another boot: placement by type and sorting by delay.'
            Arguments   = $detail
            Build       = {
                New-FakeWorld -Boots @{ Start = $S } -Anchors @{ Time = $D.AddSeconds(-1); Proc = 4000 } -Slow @(
                    @{ Id = 101; Boot = $S; Name = 'OneApp.exe'; Total = 31.8; Delay = 26.8 }
                    @{ Id = 106; Boot = $S; Name = 'BgPrefetch'; Total = 9; Delay = 8 }
                    @{ Id = 102; Boot = $S; Name = 'vgk.sys'; Friendly = 'Vanguard'; Total = 3.0; Delay = 1.5 }
                    @{ Id = 103; Boot = $S; Name = 'SvcX'; Total = 20; Delay = 12.5 }
                    @{ Id = 104; Boot = $S; Name = 'CoreInit'; Total = 5; Delay = 2 }
                    @{ Id = 105; Boot = $S; Name = 'PrefetchX'; Total = 6; Delay = 3 }
                    @{ Id = 107; Boot = $S; Name = 'MachPol'; Total = 4; Delay = 1 }
                    @{ Id = 108; Boot = $S; Name = 'PreShellInit'; Total = 8; Delay = 4.4 }
                    @{ Id = 109; Boot = $S; Name = 'DevY'; Total = 7; Delay = 0.5 }
                    @{ Id = 110; Boot = $S; Name = 'SMSS'; Total = 9; Delay = 6 }
                    @{ Id = 103; Boot = $S.AddHours(1); Name = 'OtherBootSvc'; Total = 50; Delay = 40 })
            }
        }
        @{
            Name        = 'several-boots-pending'
            Description = 'Two recorded boots while the current boot is not recorded yet: each boot gets only its own commands.'
            Arguments   = @{ Count = 2; Verbose = $true }
            Build       = {
                $s1 = [datetime]::SpecifyKind([datetime]'2026-12-20T00:17:50', 'Local')
                $s2 = [datetime]::SpecifyKind([datetime]'2026-12-20T01:13:00', 'Local')
                $l = Join-FakeLogon @(
                    (New-FakeLogon -At $s1.AddSeconds(30.3) -Proc 4000 -Command 'Alpha.exe')
                    (New-FakeLogon -At $s2.AddSeconds(26.2) -Proc 4100 -Command 'Bravo.exe')
                    (New-FakeLogon -At $D.AddSeconds(-1) -Proc 4200 -Command 'Charlie.exe'))
                New-FakeWorld -LastBoot $S -Anchors $l.Anchors -Runs $l.Runs -Boots @(
                    @{ Start = $s1; Main = 31.3; Post = 27.5; Apps = 6 }
                    @{ Start = $s2; Main = 27.2; Post = 26.3; Apps = 7 })
            }
        }
        @{
            Name        = 'log-starts-between-boots'
            Description = 'The Shell-Core log starts between two listed boots: the older boot is out of range, the newer one is listed.'
            Arguments   = @{ Count = 2; Verbose = $true }
            Build       = {
                $s1 = [datetime]::SpecifyKind([datetime]'2026-12-20T00:17:50', 'Local')
                $s2 = [datetime]::SpecifyKind([datetime]'2026-12-20T01:13:00', 'Local')
                $l = Join-FakeLogon @(
                    (New-FakeLogon -At $s1.AddSeconds(30.3) -Proc 4000 -Command 'Alpha.exe')
                    (New-FakeLogon -At $s2.AddSeconds(26.2) -Proc 4100 -Command 'Bravo.exe'))
                New-FakeWorld -ShellOldest $s1.AddMinutes(30) -Anchors $l.Anchors -Runs $l.Runs -Boots @(
                    @{ Start = $s1; Main = 31.3; Post = 27.5; Apps = 6 }
                    @{ Start = $s2; Main = 27.2; Post = 26.3; Apps = 7 })
            }
        }
        @{
            Name        = 'relogon-after-boot'
            Description = 'Sign-out and sign-in 30 minutes after boot, then a reboot: the re-logon''s commands belong to neither boot.'
            Arguments   = @{ Count = 2; Verbose = $true }
            Build       = {
                $l = Join-FakeLogon @(
                    (New-FakeLogon -At $S.AddSeconds(30) -Proc 1000 -Command 'A.exe', 'B.exe' -Helper 'C32.exe')
                    (New-FakeLogon -At $S.AddSeconds(1800) -Proc 2000 -Command 'X.exe', 'Y.exe' -Helper 'Z32.exe')
                    (New-FakeLogon -At $S.AddSeconds(7230) -Proc 3000 -Command 'D.exe'))
                New-FakeWorld -Boots @(@{ Start = $S }, @{ Start = $S.AddSeconds(7200) }) -Anchors $l.Anchors -Runs $l.Runs
            }
        }
        @{
            Name        = 'own-logon-missing'
            Description = 'The boot''s own logon is missing from the log and only a later re-logon remains.'
            Arguments   = $detail
            Build       = {
                $l = New-FakeLogon -At $S.AddSeconds(1800) -Proc 2000 -Command 'X.exe'
                New-FakeWorld -Boots @{ Start = $S } -Anchors $l.Anchors -Runs $l.Runs
            }
        }
        @{
            Name        = 'two-logons'
            Description = 'Two logons close to the moment the desktop appeared: it cannot tell which was the boot logon.'
            Arguments   = $detail
            Build       = {
                $l = Join-FakeLogon @(
                    (New-FakeLogon -At $S.AddSeconds(30) -Proc 1000 -Command 'A.exe')
                    (New-FakeLogon -At $S.AddSeconds(50) -Proc 2000 -Command 'X.exe'))
                New-FakeWorld -Boots @{ Start = $S } -Anchors $l.Anchors -Runs $l.Runs
            }
        }
        @{
            Name        = 'other-user-first'
            Description = 'The boot logon belongs to another account; the current account signs in later.'
            Arguments   = $detail
            Build       = {
                $l = Join-FakeLogon @(
                    (New-FakeLogon -At $S.AddSeconds(30) -Proc 1000 -Command 'O.exe' -Sid $other)
                    (New-FakeLogon -At $S.AddSeconds(900) -Proc 2000 -Command 'X.exe'))
                New-FakeWorld -Boots @{ Start = $S } -Anchors $l.Anchors -Runs $l.Runs
            }
        }
        @{
            Name        = 'user-switch'
            Description = 'Another account signs in 5 minutes after boot: its commands are not listed and it counts as a later logon.'
            Arguments   = $detail
            Build       = {
                $l = Join-FakeLogon @(
                    (New-FakeLogon -At $S.AddSeconds(30) -Proc 1000 -Command 'A.exe')
                    (New-FakeLogon -At $S.AddSeconds(330) -Proc 5000 -Command 'O.exe' -Sid $other))
                New-FakeWorld -Boots @{ Start = $S } -Anchors $l.Anchors -Runs $l.Runs
            }
        }
        @{
            Name        = 'pending-cutoff'
            Description = 'The current boot is not recorded yet: the last recorded boot ends where the current boot starts.'
            Arguments   = $detail
            Build       = {
                $l = Join-FakeLogon @(
                    (New-FakeLogon -At $S.AddSeconds(30) -Proc 1000 -Command 'A.exe')
                    (New-FakeLogon -At $S.AddSeconds(1800) -Proc 2000 -Command 'X.exe')
                    (New-FakeLogon -At $S.AddSeconds(10830) -Proc 3000 -Command 'N.exe'))
                New-FakeWorld -Boots @{ Start = $S } -LastBoot $S.AddSeconds(10800) -Anchors $l.Anchors -Runs $l.Runs
            }
        }
        @{
            Name        = 'pid-reused'
            Description = 'The re-logon''s Explorer reuses the boot logon''s process ID: its commands must not be merged in.'
            Arguments   = $detail
            Build       = {
                $l = Join-FakeLogon @(
                    (New-FakeLogon -At $S.AddSeconds(30) -Proc 1000 -Command 'A.exe')
                    (New-FakeLogon -At $S.AddSeconds(1800) -Proc 1000 -Command 'X.exe'))
                New-FakeWorld -Boots @{ Start = $S } -Anchors $l.Anchors -Runs $l.Runs
            }
        }
        @{
            Name        = 'stray-late-event'
            Description = 'A same-account Run-key event from another process long after the logon finished is not counted.'
            Arguments   = $detail
            Build       = {
                $l = New-FakeLogon -At $S.AddSeconds(30) -Proc 1000 -Command 'A.exe'
                $runs = @($l.Runs) + @(
                    @{ Id = 9707; Time = $S.AddSeconds(400); Proc = 9999; Cmd = 'STRAY.exe' }
                    @{ Id = 9708; Time = $S.AddSeconds(401); Proc = 9999; Cmd = 'STRAY.exe' })
                New-FakeWorld -Boots @{ Start = $S } -Anchors $l.Anchors -Runs $runs
            }
        }
        @{
            Name        = 'slow-credentials'
            Description = 'The user took 40 s to enter credentials (logon wait 40 s): the logon is still within the tolerance.'
            Arguments   = $detail
            Build       = {
                $l = New-FakeLogon -At $S.AddSeconds(70) -Proc 1000 -Command 'A.exe'
                New-FakeWorld -Boots @{ Start = $S; Wait = 40 } -Anchors $l.Anchors -Runs $l.Runs
            }
        }
        @{
            Name        = 'history'
            Description = 'Five recorded boots for the summary table and averages.'
            Arguments   = @{ Count = 5; Average = 5 }
            Build       = {
                New-FakeWorld -LastBoot $S -Boots @(
                    @{ Start = [datetime]::SpecifyKind([datetime]'2026-12-18T19:54:10', 'Local'); Main = 31.8; Post = 43.9; Apps = 8 }
                    @{ Start = [datetime]::SpecifyKind([datetime]'2026-12-19T14:18:30', 'Local'); Main = 29.0; Post = 24.5; Apps = 6 }
                    @{ Start = [datetime]::SpecifyKind([datetime]'2026-12-20T00:17:50', 'Local'); Main = 31.3; Post = 27.5; Apps = 6 }
                    @{ Start = [datetime]::SpecifyKind([datetime]'2026-12-20T01:13:00', 'Local'); Main = 27.2; Post = 26.3; Apps = 7 }
                    @{ Start = $S; Main = 27.0; Post = 48.2; Apps = 6 })
            }
        }
        @{
            Name        = 'no-records'
            Description = 'The Diagnostics-Performance log has no boot records (for example it was cleared).'
            Arguments   = @{}
            Build       = { New-FakeWorld }
        }
        @{
            Name        = 'boot-log-denied'
            Description = 'Reading the Diagnostics-Performance log is denied.'
            Arguments   = @{}
            Build       = { New-FakeWorld -Boots @{ Start = $S } -BootLogDenied }
        }
    )

    if ($Name) {
        $selected = @($catalog | Where-Object { $_.Name -eq $Name })
        if ($selected.Count -eq 0) {
            throw "Unknown scenario '$Name'. Known scenarios: $(($catalog | ForEach-Object { $_.Name }) -join ', ')."
        }
        $catalog = $selected
    }
    foreach ($entry in $catalog) {
        [pscustomobject]@{
            Name        = $entry.Name
            Description = $entry.Description
            Arguments   = $entry.Arguments.Clone()
            World       = & $entry.Build
        }
    }
}
