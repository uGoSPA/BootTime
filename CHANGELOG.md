# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## 2.0.1 - 2026-12-21

### Changed

- Replace the standard MIT License with MIT + NO CLAUDE License (MITNC-1.0), which excludes Anthropic,
  PBC and its affiliates from the license grant.

## 2.0.0 - 2026-12-20

### Added

- `-Update`: upgrades an installed BootTime to the latest release on GitHub. It downloads the release's
  source archive, installs the module next to the running version, removes the older installed versions and
  switches the current window to the new version. A failed download or a bad package leaves the running
  version in place. A copy that is not installed in a module folder, such as a clone, is left alone.

### Changed

- `-Help` has a new layout, modeled on `nvm --help`: a usage line, the version and a one-line description,
  then `Flags`, `Maintenance` (`-Update`) and `Columns`, and at the end the project link. The separate
  version line (`HelpVersion`) is gone.
- `-Count`, `-Average` and `-v` belong to the default parameter set, and `-Update` to its own, so `-Update`
  cannot be combined with them (PowerShell reports `AmbiguousParameterSet`). Existing commands are unaffected.
- README: upgrading is now `boottime -Update`; `git pull` with `./build.ps1 Update` remains for a clone.

## 1.2.0 - 2026-12-20

### Added

- `-Version`: prints the BootTime version (for example `boottime version 1.2.0`) and exits without reading
  any log. `-Help` takes precedence when both are given.
- `-Help` shows the version in a line under its title, and lists `boottime -Version` among the usages.

### Changed

- `-v` is now declared by the command itself (a hidden `-V` switch that does the same as `-Verbose`). Before,
  it reached `-Verbose` only as an abbreviation, and once `-Version` existed PowerShell would have read it as
  `-Version`. `-Verbose` itself is unchanged.
- README: the syntax line shows that `-Average` can also be given by position, as it always could.

## 1.1.1 - 2026-12-20

### Added

- MIT license (`LICENSE`). The project is published at https://github.com/uGoSPA/BootTime.
- The module manifest links to the project and the license (`ProjectUri`, `LicenseUri`).

### Changed

- The manifest copyright no longer says "All rights reserved", since the code is now under the MIT License.
- README: installation starts with `git clone`, and upgrading is `git pull` followed by `./build.ps1 Update`.

## 1.1.0 - 2026-12-20

### Added

- `build.ps1 Update`: upgrades the installed module to the version in `src` and removes the older installed
  versions. It does nothing when that version is already installed, says to run Install when nothing is
  installed, and refuses to downgrade when a newer version is installed.

## 1.0.1 - 2026-12-20

### Changed

- README: the only documented installation is `build.ps1 Install`; loading the module from the working copy
  in the PowerShell profile is no longer described.
- The test documentation (layout, running tests, the scenario harness, adding a scenario) moved from the
  README to `tests/README.md` and `tests/README.zh-CN.md`.

## 1.0.0 - 2026-12-20

First release as a module. Before this, `boottime` was a single script dot-sourced from the PowerShell
profile. This release produces the same console output as that script, verified on real boot records in
English and Chinese.

### Added

- `Get-BootTime` command with the alias `boottime`.
  - `-Count`/`-c`: list the most recent N boots (1–1000, default 1).
  - `-Average`/`-a`: add the average of the most recent N boots. Without `-Count`, only the average is shown.
  - `-Verbose`/`-v`: list each boot's startup items before and after the desktop appeared. That covers the
    logon Run-key commands of the boot logon and the boot slowdown items Windows reported. When the logs
    cannot establish the commands, the reason is shown.
  - `-Help`/`-h`: short localized usage.
  - Comment-based help (`Get-Help Get-BootTime -Full`).
- English and Chinese output, chosen from the Windows display language.
- Pester 6 test suite: 114 unit tests and 143 end-to-end tests over 26 fake event-log scenarios in both
  languages. Code coverage is 99 %; the build requires 95 %.
- `tests/Harness/Show-Scenario.ps1` to view the real output for any scenario without touching the real
  logs.
- `build.ps1` with Bootstrap, Analyze (manifest check and PSScriptAnalyzer), Test (NUnit results and
  JaCoCo coverage in `out/`), Check, Install, Uninstall and Clean tasks.
- README in English and Chinese.
