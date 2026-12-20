function Resolve-BtStartup {
    <#
    .SYNOPSIS
    Works out which Run-key commands belong to one boot, split at the moment the desktop appeared.
    .DESCRIPTION
    Returns @{ Pre = <part>; Post = <part> }. Each part is a hashtable whose State is 'Ok' (with Commands)
    or a reason why the commands cannot be established:
      LogUnreadable  the Shell-Core log could not be read
      NoBoot         the boot record has no start time
      OutOfRange     the boot is older than the oldest Shell-Core event (the log wraps)
      NoSession      no logon anchor near the moment the desktop appeared
      LateOnly       (Post) only a later logon exists for this boot (sign-out/in or user switch)
      Ambiguous      (Post) several logons near the moment the desktop appeared
      OtherUser      (Post) the boot logon belongs to another account

    Logon anchor: Shell-Core event 62170 with TaskName AllLogonTasks, written once per logon by that logon's
    Explorer process, measured to land 3 s before to 1 s after the desktop appeared. Only anchors after the
    boot start and no later than desktop + logon wait + Slack seconds count as the boot logon. Without an
    anchor the log does not prove it covers this logon, so no "none" verdict is given.

    Pre: commands that started between the boot start and the desktop (usually none; the desktop shell
    starts Run-key commands after the desktop appears).
    Post: not a time window up to the next boot (that would wrongly include later sign-outs/ins and other
    users), but only the boot logon: the same account's Run/RunOnce events written by that Explorer process,
    plus events up to Grace seconds after its last one (the 32-bit helper process), until that account's next
    logon.
    #>
    [CmdletBinding()]
    [OutputType([hashtable])]
    param(
        [Parameter(Mandatory)]
        [object]$Record,

        [Parameter(Mandatory)]
        [datetime]$NextBoot,

        [AllowEmptyCollection()]
        [object[]]$Anchor = @(),

        [AllowEmptyCollection()]
        [object[]]$RunEvent = @(),

        [bool]$ShellReadable,

        [AllowNull()]
        [object]$ShellOldest,

        [string]$UserSid,

        [double]$Slack = 30,

        [double]$Grace = 30
    )

    $failed = { param($state) @{ Pre = @{ State = $state }; Post = @{ State = $state } } }
    if (-not $ShellReadable) { return & $failed 'LogUnreadable' }
    if (-not $Record.StartKnown) { return & $failed 'NoBoot' }
    if ($null -eq $ShellOldest -or $Record.Start -lt $ShellOldest) { return & $failed 'OutOfRange' }

    $desktop = $Record.Start.AddSeconds($Record.Main)
    $inBoot = @($Anchor | Where-Object { $_.Time -ge $Record.Start -and $_.Time -lt $NextBoot })
    $latest = $desktop.AddSeconds($Record.Wait + $Slack)
    $own = @($inBoot | Where-Object { $_.Time -le $latest })

    if ($own.Count -eq 0) {
        $pre = @{ State = 'NoSession' }
    }
    else {
        $bootEvents = @($RunEvent | Where-Object { $_.Time -ge $Record.Start -and $_.Time -lt $NextBoot })
        $pre = @{ State = 'Ok'; Commands = @(Get-BtRunCommand -ShellEvent $bootEvents -From $Record.Start -To $desktop) }
    }

    if ($own.Count -gt 1) {
        $post = @{ State = 'Ambiguous'; Times = @($own | ForEach-Object { $_.Time }) }
    }
    elseif ($own.Count -eq 0) {
        if ($inBoot.Count -gt 0) { $post = @{ State = 'LateOnly'; At = $inBoot[0].Time } }
        else { $post = @{ State = 'NoSession' } }
    }
    elseif ($own[0].Sid -ne $UserSid) {
        $post = @{ State = 'OtherUser'; At = $own[0].Time }
    }
    else {
        $logon = $own[0]
        $end = $NextBoot
        $following = $Anchor | Where-Object { $_.Sid -eq $logon.Sid -and $_.Time -gt $logon.Time } | Select-Object -First 1
        if ($following -and $following.Time -lt $end) { $end = $following.Time }
        $mine = @($RunEvent | Where-Object { $_.Sid -eq $logon.Sid -and $_.Time -ge $logon.Time -and $_.Time -lt $end })
        $lastMain = $mine | Where-Object { $_.ProcId -eq $logon.ProcId } | Select-Object -Last 1
        $commands = @()
        if ($lastMain) {
            $cut = $lastMain.Time.AddSeconds($Grace)
            $commands = @(Get-BtRunCommand -ShellEvent @($mine | Where-Object { $_.Time -le $cut }) -From $desktop -To ([datetime]::MaxValue))
        }
        $post = @{ State = 'Ok'; At = $logon.Time; Later = $inBoot.Count - 1; Commands = $commands }
    }

    @{ Pre = $pre; Post = $post }
}
