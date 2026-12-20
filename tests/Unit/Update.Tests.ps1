[Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSUseDeclaredVarsMoreThanAssignments', '', Justification = 'Pester shares variables between BeforeAll and It blocks, which the rule cannot follow.')]
param()

BeforeAll {
    . (Join-Path $PSScriptRoot '..\TestHelpers.ps1')
    $T = Get-BtTestText -Culture en-US

    function Add-InstalledVersion {
        # A fake installed version: <Root>\BootTime\<Version>\BootTime.psd1. Returns its folder.
        param([string]$Root, [string]$Version)
        $dir = New-Item -Path (Join-Path $Root "BootTime\$Version") -ItemType Directory -Force
        Set-Content -Path (Join-Path $dir.FullName 'BootTime.psd1') -Value "@{ ModuleVersion = '$Version' }"
        $dir.FullName
    }

    function Build-ReleaseArchive {
        # A zip laid out like GitHub's source archive: one top folder that holds the whole repository.
        param([string]$Path, [string]$Version, [switch]$NoModule)
        $top = Join-Path $TestDrive "stage-$([guid]::NewGuid().ToString('N'))\uGoSPA-BootTime-abc1234"
        $null = New-Item -Path (Join-Path $top 'tests') -ItemType Directory -Force
        Set-Content -Path (Join-Path $top 'README.md') -Value 'readme'
        if (-not $NoModule) {
            $null = New-Item -Path (Join-Path $top 'src\BootTime\en-US') -ItemType Directory -Force
            Set-Content -Path (Join-Path $top 'src\BootTime\BootTime.psd1') -Value "@{ ModuleVersion = '$Version' }"
            Set-Content -Path (Join-Path $top 'src\BootTime\en-US\BootTime.Resources.psd1') -Value '@{}'
        }
        Compress-Archive -Path $top -DestinationPath $Path
    }

    function Invoke-Update {
        # Runs Invoke-BtUpdate; host lines and warnings are captured, and what it returned ends up in Stray.
        param([string]$ModuleBase, [version]$CurrentVersion = '1.0.0')
        $splat = @{ Text = $T; CurrentVersion = $CurrentVersion; ModuleBase = $ModuleBase; Repository = 'uGoSPA/BootTime' }
        ConvertTo-BtCapture -Record @(Invoke-BtPrivate Invoke-BtUpdate $splat *>&1)
    }

    function Get-UpdateWorkFolder {
        @(Get-ChildItem -Path ([IO.Path]::GetTempPath()) -Directory -Filter 'BootTime-update-*' | ForEach-Object FullName)
    }
}

Describe 'Get-BtLatestRelease' {
    It 'reads the version <Version> from the tag <Tag>' -ForEach @(
        @{ Tag = 'v2.1.0'; Version = '2.1.0' }
        @{ Tag = '2.1'; Version = '2.1' }
        @{ Tag = 'v1.2.3.4'; Version = '1.2.3.4' }
    ) {
        Mock -ModuleName BootTime -CommandName Invoke-RestMethod -MockWith { [pscustomobject]@{ tag_name = $Tag; zipball_url = 'https://example.invalid/zip' } }

        $release = Invoke-BtPrivate Get-BtLatestRelease @{ Repository = 'uGoSPA/BootTime' }

        $release.Tag | Should -Be $Tag
        $release.Version | Should -Be ([version]$Version)
        $release.ArchiveUrl | Should -Be 'https://example.invalid/zip'
        Should -Invoke Invoke-RestMethod -ModuleName BootTime -Times 1 -Exactly -ParameterFilter {
            $Uri -eq 'https://api.github.com/repos/uGoSPA/BootTime/releases/latest'
        }
    }

    It 'returns no version for the tag <_>' -ForEach 'nightly', 'v2.1.0-beta', 'v2' {
        $tag = $_
        Mock -ModuleName BootTime -CommandName Invoke-RestMethod -MockWith { [pscustomobject]@{ tag_name = $tag; zipball_url = 'https://example.invalid/zip' } }

        (Invoke-BtPrivate Get-BtLatestRelease @{ Repository = 'uGoSPA/BootTime' }).Version | Should -BeNullOrEmpty
    }
}

Describe 'Invoke-BtUpdate' {
    BeforeEach {
        $root = Join-Path $TestDrive ([guid]::NewGuid().ToString('N'))
        $running = Add-InstalledVersion -Root $root -Version '1.0.0'
        $older = Add-InstalledVersion -Root $root -Version '0.9.0'
        $target = Join-Path $root 'BootTime\2.0.0'
        $archive = Join-Path $root 'release.zip'
        Mock -ModuleName BootTime -CommandName Invoke-RestMethod -MockWith { [pscustomobject]@{ tag_name = 'v2.0.0'; zipball_url = 'https://example.invalid/zip' } }
        Mock -ModuleName BootTime -CommandName Invoke-WebRequest -MockWith { Copy-Item -Path $archive -Destination $OutFile }
    }

    It 'leaves a copy that is not installed alone: <Label>' -ForEach @(
        @{ Label = 'a git working copy'; Folder = 'repo\src\BootTime'; Current = '1.0.0' }
        @{ Label = 'a version folder of another version'; Folder = 'BootTime\1.0.0'; Current = '1.1.0' }
        @{ Label = 'a version folder of another module'; Folder = 'Other\1.0.0'; Current = '1.0.0' }
    ) {
        $base = Join-Path $root $Folder

        $out = Invoke-Update -ModuleBase "$base\" -CurrentVersion $Current

        $out.Lines | Should -Be @($T.UpdNotInstalled -f $base)
        $out.Stray | Should -BeNullOrEmpty
        Should -Invoke Invoke-RestMethod -ModuleName BootTime -Times 0 -Exactly
    }

    It 'warns when it cannot get the latest release' {
        Mock -ModuleName BootTime -CommandName Invoke-RestMethod -MockWith { throw 'offline' }

        $out = Invoke-Update -ModuleBase $running

        $out.Warnings | Should -Be @($T.UpdCheckFailed -f 'offline')
        $out.Stray | Should -BeNullOrEmpty
        $running | Should -Exist
        $older | Should -Exist
    }

    It 'warns when the latest release has no version in its tag' {
        Mock -ModuleName BootTime -CommandName Invoke-RestMethod -MockWith { [pscustomobject]@{ tag_name = 'nightly'; zipball_url = 'https://example.invalid/zip' } }

        $out = Invoke-Update -ModuleBase $running

        $out.Warnings | Should -Be @($T.UpdBadTag -f 'nightly')
        Should -Invoke Invoke-WebRequest -ModuleName BootTime -Times 0 -Exactly
    }

    It 'changes nothing when the latest release <Tag> is not newer than 1.0.0' -ForEach @(
        @{ Tag = 'v1.0.0'; Version = '1.0.0' }
        @{ Tag = 'v0.5.0'; Version = '0.5.0' }
    ) {
        Mock -ModuleName BootTime -CommandName Invoke-RestMethod -MockWith { [pscustomobject]@{ tag_name = $Tag; zipball_url = 'https://example.invalid/zip' } }

        $out = Invoke-Update -ModuleBase $running

        $out.Lines | Should -Contain ($T.UpdUpToDate -f '1.0.0', $Version)
        $out.Warnings | Should -BeNullOrEmpty
        $out.Stray | Should -BeNullOrEmpty
        Should -Invoke Invoke-WebRequest -ModuleName BootTime -Times 0 -Exactly
        $running | Should -Exist
        $older | Should -Exist
    }

    Context 'a newer release' {
        It 'installs only the module, removes the older versions and returns the new manifest' {
            Build-ReleaseArchive -Path $archive -Version '2.0.0'
            $null = New-Item -Path (Join-Path $root 'BootTime\notes') -ItemType Directory
            $workBefore = @(Get-UpdateWorkFolder)

            $out = Invoke-Update -ModuleBase $running

            $out.Lines | Should -Be @(($T.UpdChecking -f 'uGoSPA/BootTime'), ($T.UpdDownloading -f '2.0.0'), ($T.UpdDone -f '1.0.0', '2.0.0'))
            $out.Warnings | Should -BeNullOrEmpty
            $out.Stray | Should -Be @(Join-Path $target 'BootTime.psd1')
            Join-Path $target 'BootTime.psd1' | Should -Exist
            Join-Path $target 'en-US\BootTime.Resources.psd1' | Should -Exist
            Join-Path $target 'README.md' | Should -Not -Exist
            $running | Should -Not -Exist
            $older | Should -Not -Exist
            Join-Path $root 'BootTime\notes' | Should -Exist
            Get-UpdateWorkFolder | Where-Object { $_ -notin $workBefore } | Should -BeNullOrEmpty
            Should -Invoke Invoke-WebRequest -ModuleName BootTime -Times 1 -Exactly -ParameterFilter { $Uri -eq 'https://example.invalid/zip' }
        }

        It 'replaces a folder of the new version that is already there' {
            Build-ReleaseArchive -Path $archive -Version '2.0.0'
            $null = New-Item -Path (Join-Path $target 'leftover.txt') -ItemType File -Force

            $out = Invoke-Update -ModuleBase $running

            $out.Warnings | Should -BeNullOrEmpty
            Join-Path $target 'BootTime.psd1' | Should -Exist
            Join-Path $target 'leftover.txt' | Should -Not -Exist
        }

        It 'warns about an old version it cannot remove and still reports the update' {
            Build-ReleaseArchive -Path $archive -Version '2.0.0'
            $removeItem = Get-Command -Name Remove-Item -CommandType Cmdlet
            Mock -ModuleName BootTime -CommandName Remove-Item -MockWith { & $removeItem @PesterBoundParameters }
            Mock -ModuleName BootTime -CommandName Remove-Item -ParameterFilter { $Path -like '*\0.9.0' } -MockWith { throw 'in use' }

            $out = Invoke-Update -ModuleBase $running

            $out.Warnings | Should -Be @($T.UpdOldLeft -f $older, 'in use')
            $out.Lines | Should -Contain ($T.UpdDone -f '1.0.0', '2.0.0')
            $out.Stray | Should -Be @(Join-Path $target 'BootTime.psd1')
            $running | Should -Not -Exist
        }
    }

    Context 'a failed update keeps the running version' {
        It 'when the release does not contain that version: <Label>' -ForEach @(
            @{ Label = 'another version'; Splat = @{ Version = '2.0.1' } }
            @{ Label = 'no module'; Splat = @{ Version = '2.0.0'; NoModule = $true } }
        ) {
            Build-ReleaseArchive -Path $archive @Splat
            $workBefore = @(Get-UpdateWorkFolder)

            $out = Invoke-Update -ModuleBase $running

            $out.Warnings | Should -Be @($T.UpdFailed -f ($T.UpdBadPackage -f 'v2.0.0', '2.0.0'), '1.0.0')
            $out.Stray | Should -BeNullOrEmpty
            $target | Should -Not -Exist
            $running | Should -Exist
            $older | Should -Exist
            Get-UpdateWorkFolder | Where-Object { $_ -notin $workBefore } | Should -BeNullOrEmpty
        }

        It 'when the download fails' {
            Mock -ModuleName BootTime -CommandName Invoke-WebRequest -MockWith { throw 'timeout' }

            $out = Invoke-Update -ModuleBase $running

            $out.Warnings | Should -Be @($T.UpdFailed -f 'timeout', '1.0.0')
            $target | Should -Not -Exist
            $running | Should -Exist
            $older | Should -Exist
        }

        It 'and removes what it had copied when copying fails' {
            Build-ReleaseArchive -Path $archive -Version '2.0.0'
            Mock -ModuleName BootTime -CommandName Copy-Item -MockWith { $null = New-Item -Path $Destination -ItemType Directory; throw 'disk full' }

            $out = Invoke-Update -ModuleBase $running

            $out.Warnings | Should -Be @($T.UpdFailed -f 'disk full', '1.0.0')
            $target | Should -Not -Exist
            $running | Should -Exist
            $older | Should -Exist
        }
    }
}
