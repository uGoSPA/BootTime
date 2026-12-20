[Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSUseDeclaredVarsMoreThanAssignments', '', Justification = 'Pester shares variables between BeforeAll and It blocks, which the rule cannot follow.')]
[Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSUseShouldProcessForStateChangingFunctions', '', Justification = 'The New-Test* helpers only build in-memory test data.')]
param()

BeforeAll {
    . (Join-Path $PSScriptRoot '..\TestHelpers.ps1')
    $me = Get-FakeSid
    $other = Get-FakeSid -Other
    $start = [datetime]::SpecifyKind([datetime]'2026-12-20T01:32:20', 'Local')
    # Desktop at +27 s, logon wait 2.1 s: the boot logon may be no later than +59.1 s (27 + 2.1 + 30).
    $record = [pscustomobject]@{ Start = $start; StartKnown = $true; Main = 27.0; Wait = 2.1 }

    function New-TestAnchor {
        param([double]$Seconds, [int]$Proc = 4000, [string]$Sid = $me)
        [pscustomobject]@{ Id = 62170; Time = $start.AddSeconds($Seconds); ProcId = $Proc; Sid = $Sid; Task = 'AllLogonTasks' }
    }

    function New-TestRun {
        param([int]$Id, [double]$Seconds, [string]$Cmd, [int]$Proc = 4000, [string]$Sid = $me)
        [pscustomobject]@{ Id = $Id; Time = $start.AddSeconds($Seconds); ProcId = $Proc; Cmd = $Cmd; Sid = $Sid }
    }

    function Resolve-Test {
        param(
            [object[]]$Anchor = @(),
            [object[]]$RunEvent = @(),
            [object]$Record = $record,
            [datetime]$NextBoot = [datetime]::MaxValue,
            [bool]$ShellReadable = $true,
            [object]$ShellOldest = $start.AddDays(-1)
        )
        Invoke-BtPrivate Resolve-BtStartup @{
            Record = $Record; NextBoot = $NextBoot; Anchor = $Anchor; RunEvent = $RunEvent
            ShellReadable = $ShellReadable; ShellOldest = $ShellOldest; UserSid = $me
        }
    }
}

Describe 'Resolve-BtStartup' {
    Context 'when the log cannot establish the boot logon' {
        It 'reports <State> for both parts when <Case>' -ForEach @(
            @{ Case = 'the Shell-Core log is unreadable'; State = 'LogUnreadable'; Splat = @{ ShellReadable = $false } }
            @{ Case = 'the boot start is unknown'; State = 'NoBoot'; Splat = @{ Record = [pscustomobject]@{ Start = [datetime]'2026-12-20T01:32:20'; StartKnown = $false; Main = 27.0; Wait = 2.1 } } }
            @{ Case = 'the log starts after the boot'; State = 'OutOfRange'; Splat = @{ ShellOldest = [datetime]'2026-12-20T01:32:21' } }
            @{ Case = 'the log start is unknown'; State = 'OutOfRange'; Splat = @{ ShellOldest = $null } }
        ) {
            $result = Resolve-Test -Anchor (New-TestAnchor 26) -RunEvent (New-TestRun -Id 9707 -Seconds 20 -Cmd 'A.exe') @Splat

            $result.Pre.State | Should -Be $State
            $result.Post.State | Should -Be $State
        }

        It 'reports NoSession for both parts when no anchor falls inside the boot' {
            $result = Resolve-Test -NextBoot $start.AddHours(1) -Anchor @(
                New-TestAnchor -1
                New-TestAnchor 3600)

            $result.Pre.State | Should -Be 'NoSession'
            $result.Post.State | Should -Be 'NoSession'
        }
    }

    Context 'choosing the boot logon' {
        It 'accepts a logon exactly at desktop + logon wait + 30 s' {
            $result = Resolve-Test -Anchor (New-TestAnchor 59.1)

            $result.Pre.State | Should -Be 'Ok'
            $result.Post.State | Should -Be 'Ok'
            $result.Post.At | Should -Be $start.AddSeconds(59.1)
        }

        It 'reports a logon just past the limit as LateOnly and gives no before-desktop verdict' {
            $result = Resolve-Test -Anchor (New-TestAnchor 59.2)

            $result.Pre.State | Should -Be 'NoSession'
            $result.Post.State | Should -Be 'LateOnly'
            $result.Post.At | Should -Be $start.AddSeconds(59.2)
        }

        It 'reports Ambiguous with every candidate time when two logons are within the limit' {
            $result = Resolve-Test -Anchor @(
                New-TestAnchor 26 -Proc 1000
                New-TestAnchor 40 -Proc 2000)

            $result.Post.State | Should -Be 'Ambiguous'
            $result.Post.Times | Should -Be $start.AddSeconds(26), $start.AddSeconds(40)
            $result.Pre.State | Should -Be 'Ok'
        }

        It 'reports OtherUser when the boot logon belongs to another account' {
            $result = Resolve-Test -Anchor (New-TestAnchor 26 -Sid $other)

            $result.Post.State | Should -Be 'OtherUser'
            $result.Post.At | Should -Be $start.AddSeconds(26)
        }

        It 'counts later logons of this boot only' {
            $result = Resolve-Test -NextBoot $start.AddHours(2) -Anchor @(
                New-TestAnchor 26
                New-TestAnchor 1800 -Proc 2000
                New-TestAnchor 3000 -Proc 3000 -Sid $other
                New-TestAnchor 7300 -Proc 5000)

            $result.Post.Later | Should -Be 2
        }
    }

    Context 'collecting the commands' {
        It 'lists before the desktop only commands from the boot start up to the desktop' {
            $result = Resolve-Test -Anchor (New-TestAnchor 26) -RunEvent @(
                New-TestRun -Id 9707 -Seconds -1 -Cmd 'BeforeBoot.exe'
                New-TestRun -Id 9707 -Seconds 20 -Cmd 'Early.exe' -Proc 999 -Sid $other
                New-TestRun -Id 9707 -Seconds 27 -Cmd 'AtDesktop.exe')

            $result.Pre.Commands.Cmd | Should -Be 'Early.exe'
        }

        It 'lists after the desktop only the boot logon''s commands of this account' {
            $result = Resolve-Test -Anchor @(
                New-TestAnchor 26
                New-TestAnchor 1800) -RunEvent @(
                New-TestRun -Id 9707 -Seconds 28 -Cmd 'Mine.exe'
                New-TestRun -Id 9707 -Seconds 29 -Cmd 'Theirs.exe' -Proc 7000 -Sid $other
                New-TestRun -Id 9707 -Seconds 1801 -Cmd 'Relogon.exe')

            $result.Post.Commands.Cmd | Should -Be 'Mine.exe'
        }

        It 'stops at the account''s next logon even when it reuses the process ID' {
            $result = Resolve-Test -Anchor @(
                New-TestAnchor 26 -Proc 1000
                New-TestAnchor 600 -Proc 1000) -RunEvent @(
                New-TestRun -Id 9707 -Seconds 28 -Cmd 'First.exe' -Proc 1000
                New-TestRun -Id 9707 -Seconds 601 -Cmd 'Second.exe' -Proc 1000)

            $result.Post.Commands.Cmd | Should -Be 'First.exe'
        }

        It 'includes other processes up to 30 s after the logon process''s last event, no later' {
            $result = Resolve-Test -Anchor (New-TestAnchor 26) -RunEvent @(
                New-TestRun -Id 9707 -Seconds 28 -Cmd 'Main.exe'
                New-TestRun -Id 9706 -Seconds 30 -Cmd ''
                New-TestRun -Id 9707 -Seconds 60 -Cmd 'HelperAtLimit.exe' -Proc 4001
                New-TestRun -Id 9707 -Seconds 60.1 -Cmd 'HelperTooLate.exe' -Proc 4001)

            $result.Post.Commands.Cmd | Should -Be 'Main.exe', 'HelperAtLimit.exe'
        }

        It 'lists nothing after the desktop when the logon process wrote no Run-key events' {
            $result = Resolve-Test -Anchor (New-TestAnchor 26) -RunEvent (New-TestRun -Id 9707 -Seconds 28 -Cmd 'Other.exe' -Proc 999)

            $result.Post.State | Should -Be 'Ok'
            $result.Post.Commands.Count | Should -Be 0
        }
    }
}
