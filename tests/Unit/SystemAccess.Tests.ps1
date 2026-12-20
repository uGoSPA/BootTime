[Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSUseDeclaredVarsMoreThanAssignments', '', Justification = 'Pester shares variables between BeforeAll and It blocks, which the rule cannot follow.')]
param()

BeforeAll {
    . (Join-Path $PSScriptRoot '..\TestHelpers.ps1')
    $shell = Get-FakeLogName -Log Shell
    $start = [datetime]::SpecifyKind([datetime]'2026-12-20T01:32:20', 'Local')
}

Describe 'Read-BtShellLog' {
    It 'returns the matching events' {
        $world = New-FakeWorld -Anchors @{ Time = $start.AddSeconds(26) }
        Mock -ModuleName BootTime -CommandName Get-WinEvent -MockWith { Invoke-FakeWinEvent -World $world @PesterBoundParameters }

        $read = Invoke-BtPrivate Read-BtShellLog @{ Filter = @{ LogName = $shell; Id = 62170 } }

        $read.Ok | Should -BeTrue
        $read.Events.Count | Should -Be 1
    }

    It 'treats "no matching events" as a readable, empty result' {
        $world = New-FakeWorld -Anchors @{ Time = $start.AddSeconds(26) }
        Mock -ModuleName BootTime -CommandName Get-WinEvent -MockWith { Invoke-FakeWinEvent -World $world @PesterBoundParameters }

        $read = Invoke-BtPrivate Read-BtShellLog @{ Filter = @{ LogName = $shell; Id = 9707 } }

        $read.Ok | Should -BeTrue
        $read.Events.Count | Should -Be 0
    }

    It 'reports the log as unreadable on any other error' {
        $world = New-FakeWorld -Anchors @{ Time = $start.AddSeconds(26) } -ShellUnreadable
        Mock -ModuleName BootTime -CommandName Get-WinEvent -MockWith { Invoke-FakeWinEvent -World $world @PesterBoundParameters }

        $read = Invoke-BtPrivate Read-BtShellLog @{ Filter = @{ LogName = $shell; Id = 62170 } }

        $read.Ok | Should -BeFalse
        $read.Events.Count | Should -Be 0
    }
}

Describe 'Get-BtFirmwareTime' {
    It 'returns the firmware time in milliseconds when Windows recorded it' {
        Mock -ModuleName BootTime -CommandName Get-ItemProperty -MockWith { [pscustomobject]@{ FwPOSTTime = 3012 } }

        Invoke-BtPrivate Get-BtFirmwareTime | Should -Be 3012
    }

    It 'returns nothing when the value is missing' {
        Mock -ModuleName BootTime -CommandName Get-ItemProperty -MockWith { }

        Invoke-BtPrivate Get-BtFirmwareTime | Should -BeNullOrEmpty
    }
}
