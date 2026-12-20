[Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSUseDeclaredVarsMoreThanAssignments', '', Justification = 'Pester shares variables between BeforeAll and It blocks, which the rule cannot follow.')]
param()

BeforeDiscovery {
    . (Join-Path $PSScriptRoot '..\TestHelpers.ps1')
}

BeforeAll {
    . (Join-Path $PSScriptRoot '..\TestHelpers.ps1')

    function Get-Placeholder {
        param([object]$Value)
        $text = @($Value) -join "`n"
        @([regex]::Matches($text, '\{(\d+)') | ForEach-Object { [int]$_.Groups[1].Value } | Sort-Object -Unique)
    }
}

Describe 'Localized text' {
    BeforeAll {
        $en = Get-BtTestText -Culture en-US
        $zh = Get-BtTestText -Culture zh-CN
    }

    It 'has the same keys in English and Chinese' {
        @($zh.Keys | Sort-Object) | Should -Be @($en.Keys | Sort-Object)
        @($zh.Kinds.Keys | Sort-Object) | Should -Be @($en.Kinds.Keys | Sort-Object)
    }

    It 'uses the same format placeholders in both languages for <_>' -ForEach @(
        (Get-BtTestText -Culture en-US).Keys | Where-Object { $_ -notin 'Kinds', 'Help' } | Sort-Object
    ) {
        Get-Placeholder $zh[$_] | Should -Be (Get-Placeholder $en[$_])
    }

    It 'names a slowdown type for every Diagnostics-Performance event 101-110' {
        @($en.Kinds.Keys | Sort-Object) | Should -Be (101..110)
    }
}

Describe 'Get-BtText' {
    It 'returns Chinese text for the <_> UI culture' -ForEach 'zh-CN', 'zh-TW', 'zh-Hans', 'zh-HK' {
        $text = Invoke-BtPrivate Get-BtText @{ Culture = [System.Globalization.CultureInfo]::GetCultureInfo($_) }
        $text.ColStart | Should -Be (Get-BtTestText -Culture zh-CN).ColStart
    }

    It 'returns English text for the <_> UI culture' -ForEach 'en-US', 'en-GB', 'fr-FR', 'ja-JP' {
        $text = Invoke-BtPrivate Get-BtText @{ Culture = [System.Globalization.CultureInfo]::GetCultureInfo($_) }
        $text.ColStart | Should -Be (Get-BtTestText -Culture en-US).ColStart
    }

    It 'follows the current UI culture by default' {
        $saved = [System.Globalization.CultureInfo]::CurrentUICulture
        try {
            [System.Globalization.CultureInfo]::CurrentUICulture = [System.Globalization.CultureInfo]::GetCultureInfo('zh-CN')
            (Invoke-BtPrivate Get-BtText).ColStart | Should -Be (Get-BtTestText -Culture zh-CN).ColStart
        }
        finally {
            [System.Globalization.CultureInfo]::CurrentUICulture = $saved
        }
    }
}
