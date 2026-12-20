# BootTime tests

[中文说明](README.zh-CN.md) · [Back to the project README](../README.md)

The tests run `Get-BootTime` against fake event logs, so they never read the real logs, the registry or CIM,
and give the same results on any machine.

## Layout

```text
tests/
├── Fixtures/
│   ├── FakeEventLog.ps1      Builds fake event records and a fake Get-WinEvent
│   └── Scenarios.ps1         26 named fake "worlds" (boot histories, logons, damaged logs, ...)
├── Harness/Show-Scenario.ps1 Runs the real command against a scenario, for review by eye
├── TestHelpers.ps1           Shared Pester helpers (run a scenario, capture output, find sections)
├── Unit/                     Tests for the private functions
│   ├── Get-BtRunCommand.Tests.ps1
│   ├── Output.Tests.ps1
│   ├── Parsing.Tests.ps1
│   ├── Resolve-BtStartup.Tests.ps1
│   ├── Resources.Tests.ps1
│   ├── SystemAccess.Tests.ps1
│   └── Update.Tests.ps1
└── Scenarios/
    └── Get-BootTime.Tests.ps1 End-to-end tests of Get-BootTime on every scenario, in both languages
```

- `Unit`: the private functions in isolation (event parsing, command pairing, boot/logon attribution,
  averages, table and section output, resource files, the `-Update` download and install).
- `Scenarios`: `Get-BootTime` end to end on each fake world, in both English and Chinese. The expected text
  comes from the resource files, so the tests check logic and layout without hard-coding a translation.

Nothing in `src` reads the system directly except four small seams, and the tests replace each of them:
`Get-WinEvent`, `Get-BtLastBootTime`, `Get-BtFirmwareTime` and `Get-BtCurrentUserSid`. `-Update` is the
only code that goes online; its tests mock `Invoke-RestMethod` and `Invoke-WebRequest` and install into a
temporary folder (`$TestDrive`), so no test touches the network or the real module folder.

## Running the tests

The tests need Pester 6. Install it (and PSScriptAnalyzer) with `pwsh -NoProfile -File ./build.ps1 Bootstrap`
from the repository root. Windows includes Pester 3.4, which cannot run these tests, so run them in a new
session started with `pwsh -NoProfile`.

All tests, with code coverage (the build fails below 95 %):

```powershell
pwsh -NoProfile -File ./build.ps1 Test
pwsh -NoProfile -File ./build.ps1 Test -Output Detailed   # list every test
```

One file while working on it:

```powershell
pwsh -NoProfile -Command "Import-Module Pester -MinimumVersion 6.0; Invoke-Pester ./tests/Unit/Resolve-BtStartup.Tests.ps1 -Output Detailed"
```

## Harness: see the real output for a scenario

```powershell
./tests/Harness/Show-Scenario.ps1 -List                                  # list the scenarios
./tests/Harness/Show-Scenario.ps1 typical                                # as shown in your language
./tests/Harness/Show-Scenario.ps1 typical -Culture zh-CN
./tests/Harness/Show-Scenario.ps1 history -Arguments @{ Count = 3; Average = 5 }
```

The harness imports the module from `src`, swaps the four seams for fakes that answer from the scenario,
and prints the command's real colored output. Afterwards it unloads the module and re-imports a BootTime
that was loaded before.

## Adding a scenario

Add an entry to `Get-BtScenario` in [Fixtures/Scenarios.ps1](Fixtures/Scenarios.ps1). The scenario tests
pick it up automatically and check, in both languages, that it writes nothing but host output and no
unexpected warnings, and that a `-Verbose` scenario ends with the footnote. Add specific assertions to
[Scenarios/Get-BootTime.Tests.ps1](Scenarios/Get-BootTime.Tests.ps1).
