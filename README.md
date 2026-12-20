# BootTime

[中文说明](README.zh-CN.md)

`boottime` is a PowerShell 7 command that shows how long Windows took to boot. It reads the timings Windows
already records for its own boot performance diagnostics, so there is nothing to install as a service and
nothing runs at startup.

```text
PS> boottime -c 3 -a 5
Current boot started: 2026-12-20 01:32:20
Last BIOS time: 3.0 s

Boot start       To desktop (s) After desktop (s) Total (s) Startup apps
----------       -------------- ----------------- --------- ------------
2026-12-20 01:32           27.0              48.2      75.2            6
2026-12-20 01:13           27.2              26.3      53.5            7
2026-12-20 00:17           31.3              27.5      58.8            6
Average (last 5)           29.3              34.1      63.3          6.6
```

- The latest boot, the last *N* boots, and/or the average of the last *N* boots.
- `-v` lists each boot's startup items, split into **before** and **after the desktop appeared**.
- English or Chinese output, picked from the Windows display language.
- Read-only: it only reads event logs, one registry value and one CIM property.

## Contents

- [Requirements](#requirements)
- [Installation](#installation)
- [Usage](#usage)
- [Reading the output](#reading-the-output)
- [How it works](#how-it-works)
- [Limitations](#limitations)
- [Development](#development)

## Requirements

- Windows 10 or 11.
- PowerShell 7.0 or newer (`pwsh`). Windows PowerShell 5.1 is not supported.
- Read access to the event log `Microsoft-Windows-Diagnostics-Performance/Operational`.

  By default only administrators and system accounts can read this log, so in a normal (non-elevated)
  window `boottime` warns that it cannot read the boot records. Either run it as administrator, or grant
  your account read-only access once from an **elevated** PowerShell window:

  ```powershell
  $log  = 'Microsoft-Windows-Diagnostics-Performance/Operational'
  $sid  = 'S-1-5-21-...'   # the account that will run boottime; get it with: whoami /user
  $sddl = (Get-WinEvent -ListLog $log).SecurityDescriptor
  $sddl | Set-Content "$HOME\boottime-log-acl-backup.txt"   # keep this to undo the change
  wevtutil sl $log "/ca:$sddl(A;;0x1;;;$sid)"
  ```

  `0x1` is read-only. To undo, put the saved descriptor back, again from an elevated window:

  ```powershell
  wevtutil sl Microsoft-Windows-Diagnostics-Performance/Operational "/ca:$(Get-Content "$HOME\boottime-log-acl-backup.txt")"
  ```

  The other log used, `Microsoft-Windows-Shell-Core/Operational` (only for `-v`), is readable by
  interactive users by default.

## Installation

Choose **one** of the two ways. Using both at once loads two copies of the module, and whichever loads last
wins.

### A. Install as a regular module

```powershell
pwsh -NoProfile -File ./build.ps1 Install
```

This copies `src/BootTime` to your user module folder (`<Documents>\PowerShell\Modules\BootTime\<version>`).
In any new PowerShell 7 window `boottime` then just works: PowerShell loads the module automatically the
first time you use the command. Remove it with `./build.ps1 Uninstall`.

### B. Load it from the working copy (for development)

Add this line to your PowerShell profile (`notepad $PROFILE`):

```powershell
Import-Module 'E:\OneDrive\Projects\boottime\src\BootTime\BootTime.psd1'
```

Every new window then uses the current source, so changes take effect without reinstalling.

## Usage

```text
Get-BootTime [[-Count] <int>] [-Average <int>] [-Help] [-Verbose]
```

`boottime` is an alias of `Get-BootTime`.

| Option | Short | Meaning |
| --- | --- | --- |
| `-Count N` | `-c` | List the most recent *N* boots (1–1000). Default: 1. |
| `-Average N` | `-a` | Add a row with the average of the most recent *N* boots (1–1000). Without `-Count`, only the average row is shown. |
| `-Verbose` | `-v` | Also list each listed boot's startup items, before and after the desktop appeared. |
| `-Help` | `-h` | Print a short usage summary in the output language and exit. |

```powershell
boottime                # the latest boot
boottime -c 5           # the last 5 boots
boottime -a 10          # the average of the last 10 boots only
boottime -c 5 -a 10     # the last 5 boots plus the average of the last 10
boottime -v             # the latest boot and its startup items
boottime -c 3 -v        # the last 3 boots, each with its startup items
Get-Help Get-BootTime -Full
```

The output language follows the Windows display language: Chinese for any `zh-*` language, English for
everything else.

## Reading the output

### Header

| Line | Source |
| --- | --- |
| Current boot started | `Win32_OperatingSystem.LastBootUpTime`. |
| Last BIOS time | Firmware (BIOS/UEFI POST) time of the last boot, from `FwPOSTTime` under `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Power`. This is the "Last BIOS time" in Task Manager. The line is omitted when Windows did not record it. |
| Note: the record for the current boot has not been written yet | Windows writes a boot's record only after the boot finished and the system went idle. Until then, the table starts with the previous boot. |

### Columns

| Column | Event 100 field | Meaning |
| --- | --- | --- |
| Boot start | `BootStartTime` | When the boot started (kernel start, after the firmware). |
| To desktop (s) | `MainPathBootTime` | From the boot start until the desktop appeared. Add the BIOS time to get roughly the time from pressing the power button to the desktop. |
| After desktop (s) | `BootPostBootTime` | From the desktop appearing until the system settled to idle (startup apps and services finishing). |
| Total (s) | `BootTime` | The two above added together. |
| Startup apps | `BootNumStartupApps` | How many logon startup apps Windows counted. Windows keeps no list, so this can differ from the commands shown by `-v`. |

The average row averages each column over the selected boots. If fewer boots are recorded than requested, a
note says how many were used.

### Startup items (`-v`)

Each boot gets three sections, split at the moment the desktop appeared (boot start + time to desktop):

```text
> 2026-12-20 01:32 boot (desktop appeared at 01:32:47)
[Before the desktop appeared]
Commands launched from logon Run registry keys:
  None. Run-key commands are launched by the desktop shell after the desktop has appeared.
System components that slowed startup (drivers, services, policy, etc.; Windows boot performance events):

Type    Name                    Total (s) Delay (s)
----    ----                    --------- ---------
Driver  Vanguard (vgk.sys)            3.0       1.5
Service Print Spooler (Spooler)       2.4       1.2

[After the desktop appeared]
Commands launched from logon Run registry keys (the 01:32:46 logon):

Command                                                            After desktop (s) Took (s)
-------                                                            ----------------- --------
C:\Program Files\Realtek\Audio\RtkAudUService64.exe -background                  0.1      0.3
vgtray.exe                                                                       0.6      0.3

[Cannot tell before or after]
Apps that slowed startup (Windows records no start time for them, so it cannot tell whether they ran before or after the desktop appeared):

Type                Name                                                 Total (s) Delay (s)
----                ----                                                 --------- ---------
App                 Microsoft Defender Antimalware Service (MsMpEng.exe)      45.1      40.1
Background prefetch BgPrefetch                                                 9.0       8.0
```

- **Run-key commands** are the programs started from the `Run`/`RunOnce` registry keys at logon. *After
  desktop* is how many seconds after the desktop appeared the command was started; *Took* is how long the
  logon process took to launch it, not how long until the app was ready. *Took* shows `?` when the log has
  no matching "command finished" event.
- **Slowdown items** are the components Windows itself reported as slowing the boot. *Total* is how long the
  item took; *Delay* is how much it slowed the boot. Drivers, services, core system initialization,
  prefetching, policy, devices and the session manager run before the desktop. Windows records no start
  time for apps and background prefetching, so they get their own section. An app listed there may simply
  have been busy at the same time as the boot (for example a virus scan or an editor's search process); it
  is not necessarily a startup item.
- The command lists come only from the `Run`/`RunOnce` registry key events. Apps started by scheduled tasks
  or as services never appear there. Startup-folder shortcuts were not tested.
- When the logs cannot prove which commands belong to a boot, the section says why (the log was cleared or
  has rolled past that boot, the boot logon was another account, several logons happened at once, and so
  on) instead of claiming there were none.

## How it works

| Data | Source |
| --- | --- |
| Boot timings | `Microsoft-Windows-Diagnostics-Performance/Operational`, event 100 |
| Slowdown items | the same log, events 101–110 (app, driver, service, core system, prefetch, background prefetch, machine policy, user policy, device, session manager) |
| Logon anchor | `Microsoft-Windows-Shell-Core/Operational`, event 62170 with task `AllLogonTasks` |
| Run-key commands | the same log, events 9707 (command started) and 9708 (command finished); 9705/9706 mark the start and end of Run-key processing and are ignored |
| Boot start, BIOS time, current user | `Win32_OperatingSystem`, the `FwPOSTTime` registry value, the current Windows identity |

To attribute Run-key commands to a boot, `-v` first finds **the boot logon**. That is the 62170 event that
Explorer writes once per logon, between the boot start and *desktop + logon wait + 30 s*. Only that logon's
events count: same account, from that logon until the account's next logon or the next boot. The
32-bit helper process that launches `WOW6432Node` entries is included up to 30 s after the main process's
last event. Sign-outs/ins and user switches later in the same boot are therefore not counted, only
mentioned. All of this is in
[Resolve-BtStartup.ps1](src/BootTime/Private/Resolve-BtStartup.ps1).

## Limitations

- **Log retention.** Both logs are 1 MB ring buffers, so how far back they reach depends on how busy they
  are. On the development PC the Diagnostics-Performance log held about seven months of boots (324), but the
  much busier Shell-Core log only about three days. `-c` and `-a` can use every boot still in the first log;
  `-v` cannot list commands for boots older than the Shell-Core log and says so.
- **Placement by type.** Windows stores the slowdown items without start times, so they are placed before
  or after the desktop by their type, not by measuring them against the desktop moment.
- **Display width of Chinese text.** Tables are aligned by character count. Chinese characters are
  double-width in most consoles, so Chinese tables can look slightly misaligned.

## Development

### Project layout

```text
boottime/
├── build.ps1                     Build script: Bootstrap, Analyze, Test, Check, Install, Uninstall, Clean
├── PSScriptAnalyzerSettings.psd1 Lint rules (used by build.ps1 and VS Code)
├── src/BootTime/
│   ├── BootTime.psd1             Module manifest
│   ├── BootTime.psm1             Loads Private/ then Public/, strict mode on
│   ├── Public/Get-BootTime.ps1   The command (help, parameters, output)
│   ├── Private/                  One function per file: reading, parsing, attribution, table output
│   ├── en-US/                    English text
│   └── zh-CN/                    Chinese text
└── tests/
    ├── Fixtures/
    │   ├── FakeEventLog.ps1      Builds fake event records and a fake Get-WinEvent
    │   └── Scenarios.ps1         26 named fake "worlds" (boot histories, logons, damaged logs, ...)
    ├── Harness/Show-Scenario.ps1 Runs the real command against a scenario, for review by eye
    ├── TestHelpers.ps1           Shared Pester helpers (run a scenario, capture output, find sections)
    ├── Unit/                     Tests for the private functions
    └── Scenarios/                End-to-end tests of Get-BootTime on every scenario, in both languages
```

Nothing in `src` reads the system directly except four small seams, and the tests replace each of them:
`Get-WinEvent`, `Get-BtLastBootTime`, `Get-BtFirmwareTime` and `Get-BtCurrentUserSid`.

### Prerequisites

- PowerShell 7.
- [Pester](https://pester.dev) 6 and [PSScriptAnalyzer](https://github.com/PowerShell/PSScriptAnalyzer). Install both for the current user with:

  ```powershell
  pwsh -NoProfile -File ./build.ps1 Bootstrap
  ```

Windows includes Pester 3.4, which cannot run these tests. Run the build in a new session (`pwsh -NoProfile`)
so the old version is not loaded first. If it is, the build stops and says so.

### Build tasks

```powershell
pwsh -NoProfile -File ./build.ps1                    # Check: Analyze + Test (default)
pwsh -NoProfile -File ./build.ps1 Analyze            # manifest check + PSScriptAnalyzer
pwsh -NoProfile -File ./build.ps1 Test -Output Detailed
pwsh -NoProfile -File ./build.ps1 Check, Install
pwsh -NoProfile -File ./build.ps1 Clean              # delete out/
```

- **Analyze** checks the manifest, checks that `FunctionsToExport` matches the files in `Public/`, and runs
  PSScriptAnalyzer on `src`, `tests` and `build.ps1`. Any finding fails the build.
- **Test** runs every test with code coverage and writes `out/testResults.xml` (NUnit) and
  `out/coverage.xml` (JaCoCo). The build fails on any failed test or when coverage drops below 95 %.

### Tests

- `tests/Unit`: the private functions in isolation (event parsing, command pairing, boot/logon attribution,
  averages, table and section output, resource files).
- `tests/Scenarios`: `Get-BootTime` end to end on each fake world, in both English and Chinese. The
  expected text comes from the resource files, so the tests check logic and layout without hard-coding a
  translation.

Run one file while working on it:

```powershell
pwsh -NoProfile -Command "Import-Module Pester -MinimumVersion 6.0; Invoke-Pester ./tests/Unit/Resolve-BtStartup.Tests.ps1 -Output Detailed"
```

### Harness: see the real output for a scenario

```powershell
./tests/Harness/Show-Scenario.ps1 -List                                  # list the scenarios
./tests/Harness/Show-Scenario.ps1 typical                                # as shown in your language
./tests/Harness/Show-Scenario.ps1 typical -Culture zh-CN
./tests/Harness/Show-Scenario.ps1 history -Arguments @{ Count = 3; Average = 5 }
```

The harness imports the module from `src`, swaps the four seams for fakes that answer from the scenario,
and prints the command's real colored output. Afterwards it unloads the module and re-imports a BootTime
that was loaded before.

To add a scenario, add an entry to `Get-BtScenario` in
[tests/Fixtures/Scenarios.ps1](tests/Fixtures/Scenarios.ps1). The scenario tests pick it up
automatically and check, in both languages, that it writes nothing but host output and no unexpected
warnings, and that a `-Verbose` scenario ends with the footnote. Add specific assertions to
[tests/Scenarios/Get-BootTime.Tests.ps1](tests/Scenarios/Get-BootTime.Tests.ps1).

### Text and languages

All user-visible text is in `src/BootTime/<culture>/BootTime.Resources.psd1`. The two files must have the
same keys, and the same `{n}` placeholders in each string; the tests check this. `Get-BtText` maps any `zh*`
culture to `zh-CN` and everything else to `en-US`. To add a language, add a resource folder and extend that
mapping.

### Conventions

- One function per file, named after the function; private helpers use the `Bt` noun prefix.
- PowerShell files are UTF-8 **with BOM** and CRLF line endings. Without the BOM, Windows PowerShell reads
  the Chinese text as ANSI, and PSScriptAnalyzer flags it (`PSUseBOMForUnicodeEncodedFile`).
  `.editorconfig`, `.gitattributes` and `.vscode/settings.json` keep it that way.
- The module runs under `Set-StrictMode -Version 3.0`.
- `Write-Host` is deliberate: the command is a colored console report, not a pipeline producer. That is why
  `PSAvoidUsingWriteHost` is turned off.

See [CHANGELOG.md](CHANGELOG.md) for the version history.
