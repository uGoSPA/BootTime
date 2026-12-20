[Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSUseDeclaredVarsMoreThanAssignments', '', Justification = 'Pester shares variables between BeforeAll and It blocks, which the rule cannot follow.')]
param()

BeforeAll {
    . (Join-Path $PSScriptRoot '..\TestHelpers.ps1')
    $desktop = [datetime]::SpecifyKind([datetime]'2026-12-20T01:32:47', 'Local')

    function Write-TestSection {
        param([string]$Command, [hashtable]$Parameters)
        ConvertTo-BtCapture -Record @(Invoke-BtPrivate $Command $Parameters *>&1)
    }
}

Describe 'ConvertTo-BtSummaryRow' {
    BeforeAll { $text = Get-BtTestText -Culture en-US }

    It 'formats times with one decimal and names the columns from the text table' {
        $row = Invoke-BtPrivate ConvertTo-BtSummaryRow @{ Text = $text; Label = 'L'; Main = 27; Post = 48.24; Total = 75.24; Apps = 6 }

        $row.PSObject.Properties.Name | Should -Be $text.ColStart, $text.ColMain, $text.ColPost, $text.ColTotal, $text.ColApps
        $row.($text.ColMain) | Should -Be (Format-BtNumber 27)
        $row.($text.ColPost) | Should -Be (Format-BtNumber 48.2)
    }

    It 'shows a whole number of startup apps without decimals and an average with one' {
        (Invoke-BtPrivate ConvertTo-BtSummaryRow @{ Text = $text; Label = 'L'; Apps = 6 }).($text.ColApps) | Should -Be '6'
        (Invoke-BtPrivate ConvertTo-BtSummaryRow @{ Text = $text; Label = 'L'; Apps = 6.6 }).($text.ColApps) | Should -Be (Format-BtNumber 6.6)
    }
}

Describe 'Get-BtAverage' {
    It 'averages each timing field' {
        $records = @(
            [pscustomobject]@{ Main = 27; Post = 40; Total = 67; Apps = 6 }
            [pscustomobject]@{ Main = 31; Post = 50; Total = 81; Apps = 7 }
        )
        $mean = Invoke-BtPrivate Get-BtAverage @{ Record = $records }

        $mean.Main | Should -Be 29
        $mean.Post | Should -Be 45
        $mean.Total | Should -Be 74
        $mean.Apps | Should -Be 6.5
    }
}

Describe 'Write-BtRunSection in <Culture>' -ForEach @(@{ Culture = 'en-US' }, @{ Culture = 'zh-CN' }) {
    BeforeAll { $text = Get-BtTestText -Culture $Culture }

    It 'lists the candidate logon times of an ambiguous boot with the language''s separator' {
        $times = $desktop.AddSeconds(-1), $desktop.AddSeconds(5)
        $out = Write-TestSection Write-BtRunSection @{ Part = @{ State = 'Ambiguous'; Times = $times }; Desktop = $desktop; Text = $text }

        $out.Text | Should -BeExactly ($text.Ambiguous -f 2, ('01:32:46' + $text.ListSeparator + '01:32:52'))
    }

    It 'shows "?" for a command whose launch time is unknown, and seconds after the desktop' {
        $commands = @(
            [pscustomobject]@{ Cmd = 'App.exe'; Began = $desktop.AddSeconds(12); Took = 2.0 }
            [pscustomobject]@{ Cmd = 'NoEnd.exe'; Began = $desktop.AddSeconds(13); Took = $null }
        )
        $part = @{ State = 'Ok'; Later = 0; Commands = $commands }
        $out = Write-TestSection Write-BtRunSection @{ Part = $part; Desktop = $desktop; Text = $text; After = $true }

        $out.Text | Should -Match (Get-BtRowPattern $text.ColCmd, $text.ColAfter, $text.ColTook)
        $out.Text | Should -Match (Get-BtRowPattern 'App.exe', (Format-BtNumber 12), (Format-BtNumber 2))
        $out.Text | Should -Match (Get-BtRowPattern 'NoEnd.exe', (Format-BtNumber 13), '?')
    }

    It 'gives the empty verdict that fits the part (<Name>)' -ForEach @(
        @{ Name = 'before'; After = $false; Key = 'NoRun' }
        @{ Name = 'after'; After = $true; Key = 'NoRunPost' }
    ) {
        $out = Write-TestSection Write-BtRunSection @{ Part = @{ State = 'Ok'; Later = 0; Commands = @() }; Desktop = $desktop; Text = $text; After = $After }

        $out.Text | Should -BeExactly $text[$Key]
    }

    It 'notes later logons after the commands of the boot logon' {
        $out = Write-TestSection Write-BtRunSection @{ Part = @{ State = 'Ok'; Later = 2; Commands = @() }; Desktop = $desktop; Text = $text; After = $true }

        $out.Lines | Should -Be $text.NoRunPost, ($text.Later -f 2)
    }

    It 'rejects a state it does not know' {
        { Invoke-BtPrivate Write-BtRunSection @{ Part = @{ State = 'Bogus' }; Desktop = $desktop; Text = $text } } | Should -Throw "*Bogus*"
    }
}

Describe 'Write-BtSlowSection' {
    BeforeAll { $text = Get-BtTestText -Culture en-US }

    It 'says no slowdown items were recorded when there are none' {
        (Write-TestSection Write-BtSlowSection @{ Item = @(); Text = $text }).Text | Should -BeExactly $text.NoSlow
    }

    It 'prints type, name, total and delay of each item' {
        $item = [pscustomobject]@{ Kind = 'Driver'; Name = 'Vanguard (vgk.sys)'; Total = 3; Delay = 1.5 }
        $out = Write-TestSection Write-BtSlowSection @{ Item = @($item); Text = $text }

        $out.Text | Should -Match (Get-BtRowPattern 'Driver', 'Vanguard (vgk.sys)', (Format-BtNumber 3), (Format-BtNumber 1.5))
    }
}
