[Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSUseDeclaredVarsMoreThanAssignments', '', Justification = 'Pester shares variables between BeforeAll and It blocks, which the rule cannot follow.')]
param()

BeforeAll {
    . (Join-Path $PSScriptRoot '..\TestHelpers.ps1')
    $perf = Get-FakeLogName -Log Performance
    $shell = Get-FakeLogName -Log Shell
    $start = [datetime]::SpecifyKind([datetime]'2026-12-20T01:32:20', 'Local')
}

Describe 'ConvertTo-BtBootRecord' {
    It 'reads the boot start as local time and the durations in seconds' {
        $eventRecord = New-FakeEvent -LogName $perf -Id 100 -TimeCreated $start.AddMinutes(3) -Data @{
            BootStartTime         = ConvertTo-FakeIsoTime -Time $start
            MainPathBootTime      = 27012
            BootPostBootTime      = 48200
            BootTime              = 75212
            UserLogonWaitDuration = 2100
            BootNumStartupApps    = 6
        }

        $record = Invoke-BtPrivate ConvertTo-BtBootRecord @{ EventRecord = $eventRecord }

        $record.Start | Should -Be $start
        $record.Start.Kind | Should -Be ([System.DateTimeKind]::Local)
        $record.StartKnown | Should -BeTrue
        $record.StartRaw | Should -Be (ConvertTo-FakeIsoTime -Time $start)
        $record.Main | Should -Be 27.012
        $record.Post | Should -Be 48.2
        $record.Total | Should -Be 75.212
        $record.Wait | Should -Be 2.1
        $record.Apps | Should -Be 6
    }

    It 'falls back to the record time when BootStartTime is <Case>' -ForEach @(
        @{ Case = 'missing'; Data = @{ MainPathBootTime = 27000 } }
        @{ Case = 'not a time'; Data = @{ BootStartTime = 'garbage'; MainPathBootTime = 27000 } }
    ) {
        $written = $start.AddMinutes(3)
        $eventRecord = New-FakeEvent -LogName $perf -Id 100 -TimeCreated $written -Data $Data

        $record = Invoke-BtPrivate ConvertTo-BtBootRecord @{ EventRecord = $eventRecord }

        $record.Start | Should -Be $written
        $record.StartKnown | Should -BeFalse
        $record.Main | Should -Be 27
    }
}

Describe 'ConvertTo-BtSlowItem' {
    BeforeAll {
        $kinds = (Get-BtTestText -Culture en-US).Kinds
        $iso = ConvertTo-FakeIsoTime -Time $start
        $convert = {
            param([int]$Id, [hashtable]$Extra = @{})
            $data = @{ StartTime = $iso; Name = 'vgk.sys'; TotalTime = 3000; DegradationTime = 1500 } + $Extra
            $eventRecord = New-FakeEvent -LogName $perf -Id $Id -TimeCreated $start.AddMinutes(3) -Data $data
            Invoke-BtPrivate ConvertTo-BtSlowItem @{ EventRecord = $eventRecord; Kinds = $kinds }
        }
    }

    It 'converts times to seconds and keeps the boot start text for matching' {
        $item = & $convert 102

        $item.Boot | Should -Be $iso
        $item.Kind | Should -Be 'Driver'
        $item.Total | Should -Be 3
        $item.Delay | Should -Be 1.5
    }

    It 'labels an item "Friendly (Name)" when the friendly name differs' {
        (& $convert 102 @{ FriendlyName = 'Vanguard' }).Name | Should -Be 'Vanguard (vgk.sys)'
    }

    It 'labels an item with its name alone when the friendly name is <Case>' -ForEach @(
        @{ Case = 'missing'; Extra = @{} }
        @{ Case = 'the same'; Extra = @{ FriendlyName = 'vgk.sys' } }
    ) {
        (& $convert 102 $Extra).Name | Should -Be 'vgk.sys'
    }

    It 'places event <Id> before the desktop: <Placed>' -ForEach @(
        @{ Id = 101; Placed = $false }
        @{ Id = 102; Placed = $true }
        @{ Id = 103; Placed = $true }
        @{ Id = 104; Placed = $true }
        @{ Id = 105; Placed = $true }
        @{ Id = 106; Placed = $false }
        @{ Id = 107; Placed = $true }
        @{ Id = 108; Placed = $true }
        @{ Id = 109; Placed = $true }
        @{ Id = 110; Placed = $true }
    ) {
        (& $convert $Id).Placed | Should -Be $Placed
    }
}

Describe 'ConvertTo-BtShellEvent' {
    It 'strips the quotes around a command and keeps its arguments' {
        $eventRecord = New-FakeEvent -LogName $shell -Id 9707 -TimeCreated $start -ProcessId 4000 -RecordId 7 -UserSid (Get-FakeSid) `
            -Data @{ Command = ' "C:\Program Files\App\app.exe" -background ' }

        $shellEvent = Invoke-BtPrivate ConvertTo-BtShellEvent @{ EventRecord = $eventRecord }

        $shellEvent.Cmd | Should -Be 'C:\Program Files\App\app.exe -background'
        $shellEvent.Id | Should -Be 9707
        $shellEvent.Time | Should -Be $start
        $shellEvent.Rec | Should -Be 7
        $shellEvent.ProcId | Should -Be 4000
        $shellEvent.Sid | Should -Be (Get-FakeSid)
    }

    It 'keeps XML special characters in data intact' {
        $eventRecord = New-FakeEvent -LogName $shell -Id 9707 -TimeCreated $start -Data @{ Command = 'run.cmd a&b <c>' }

        (Invoke-BtPrivate ConvertTo-BtShellEvent @{ EventRecord = $eventRecord }).Cmd | Should -Be 'run.cmd a&b <c>'
    }

    It 'reads the task name of a logon anchor and has no SID when the event has no user' {
        $eventRecord = New-FakeEvent -LogName $shell -Id 62170 -TimeCreated $start -Data @{ TaskName = 'AllLogonTasks' }

        $shellEvent = Invoke-BtPrivate ConvertTo-BtShellEvent @{ EventRecord = $eventRecord }

        $shellEvent.Task | Should -Be 'AllLogonTasks'
        $shellEvent.Sid | Should -BeNullOrEmpty
        $shellEvent.Cmd | Should -Be ''
    }
}
