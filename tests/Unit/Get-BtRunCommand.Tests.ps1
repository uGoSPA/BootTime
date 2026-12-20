[Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSUseDeclaredVarsMoreThanAssignments', '', Justification = 'Pester shares variables between BeforeAll and It blocks, which the rule cannot follow.')]
[Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSUseShouldProcessForStateChangingFunctions', '', Justification = 'The New-Test* helpers only build in-memory test data.')]
param()

BeforeAll {
    . (Join-Path $PSScriptRoot '..\TestHelpers.ps1')
    $t0 = [datetime]::SpecifyKind([datetime]'2026-12-20T01:32:00', 'Local')

    # A converted Shell-Core event (see ConvertTo-BtShellEvent), $Seconds after $t0.
    function New-TestShellEvent {
        param([int]$Id, [double]$Seconds, [string]$Cmd, [int]$Proc = 4000)
        [pscustomobject]@{ Id = $Id; Time = $t0.AddSeconds($Seconds); ProcId = $Proc; Cmd = $Cmd }
    }

    function Get-TestRunCommand {
        param([object[]]$ShellEvent, [double]$From = 0, [double]$To = 60)
        @(Invoke-BtPrivate Get-BtRunCommand @{ ShellEvent = $ShellEvent; From = $t0.AddSeconds($From); To = $t0.AddSeconds($To) })
    }
}

Describe 'Get-BtRunCommand' {
    It 'counts commands that start from From up to, but not including, To' {
        $found = Get-TestRunCommand -From 10 -To 20 -ShellEvent @(
            New-TestShellEvent -Id 9707 -Seconds 9.9 -Cmd 'Early.exe'
            New-TestShellEvent -Id 9707 -Seconds 10 -Cmd 'AtFrom.exe'
            New-TestShellEvent -Id 9707 -Seconds 19.9 -Cmd 'Inside.exe'
            New-TestShellEvent -Id 9707 -Seconds 20 -Cmd 'AtTo.exe')

        $found.Cmd | Should -Be 'AtFrom.exe', 'Inside.exe'
    }

    It 'measures how long a command took to launch, even when it finished after To' {
        $found = Get-TestRunCommand -To 20 -ShellEvent @(
            New-TestShellEvent -Id 9707 -Seconds 18 -Cmd 'App.exe'
            New-TestShellEvent -Id 9708 -Seconds 24.5 -Cmd 'App.exe')

        $found.Count | Should -Be 1
        $found[0].Began | Should -Be $t0.AddSeconds(18)
        $found[0].Took | Should -Be 6.5
    }

    It 'leaves the launch time unknown when the finish event is missing or from another process' {
        $found = Get-TestRunCommand -ShellEvent @(
            New-TestShellEvent -Id 9707 -Seconds 1 -Cmd 'NoEnd.exe'
            New-TestShellEvent -Id 9707 -Seconds 2 -Cmd 'Moved.exe' -Proc 4000
            New-TestShellEvent -Id 9708 -Seconds 3 -Cmd 'Moved.exe' -Proc 5000)

        $found.Cmd | Should -Be 'NoEnd.exe', 'Moved.exe'
        $found | ForEach-Object { $_.Took | Should -BeNullOrEmpty }
    }

    It 'pairs repeated launches of the same command in order' {
        $found = Get-TestRunCommand -ShellEvent @(
            New-TestShellEvent -Id 9707 -Seconds 1 -Cmd 'Twice.exe'
            New-TestShellEvent -Id 9707 -Seconds 2 -Cmd 'Twice.exe'
            New-TestShellEvent -Id 9708 -Seconds 4 -Cmd 'Twice.exe'
            New-TestShellEvent -Id 9708 -Seconds 7 -Cmd 'Twice.exe')

        $found.Took | Should -Be 3, 5
    }

    It 'ignores the Run-key processing start and end events (9705, 9706)' {
        $found = Get-TestRunCommand -ShellEvent @(
            New-TestShellEvent -Id 9705 -Seconds 1 -Cmd ''
            New-TestShellEvent -Id 9706 -Seconds 2 -Cmd '')

        @($found) | Should -HaveCount 0
    }
}
