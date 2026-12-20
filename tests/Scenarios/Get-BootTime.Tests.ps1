# End-to-end tests: Get-BootTime runs against the fake worlds of tests\Fixtures\Scenarios.ps1, in English and
# Chinese. Expected text is built from each language's resource file, so the tests check the logic and the
# layout without hard-coding any translation.

[Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSUseDeclaredVarsMoreThanAssignments', '', Justification = 'Pester shares variables between BeforeAll and It blocks, which the rule cannot follow.')]
param()

BeforeDiscovery {
    . (Join-Path $PSScriptRoot '..\TestHelpers.ps1')
    $cultures = @(@{ Culture = 'en-US' }, @{ Culture = 'zh-CN' })
    $scenarioNames = @(Get-BtScenario | ForEach-Object { @{ Name = $_.Name; Detail = [bool]$_.Arguments['Verbose'] } })
}

BeforeAll {
    . (Join-Path $PSScriptRoot '..\TestHelpers.ps1')

    function Invoke-Named {
        param([string]$Name, [string]$Culture, [hashtable]$Arguments)
        $splat = @{ Scenario = (Get-BtScenario -Name $Name); Culture = $Culture }
        if ($PSBoundParameters.ContainsKey('Arguments')) { $splat.Arguments = $Arguments }
        Invoke-BtScenario @splat
    }

    function Get-BootPart {
        # Splits the details of one boot into its before / after / cannot-tell parts.
        param([string]$Text, [hashtable]$T)
        @{
            Pre  = Get-BtSection -Text $Text -From $T.PreTitle -To $T.PostTitle
            Post = Get-BtSection -Text $Text -From $T.PostTitle -To $T.UnkTitle
            Unk  = Get-BtSection -Text $Text -From $T.UnkTitle -To $T.Footnote
        }
    }

    function Get-RowPosition {
        # Where each row (an array of cells) starts in the text; -1 when it is missing.
        param([string]$Text, [object[]]$Row)
        foreach ($cells in $Row) { $m = [regex]::Match($Text, (Get-BtRowPattern -Cell $cells)); if ($m.Success) { $m.Index } else { -1 } }
    }

    function Get-CommandPattern {
        # Matches a command name as a whole word, so 'Y.exe' does not match inside 'STRAY.exe'.
        param([string]$Command)
        '(?<![\w.])' + [regex]::Escape($Command)
    }

    $base = Get-BtFakeBase
    $S = $base.Start
    $D = $base.Desktop
    $ManifestData = Import-PowerShellDataFile -Path (Join-Path $PSScriptRoot '..\..\src\BootTime\BootTime.psd1')
    $ManifestVersion = $ManifestData.ModuleVersion
    $ProjectUri = $ManifestData.PrivateData.PSData.ProjectUri
}

Describe 'Get-BootTime parameters' {
    It 'rejects <Label>' -ForEach @(
        @{ Label = '-Count 0'; Arguments = @{ Count = 0 } }
        @{ Label = '-Count 1001'; Arguments = @{ Count = 1001 } }
        @{ Label = '-Average 0'; Arguments = @{ Average = 0 } }
    ) {
        { Get-BootTime @Arguments } | Should -Throw -ErrorId 'ParameterArgumentValidationError,Get-BootTime'
    }

    It 'does not combine -Update with <Label>' -ForEach @(
        @{ Label = '-Count'; Arguments = @{ Update = $true; Count = 3 } }
        @{ Label = '-Average'; Arguments = @{ Update = $true; Average = 3 } }
        @{ Label = '-v'; Arguments = @{ Update = $true; v = $true } }
    ) {
        { Get-BootTime @Arguments } | Should -Throw -ErrorId 'AmbiguousParameterSet,Get-BootTime'
    }
}

Describe 'Get-BootTime summary in <Culture>' -ForEach $cultures {
    BeforeAll { $T = Get-BtTestText -Culture $Culture }

    Context 'by default' {
        BeforeAll { $out = Invoke-Named history $Culture -Arguments @{} }

        It 'shows when the current boot started and the last BIOS time' {
            $out.Lines | Should -Contain ($T.LastBoot -f $S)
            $out.Lines | Should -Contain ($T.Bios -f 3.0)
        }

        It 'lists only the most recent boot' {
            $out.Text | Should -Match (Get-BtRowPattern $T.ColStart, $T.ColMain, $T.ColPost, $T.ColTotal, $T.ColApps)
            $out.Text | Should -Match (Get-BtRowPattern '2026-12-20 01:32', (Format-BtNumber 27), (Format-BtNumber 48.2), (Format-BtNumber 75.2), '6')
            $out.Text | Should -Not -Match '2026-12-20 01:13'
            $out.Text | Should -Not -Match ([regex]::Escape(($T.AvgLabel -f 1)))
        }

        It 'does not show the details or a note about a pending record' {
            $out.Text | Should -Not -Match ([regex]::Escape($T.PreTitle))
            $out.Lines | Should -Not -Contain $T.Pending
        }
    }

    It '-c 3 lists the three most recent boots, newest first' {
        $out = Invoke-Named history $Culture -Arguments @{ c = 3 }

        $positions = @(Get-RowPosition $out.Text @(
                , @('2026-12-20 01:32', (Format-BtNumber 27), (Format-BtNumber 48.2), (Format-BtNumber 75.2), '6')
                , @('2026-12-20 01:13', (Format-BtNumber 27.2), (Format-BtNumber 26.3), (Format-BtNumber 53.5), '7')
                , @('2026-12-20 00:17', (Format-BtNumber 31.3), (Format-BtNumber 27.5), (Format-BtNumber 58.8), '6')))
        $positions | Should -Not -Contain -1
        $positions | Should -Be ($positions | Sort-Object)
        $out.Text | Should -Not -Match '2026-12-19 14:18'
    }

    It '-a 3 without -c shows only the average of the three most recent boots' {
        $out = Invoke-Named history $Culture -Arguments @{ a = 3 }

        $out.Text | Should -Match (Get-BtRowPattern ($T.AvgLabel -f 3), (Format-BtNumber 28.5), (Format-BtNumber 34), (Format-BtNumber 62.5), (Format-BtNumber 6.3))
        $out.Text | Should -Not -Match '2026-12-20 01:32 '
    }

    It '-c 5 -a 5 lists every boot and their average' {
        $out = Invoke-Named history $Culture

        $out.Text | Should -Match (Get-BtRowPattern '2026-12-18 19:54', (Format-BtNumber 31.8), (Format-BtNumber 43.9), (Format-BtNumber 75.7), '8')
        $out.Text | Should -Match (Get-BtRowPattern ($T.AvgLabel -f 5), (Format-BtNumber 29.3), (Format-BtNumber 34.1), (Format-BtNumber 63.3), (Format-BtNumber 6.6))
    }

    It 'warns when fewer boots are recorded than the average asks for, and averages those' {
        $out = Invoke-Named history $Culture -Arguments @{ Count = 2; Average = 10 }

        $out.Lines | Should -Contain ($T.TooFew -f 5)
        $out.Text | Should -Match (Get-BtRowPattern ($T.AvgLabel -f 5), (Format-BtNumber 29.3), (Format-BtNumber 34.1), (Format-BtNumber 63.3), (Format-BtNumber 6.6))
    }

    It 'leaves out the BIOS line when Windows recorded no firmware time' {
        $scenario = Get-BtScenario -Name history
        $scenario.World.FirmwareMs = $null

        $out = Invoke-BtScenario -Scenario $scenario -Culture $Culture -Arguments @{}

        $out.Lines | Should -Contain ($T.LastBoot -f $S)
        $out.Lines | Should -Not -Contain ($T.Bios -f 0)
        $out.Lines.Count | Should -Be 2
    }

    It 'notes that the current boot is not recorded yet' {
        $out = Invoke-Named several-boots-pending $Culture -Arguments @{}

        $out.Lines | Should -Contain $T.Pending
    }

    It 'warns and prints nothing else when there are no boot records' {
        $out = Invoke-Named no-records $Culture

        $out.Warnings | Should -Be @($T.NoEvents)
        $out.Lines | Should -BeNullOrEmpty
    }

    It 'warns with the reason when the boot log cannot be read' {
        $out = Invoke-Named boot-log-denied $Culture

        $out.Warnings.Count | Should -Be 1
        $out.Warnings[0] | Should -BeLike ($T.ReadFailed -f '*')
        $out.Warnings[0] | Should -Not -BeExactly $T.NoEvents
        $out.Lines | Should -BeNullOrEmpty
    }

    Context 'help and version' {
        BeforeAll {
            $helpText = ($T.Help -join "`n") -f $ManifestVersion, $ProjectUri
        }

        It '-h prints the help with the module version and the project link, and reads no log' {
            $out = Invoke-Named history $Culture -Arguments @{ h = $true; Count = 5 }

            $out.Text | Should -BeExactly $helpText
            $out.Text | Should -Match ('v' + [regex]::Escape($ManifestVersion))
            $out.Text | Should -Match ([regex]::Escape($ProjectUri))
            Should -Invoke Get-WinEvent -ModuleName BootTime -Times 0 -Exactly
        }

        It '-Version prints only the module version and reads no log' {
            $out = Invoke-Named history $Culture -Arguments @{ Version = $true; Count = 5 }

            $out.Lines | Should -Be @($T.VersionText -f $ManifestVersion)
            $out.Warnings | Should -BeNullOrEmpty
            Should -Invoke Get-WinEvent -ModuleName BootTime -Times 0 -Exactly
        }

        It '-h takes precedence over -Version' {
            $out = Invoke-Named history $Culture -Arguments @{ h = $true; Version = $true }

            $out.Text | Should -BeExactly $helpText
        }
    }

    Context '-Update' {
        It 'hands over to the updater with the running version, its folder and the repository, and reads no log' {
            Mock -ModuleName BootTime -CommandName Invoke-BtUpdate -MockWith { }

            $out = Invoke-Named history $Culture -Arguments @{ Update = $true }

            Should -Invoke Invoke-BtUpdate -ModuleName BootTime -Times 1 -Exactly -ParameterFilter {
                $CurrentVersion -eq [version]$ManifestVersion -and $Repository -eq 'uGoSPA/BootTime' -and
                $ModuleBase -eq (Get-Module BootTime).ModuleBase -and $Text.UpdDone -eq $T.UpdDone
            }
            Should -Invoke Get-WinEvent -ModuleName BootTime -Times 0 -Exactly
            $out.Warnings | Should -BeNullOrEmpty
        }

        It 'switches the session to the new version after installing it' {
            Mock -ModuleName BootTime -CommandName Invoke-BtUpdate -MockWith { 'X:\Modules\BootTime\9.0.0\BootTime.psd1' }
            Mock -ModuleName BootTime -CommandName Import-Module -MockWith { }
            Mock -ModuleName BootTime -CommandName Remove-Module -MockWith { }

            $out = Invoke-Named history $Culture -Arguments @{ Update = $true }

            Should -Invoke Import-Module -ModuleName BootTime -Times 1 -Exactly -ParameterFilter { $Name -eq 'X:\Modules\BootTime\9.0.0\BootTime.psd1' -and $Global }
            Should -Invoke Remove-Module -ModuleName BootTime -Times 1 -Exactly -ParameterFilter { $ModuleInfo.Name -eq 'BootTime' }
            $out.Warnings | Should -BeNullOrEmpty
        }

        It 'says to open a new window when the session cannot switch to the new version' {
            Mock -ModuleName BootTime -CommandName Invoke-BtUpdate -MockWith { 'X:\Modules\BootTime\9.0.0\BootTime.psd1' }
            Mock -ModuleName BootTime -CommandName Import-Module -MockWith { throw 'cannot load' }
            Mock -ModuleName BootTime -CommandName Remove-Module -MockWith { }

            $out = Invoke-Named history $Culture -Arguments @{ Update = $true }

            $out.Warnings | Should -Be @($T.UpdReloadFailed -f 'cannot load')
            Should -Invoke Remove-Module -ModuleName BootTime -Times 0 -Exactly
        }

        It 'leaves the session alone when nothing was installed' {
            Mock -ModuleName BootTime -CommandName Invoke-BtUpdate -MockWith { }
            Mock -ModuleName BootTime -CommandName Import-Module -MockWith { }

            $null = Invoke-Named history $Culture -Arguments @{ Update = $true }

            Should -Invoke Import-Module -ModuleName BootTime -Times 0 -Exactly
        }
    }
}

Describe 'Get-BootTime -Verbose in <Culture>' -ForEach $cultures {
    BeforeAll { $T = Get-BtTestText -Culture $Culture }

    Context 'a typical boot' {
        BeforeAll {
            $out = Invoke-Named typical $Culture
            $part = Get-BootPart $out.Text $T
        }

        It 'heads the details with the boot start and the moment the desktop appeared' {
            $out.Lines | Should -Contain ($T.VHeaderAt -f $S, $D)
        }

        It 'lists no Run-key commands before the desktop, but the system components that slowed startup' {
            $part.Pre | Should -Match (Get-BtRowPattern $T.NoRun)
            $part.Pre | Should -Match (Get-BtRowPattern $T.Kinds[102], 'Vanguard (vgk.sys)', (Format-BtNumber 3), (Format-BtNumber 1.5))
            $part.Pre | Should -Match (Get-BtRowPattern $T.Kinds[103], 'Print Spooler (Spooler)', (Format-BtNumber 2.4), (Format-BtNumber 1.2))
        }

        It 'lists the boot logon''s commands after the desktop, including the 32-bit helper, in launch order' {
            $part.Post | Should -Match (Get-BtRowPattern ($T.RunTitleAt -f $D.AddSeconds(-1)))
            $positions = @(Get-RowPosition $part.Post @(
                    , @('C:\Program Files\Realtek\Audio\RtkAudUService64.exe -background', (Format-BtNumber 0.1), (Format-BtNumber 0.3))
                    , @('vgtray.exe', (Format-BtNumber 0.6), (Format-BtNumber 0.3))
                    , @('C:\Program Files (x86)\Internet Download Manager\IDMan.exe /onboot', (Format-BtNumber 1.1), (Format-BtNumber 0.3))
                    , @('Helper32.exe', (Format-BtNumber 2.6), (Format-BtNumber 0.3))))
            $positions | Should -Not -Contain -1
            $positions | Should -Be ($positions | Sort-Object)
        }

        It 'puts apps and background prefetching under "cannot tell"' {
            $part.Unk | Should -Match (Get-BtRowPattern $T.Kinds[101], 'Microsoft Defender Antimalware Service (MsMpEng.exe)', (Format-BtNumber 45.1), (Format-BtNumber 40.1))
            $part.Unk | Should -Match (Get-BtRowPattern $T.Kinds[106], 'BgPrefetch', (Format-BtNumber 9), (Format-BtNumber 8))
            $part.Pre | Should -Not -Match 'MsMpEng'
        }

        It 'ends with the footnote' {
            $out.Lines[-1] | Should -BeExactly $T.Footnote
        }

        It 'prints the same with -v as with -Verbose' {
            $short = Invoke-Named typical $Culture -Arguments @{ v = $true }

            $short.Text | Should -BeExactly $out.Text
        }
    }

    Context 'Run-key commands started before the desktop appeared' {
        BeforeAll { $part = Get-BootPart (Invoke-Named before-desktop $Culture).Text $T }

        It 'lists them in launch order, pairing each with its finish in the same process' {
            $positions = @(Get-RowPosition $part.Pre @(
                    , @('C:\Apps\Alpha.exe -x', (Format-BtNumber 2))
                    , @('Echo.exe', '?')
                    , @('Bravo.exe', (Format-BtNumber 6))
                    , @('Delta.exe', '?')))
            $positions | Should -Not -Contain -1
            $positions | Should -Be ($positions | Sort-Object)
        }

        It 'counts a command started exactly when the desktop appeared as after it' {
            $part.Post | Should -Match (Get-BtRowPattern 'Foxtrot.exe', (Format-BtNumber 0), '?')
            $part.Post | Should -Match (Get-BtRowPattern 'Charlie.exe', (Format-BtNumber 30), (Format-BtNumber 1))
            $part.Pre | Should -Not -Match (Get-CommandPattern 'Foxtrot.exe')
        }

        It 'ignores commands from before the boot started' {
            $part.Pre + $part.Post | Should -Not -Match (Get-CommandPattern 'Golf.exe')
        }
    }

    It 'lists a command launched both before and after the desktop once in each part' {
        $part = Get-BootPart (Invoke-Named same-command-twice $Culture).Text $T

        $part.Pre | Should -Match (Get-BtRowPattern 'Alpha.exe', (Format-BtNumber 2))
        $part.Post | Should -Match (Get-BtRowPattern 'Alpha.exe', (Format-BtNumber 10), (Format-BtNumber 2))
    }

    It 'accepts a logon exactly at the tolerance limit as the boot logon' {
        $part = Get-BootPart (Invoke-Named logon-at-limit $Culture).Text $T

        $part.Post | Should -Match (Get-BtRowPattern ($T.RunTitleAt -f $D.AddSeconds($base.Wait + 30)))
        $part.Post | Should -Match (Get-BtRowPattern $T.NoRunPost)
    }

    It 'shows the reason instead of commands: <Name>' -ForEach @(
        @{ Name = 'no-logon-record'; Pre = 'NoSession'; Post = 'NoSession'; Value = @() }
        @{ Name = 'foreign-anchors-only'; Pre = 'NoSession'; Post = 'NoSession'; Value = @() }
        @{ Name = 'logon-too-late'; Pre = 'NoSession'; Post = 'LateOnly'; Value = @([datetime]'2026-12-20T01:33:20.1') }
        @{ Name = 'own-logon-missing'; Pre = 'NoSession'; Post = 'LateOnly'; Value = @([datetime]'2026-12-20T02:02:20') }
        @{ Name = 'log-out-of-range'; Pre = 'NoRunOld'; Post = 'NoRunOld'; Value = @([datetime]'2026-12-21T01:32:20') }
        @{ Name = 'log-starts-mid-logon'; Pre = 'NoRunOld'; Post = 'NoRunOld'; Value = @([datetime]'2026-12-20T01:32:51.5') }
        @{ Name = 'log-unreadable'; Pre = 'NoRunLog'; Post = 'NoRunLog'; Value = @() }
        @{ Name = 'other-user-first'; Pre = 'NoRun'; Post = 'OtherUser'; Value = @([datetime]'2026-12-20T01:32:50') }
    ) {
        $part = Get-BootPart (Invoke-Named $Name $Culture).Text $T

        $part.Pre | Should -Match (Get-BtRowPattern ($T[$Pre] -f $Value))
        $part.Post | Should -Match (Get-BtRowPattern ($T[$Post] -f $Value))
        $part.Pre + $part.Post | Should -Not -Match (Get-BtRowPattern $T.ColCmd, $T.ColTook)
        $part.Pre + $part.Post | Should -Not -Match (Get-BtRowPattern $T.ColCmd, $T.ColAfter, $T.ColTook)
    }

    It 'names every candidate logon when it cannot tell which one was the boot logon' {
        $part = Get-BootPart (Invoke-Named two-logons $Culture).Text $T

        $part.Post | Should -Match (Get-BtRowPattern ($T.Ambiguous -f 2, ('01:32:50' + $T.ListSeparator + '01:33:10')))
        $part.Post | Should -Not -Match (Get-CommandPattern 'A.exe')
    }

    It 'uses the record time and matches no logon when the boot start is missing' {
        $out = Invoke-Named no-boot-start $Culture
        $part = Get-BootPart $out.Text $T
        $recorded = $S.AddSeconds(135.2)

        $out.Text | Should -Match (Get-BtRowPattern $recorded.ToString('yyyy-MM-dd HH:mm'), (Format-BtNumber 27), (Format-BtNumber 48.2), (Format-BtNumber 75.2), '6')
        $out.Lines | Should -Contain ($T.VHeader -f $recorded)
        $part.Pre | Should -Match (Get-BtRowPattern $T.NoBoot)
        $part.Post | Should -Match (Get-BtRowPattern $T.NoBoot)
    }

    It 'places each type of slowdown item and sorts by delay, leaving out other boots' {
        $part = Get-BootPart (Invoke-Named slow-items $Culture).Text $T

        $positions = @(Get-RowPosition $part.Pre @(
                , @($T.Kinds[103], 'SvcX', (Format-BtNumber 20), (Format-BtNumber 12.5))
                , @($T.Kinds[110], 'SMSS', (Format-BtNumber 9), (Format-BtNumber 6))
                , @($T.Kinds[108], 'PreShellInit', (Format-BtNumber 8), (Format-BtNumber 4.4))
                , @($T.Kinds[105], 'PrefetchX', (Format-BtNumber 6), (Format-BtNumber 3))
                , @($T.Kinds[104], 'CoreInit', (Format-BtNumber 5), (Format-BtNumber 2))
                , @($T.Kinds[102], 'Vanguard (vgk.sys)', (Format-BtNumber 3), (Format-BtNumber 1.5))
                , @($T.Kinds[107], 'MachPol', (Format-BtNumber 4), (Format-BtNumber 1))
                , @($T.Kinds[109], 'DevY', (Format-BtNumber 7), (Format-BtNumber 0.5))))
        $positions | Should -Not -Contain -1
        $positions | Should -Be ($positions | Sort-Object)

        $unknown = @(Get-RowPosition $part.Unk @(
                , @($T.Kinds[101], 'OneApp.exe', (Format-BtNumber 31.8), (Format-BtNumber 26.8))
                , @($T.Kinds[106], 'BgPrefetch', (Format-BtNumber 9), (Format-BtNumber 8))))
        $unknown | Should -Not -Contain -1
        $unknown | Should -Be ($unknown | Sort-Object)
        $part.Pre + $part.Unk | Should -Not -Match 'OtherBootSvc'
    }

    Context 'several boots while the current one is not recorded yet' {
        BeforeAll {
            $out = Invoke-Named several-boots-pending $Culture
            $newer = [datetime]'2026-12-20T01:13:00'
            $older = [datetime]'2026-12-20T00:17:50'
            $newerBoot = Get-BootPart (Get-BtSection $out.Text ($T.VHeaderAt -f $newer, $newer.AddSeconds(27.2)) ($T.VHeaderAt -f $older, $older.AddSeconds(31.3))) $T
            $olderBoot = Get-BootPart (Get-BtSection $out.Text ($T.VHeaderAt -f $older, $older.AddSeconds(31.3))) $T
        }

        It 'gives each boot only the commands of its own logon' {
            $newerBoot.Post | Should -Match (Get-BtRowPattern ($T.RunTitleAt -f $newer.AddSeconds(26.2)))
            $newerBoot.Post | Should -Match (Get-BtRowPattern 'Bravo.exe', (Format-BtNumber 0.1), (Format-BtNumber 0.3))
            $newerBoot.Post | Should -Not -Match (Get-CommandPattern 'Alpha.exe')
            $olderBoot.Post | Should -Match (Get-BtRowPattern 'Alpha.exe', (Format-BtNumber 0.1), (Format-BtNumber 0.3))
            $olderBoot.Post | Should -Not -Match (Get-CommandPattern 'Bravo.exe')
        }

        It 'does not give the unrecorded current boot''s commands to the newest recorded boot' {
            $out.Text | Should -Not -Match (Get-CommandPattern 'Charlie.exe')
        }
    }

    It 'lists the newer boot and reports the older one out of range when the log starts between them' {
        $out = Invoke-Named log-starts-between-boots $Culture
        $newer = [datetime]'2026-12-20T01:13:00'
        $older = [datetime]'2026-12-20T00:17:50'
        $newerBoot = Get-BootPart (Get-BtSection $out.Text ($T.VHeaderAt -f $newer, $newer.AddSeconds(27.2)) ($T.VHeaderAt -f $older, $older.AddSeconds(31.3))) $T
        $olderBoot = Get-BootPart (Get-BtSection $out.Text ($T.VHeaderAt -f $older, $older.AddSeconds(31.3))) $T

        $newerBoot.Post | Should -Match (Get-BtRowPattern 'Bravo.exe', (Format-BtNumber 0.1), (Format-BtNumber 0.3))
        $olderBoot.Post | Should -Match (Get-BtRowPattern ($T.NoRunOld -f $older.AddMinutes(30)))
    }

    Context 'a sign-out and sign-in after the boot, then a reboot' {
        BeforeAll {
            $out = Invoke-Named relogon-after-boot $Culture
            $reboot = $S.AddSeconds(7200)
            $newest = Get-BootPart (Get-BtSection $out.Text ($T.VHeaderAt -f $reboot, $reboot.AddSeconds(27)) ($T.VHeaderAt -f $S, $D)) $T
            $first = Get-BootPart (Get-BtSection $out.Text ($T.VHeaderAt -f $S, $D)) $T
        }

        It 'gives the reboot only its own logon''s command' {
            $newest.Post | Should -Match (Get-BtRowPattern 'D.exe', (Format-BtNumber 4.1), (Format-BtNumber 0.3))
            $newest.Post | Should -Not -Match ([regex]::Escape(($T.Later -f 1)))
        }

        It 'gives the first boot its logon''s commands and counts the re-logon without its commands' {
            $first.Post | Should -Match (Get-BtRowPattern 'A.exe', (Format-BtNumber 4.1), (Format-BtNumber 0.3))
            $first.Post | Should -Match (Get-BtRowPattern 'B.exe', (Format-BtNumber 4.6), (Format-BtNumber 0.3))
            $first.Post | Should -Match (Get-BtRowPattern 'C32.exe', (Format-BtNumber 6.1), (Format-BtNumber 0.3))
            $first.Post | Should -Match (Get-BtRowPattern ($T.Later -f 1))
        }

        It 'lists the re-logon''s commands for neither boot' {
            foreach ($command in 'X.exe', 'Y.exe', 'Z32.exe') {
                $out.Text | Should -Not -Match (Get-CommandPattern $command)
            }
        }
    }

    It 'keeps the boot logon''s commands and only counts the later logon: <Name>' -ForEach @(
        @{ Name = 'user-switch'; Excluded = 'O.exe' }
        @{ Name = 'pending-cutoff'; Excluded = 'X.exe', 'N.exe' }
        @{ Name = 'pid-reused'; Excluded = 'X.exe' }
    ) {
        $out = Invoke-Named $Name $Culture
        $part = Get-BootPart $out.Text $T

        $part.Post | Should -Match (Get-BtRowPattern 'A.exe', (Format-BtNumber 4.1), (Format-BtNumber 0.3))
        $part.Post | Should -Match (Get-BtRowPattern ($T.Later -f 1))
        foreach ($command in $Excluded) {
            $out.Text | Should -Not -Match (Get-CommandPattern $command)
        }
    }

    It 'ignores a stray Run-key event of another process long after the logon' {
        $out = Invoke-Named stray-late-event $Culture
        $part = Get-BootPart $out.Text $T

        $part.Post | Should -Match (Get-BtRowPattern 'A.exe', (Format-BtNumber 4.1), (Format-BtNumber 0.3))
        $out.Text | Should -Not -Match 'STRAY'
        $part.Post | Should -Not -Match ([regex]::Escape(($T.Later -f 1)))
    }

    It 'still finds the boot logon when the user took long to enter credentials' {
        $part = Get-BootPart (Invoke-Named slow-credentials $Culture).Text $T

        $part.Post | Should -Match (Get-BtRowPattern ($T.RunTitleAt -f $S.AddSeconds(70)))
        $part.Post | Should -Match (Get-BtRowPattern 'A.exe', (Format-BtNumber 44.1), (Format-BtNumber 0.3))
    }
}

Describe 'Every scenario in <Culture>' -ForEach $cultures {
    BeforeAll { $T = Get-BtTestText -Culture $Culture }

    It '<Name> writes only to the host' -ForEach $scenarioNames {
        $out = Invoke-Named $Name $Culture

        $out.Stray | Should -BeNullOrEmpty
        if ($Name -notin 'no-records', 'boot-log-denied') { $out.Warnings | Should -BeNullOrEmpty }
        if ($Detail) { $out.Lines[-1] | Should -BeExactly $T.Footnote }
    }
}
