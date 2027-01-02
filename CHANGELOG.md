# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## 4.0.0-beta3 - 2027-01-02

### Changed

- **Startup Manager filter & advanced autoruns transitions (#31)**: Replaced the native checkbox
  with a WinUI 3 `win-switch`, added `.win-chip-enter`, `.win-list-transition`, and `.win-row-enter`
  animations (capped to the first 12 rows, respecting reduced motion), animated the scanning status
  pill, and dimmed the table smoothly while refreshing.

### Fixed

- **Transparency system-off hint only in On mode (#32)**: Restricted the Windows-transparency-off
  notice to `transparency === 'on' && systemAppearance?.transparency_enabled === false` wrapped in
  `CollapsibleSection` so **System** and **Off** modes stay quiet.
- **Hover icon micro-motion on custom buttons (#30)**: Added `shield-off` swing micro-motion and
  `data-icon-host="true"` to **Revoke Read-Only Access**, the active slowdown filter button, and
  modal action links.

## 4.0.0-beta2 - 2027-01-02

### Added

- **Opt-in Beta / Pre-release update channel (#29)**: Added a persistent `include_prereleases`
  preference (defaults to `false`) across `boottime-storage`, `boottime-core`, `boottime-win`,
  `boottime-app`, `boottime-cli` (`boottime update --prerelease`), Tauri IPC
  (`set_include_prereleases`), and Desktop Settings. Off keeps `/releases/latest`; on queries
  `/releases?per_page=20` (excluding drafts) and picks the highest SemVer release including
  pre-releases. **About** and **UpdateModal** show **Beta channel** / **Beta / Pre-release** badges.
- **Windows Transparency system-off hint**: Added an inline notice under **Settings → Visual
  Effects → Transparency Effects** when Windows's system Transparency Effects toggle is off
  (`EnableTransparency = 0`) and BootTime is set to `System` or `On`, explaining that native Mica
  requires the OS toggle and linking directly to Windows Visual Effects Settings.

## 4.0.0-beta1 - 2027-01-02

### Added

- **Custom Argus-style Fluent NSIS installer, updater, and uninstaller UI (#11)**: Replaced the
  stock MUI2 wizard with per-monitor DPI-aware custom Fluent pages (`packaging/nsis/installer-template.nsi`,
  `installer-ui.nsh`, `installer-locales.nsh`) featuring automatic Windows light/dark theme detection,
  Windows 11 DWM caption color matching, GDI+ rounded buttons, streamlined install/upgrade/progress/finish
  pages, and a custom uninstall confirmation page with checkboxes for removing user data and restoring
  the Event Log ACL (preserving silent `/S`, `/P /UPDATE /R`, `/DELETEAPPDATA`, and `/RESTOREACL` flags
  as well as the guarantee never to re-enable disabled Windows startup items).
- **Pre-release publishing support**: Updated `.github/workflows/release.yml` to mark tags containing
  `-` (such as `v4.0.0-beta1`) as GitHub Pre-releases automatically.

### Changed

- **Unified Settings card headers & redesigned Event Log ACL card (#28)**: Extracted shared
  `<SettingsCardHeader>` across **Local History Database**, **Diagnostic Logs**, **AI Access (MCP)**,
  and **Event Log Read-Only Access** with vertically stacked right-hand action columns; merged the
  mutually exclusive Grant/Revoke buttons into a single state-aware action button (plus an edge-case
  **Restore ACL Backup** secondary button when a backup remains while not granted), moved the ACL
  status pill next to the title, and consolidated backup/revoke info into a single bottom strip.

## 3.10.1 - 2027-01-01

### Fixed

- **Windows 11 standard Mica backdrop & WinUI 3 surface opacity (#27)**: Applied native Windows 11
  22H2+ standard Mica (`DWMSBT_MAINWINDOW`) directly on the UI thread via
  `DwmExtendFrameIntoClientArea(-1)` after disabling `tao`'s legacy `DwmEnableBlurBehindWindow`,
  syncing `DWMWA_USE_IMMERSIVE_DARK_MODE` (including live OS theme switches in `System` mode),
  setting explicit transparent `Color(0, 0, 0, 0)` background on WebView2/window so the sidebar no
  longer turns solid black, and tuning Mica surface/card opacity to match Windows 11 Settings.
- **Auto-hide scrollbar hover inversion (#26)**: Moved primary scrolling from the document viewport
  into `<main>` (`h-screen overflow-hidden` shell + `overflow-y-auto` content pane), removed the
  broken `:hover::-webkit-scrollbar-thumb` descendant rule, and implemented WinUI 3-style
  scroll-activity (`data-scrolling`) and edge-proximity (`data-scrollbar-hot`, LTR/RTL aware)
  tracking so auto-hidden scrollbars stay visible when hovered or dragged.
- **What's New feature card hover highlight (#25)**: Removed the static highlight on the first
  release-note card so all cards share a uniform resting state, and added Argus-style hover/focus
  accent borders, subtle tints, colored titles, and top-left accent bars.

## 3.10.0 - 2027-01-01

### Added

- **Multi-select boot type filter on Boot Time Trend chart (#24)**: Added an interactive boot-type
  filter bar (`All`, `Cold Boot`, `Fast Startup`, `Hibernate Resume` with live counts) above the
  Boot Time Trend chart in Overview. Filtering applies before the `Last 7` / `Last 12` / `All`
  window slice, with smart multi-select toggling and an empty-state reset action.
- **Windows visual effects alignment & Mica backdrop (#21)**: Added **Transparency & Mica**
  (`System / On / Off`) and **Scrollbar Display** (`System / Always Show / Auto-Hide`) controls in
  **Settings & AI**, backed by Windows registry detection (`EnableTransparency`,
  `DynamicScrollbars`) and native Windows 11 22H2+ Mica backdrop (`set_window_visual_effects`),
  plus a direct shortcut to Windows Visual Effects Settings
  (`ms-settings:easeofaccess-visualeffects`).
- **Live update progress bar in About page (#22)**: Shared `<UpdateProgressBanner>` between the
  update modal and **About → Software Updates** so downloading, verifying, and launching progress
  renders inline even after closing the modal.
- **Single-row folded What's New tabs & Argus-style release cards (#23)**: Folded version history
  tabs into a single `ResizeObserver`-measured row with a `More (N)` Fluent popover while pinning
  the current app version on row 1, and upgraded release notes into grouped count pills and
  staggered animated feature cards.

### Changed

- **Split Local History Database & Diagnostic Logs cards (#20)** and **balanced full-width Settings
  cards (#21)**: Separated History import/export and Diagnostic Logs export/open-folder into
  distinct cards in **Settings & AI**, and rebalanced Appearance / Visual Effects / ACL sections
  into unified full-width layouts.
- **Automated bilingual GitHub Release notes & README cleanup**: Added
  `.github/scripts/generate-release-notes.mjs` wired into `.github/workflows/release.yml` (and
  tested in CI) to extract `en-US` + `zh-CN` notes from `whatsNew.ts` with `CHANGELOG.md`
  fallback; removed redundant README commands already covered by `Makefile`.

### Fixed

- **Elevated History JSON import (#20)**: Replaced WebView2 `<input type="file">` with a native STA
  Win32 `IFileOpenDialog` (`pick_open_json_file`) and server-staged Tauri IPC commands
  (`pick_and_plan_history_import`, `apply_staged_history_import`, `clear_staged_history_import`)
  with bounded reads so History JSON import works reliably when running as administrator.
- **Windows PowerShell `make clean` compatibility**: Fixed GNU Make shell detection so
  `make clean` works natively in Windows PowerShell without requiring `sh.exe` on `PATH`.

## 3.9.0 - 2027-01-01

### Added

- **History JSON import with transactional conflict resolution (#9)**: Added lossless versioned
  `HistoryArchive` (`format_version: 1`, capturing full Shell-Core attributions and complete startup
  snapshots while remaining backward-compatible with legacy `<= v3.8.0` unversioned `v0` exports).
  Added **Import History JSON** with an interactive conflict resolution modal (**Keep Local Data** vs.
  **Overwrite Local**) in **Settings & AI**, Tauri IPC commands (`plan_history_import`,
  `apply_history_import`), and CLI `boottime import <file> [--on-conflict keep|overwrite] [--dry-run]`.
- **Argus-style Fluent GUI motion system (#10)**: Added a cohesive Windows 11 / Argus-inspired motion
  layer including a gliding sidebar active indicator, sliding `<SegmentedControl>` pills, elastic
  WinUI 3 ToggleSwitch thumbs, directional page transitions, smooth `<CollapsibleSection>` disclosure
  for dependent settings, animated chart bars & tooltips, and Web Animations icon micro-motions with
  RTL mirroring. Added an **Interface Animations** (`System / On / Off`) setting in **Settings & AI**
  synced with `prefers-reduced-motion`.

### Changed

- **Deepened core architecture (ADR-0006, ADR-0007)**: Extracted `boottime-app` as the shared
  application coordinator across Desktop, CLI, and MCP; upgraded SQLite ingestion to single-transaction
  batched sync; consolidated localization under `LocaleCatalog`; sealed the frontend `BootTimeClient`
  seam with precomputed `BootDetailDto.phases` and modular workflow hooks; extracted OS-agnostic
  `UpdateRunner` + `UpdateTransport`; and unified STA-isolated Win32 COM/Shell helpers and shared app
  data directory resolution.

## 3.8.0 - 2027-01-01

### Added

- **Keyboard shortcuts & mouse Back/Forward navigation (#5)**: Added `Ctrl+W` to close BootTime, `Esc`
  to minimize BootTime (respecting open modals and focused text inputs first), and an in-app navigation
  history stack supporting mouse Back/Forward side buttons (`XBUTTON1`/`XBUTTON2`) as well as
  `Alt+ArrowLeft` / `Alt+ArrowRight`.
- **Automatic Windows Settings sync (#18)**: Automatically re-syncs Windows Startup and Notification
  settings on window focus, visibility change, and while viewing Settings & AI so external toggles in
  Windows Settings reflect immediately without clicking Refresh.

### Changed

- **Cleaner Settings & About layouts (#18, #5)**: Removed redundant `Depends on startup check`,
  Hibernate task registration, and Settings `Auto-check on/off` badges; hid child notification rows
  while the parent post-boot startup check is disabled (updating ADR-0005); and split Architecture and
  Keyboard & Mouse Shortcuts into separate full-width cards on the About page.

### Fixed

- **Startup item timing correlation & Event 100 v2 phases (#4)**: Correlates Startup Manager and CLI
  `startup list` across the last 20 boots (matching Overview's slowdown ranking) so recurring Event
  101–103 slowdowns and Run-key launch durations remain visible even when the single latest boot had no
  slowdown or was a Hibernate Resume; derives `winlogon_init_ms` from Windows 10/11 Event 100 v2
  profile/logon fields; omits absent `shell_startup_ms` rows; and adds Observed column tooltips.
- **`Manage item` button feedback & auto-scroll focus (#4)**: Upgraded button hover/active styling in
  Overview's slowdown ranking and updated Startup Manager to clear conflicting filters and smoothly
  scroll the jumped-to item into view with a clearer highlight.

## 3.7.2 - 2027-01-01

### Added

- **Supplementary degradation reason for Degraded boots (#19)**: Parses Windows Event 100/300 degradation
  metadata (`BootDegradationDelta`, `BootIsStepDegradation`, `BootIsGradualDegradation`,
  `BootIsRootCauseIdentified`), persists and enriches it in SQLite, and explains why Windows flagged a
  boot as Degraded against its rolling baseline of preceding boots (not all-time max) across the Boot
  Trend Chart tooltip & legend, the Waterfall view InfoBar banner, CLI `phases` / verbose summary, and
  MCP JSON responses.

### Fixed

- **Boot Trend Chart hover hit-testing & cursor-following tooltip (#16)**: Expanded each bar's hover and
  click target to the full contiguous vertical column of the plot area (zero horizontal gaps, covering
  empty space above short bars next to tall outliers), eliminating inter-bar flicker, and changed the
  hover popover to follow the cursor smoothly with automatic edge clamping.
- **MainPath vs PostBoot visual distinction across all themes (#17)**: Paired every accent preset and
  Windows 11 system accent (including neutral Gray and Cyan) with a high-contrast secondary PostBoot hue,
  added a subtle diagonal hatch overlay with a 1 px segment split, removed mismatched legend/bar opacity
  overrides, and replaced flat legend dots with 2-tier stacked-bar icons showing lower vs upper placement.

## 3.7.1 - 2027-01-01

### Added

- **Cross-platform `Makefile`**: Added a root `Makefile` wrapping common development, verification,
  release build, and artifact cleanup workflows (`make ci`, `make build`, `make clean`, `make distclean`).

### Fixed

- **Disabled default desktop context menu (#12)**: Suppressed the WebView2 default browser right-click
  context menu across non-editable UI chrome while keeping standard edit menus inside text inputs and
  textareas.
- **Prevented Boot Trend Chart X-axis date label overlap (#13)**: Added adaptive X-axis tick planning
  that switches from per-boot `MM/DD` labels to thinned daily, weekly, monthly (`YYYY/MM`), or yearly
  (`YYYY`) ticks with guaranteed spacing and responsive bar/dot sizing when viewing `All` boot records.

## 3.7.0 - 2026-12-31

### Added

- **Fast Startup & Hibernate Resume recording (#14, #15)**: Reads `Diagnostics-Performance` Event 300 and
  `Power-Troubleshooter` Event 1, correlates strictly with `Kernel-Boot` Event 27 (`BootType = 1` Fast
  Startup, `BootType = 2` Hibernate Resume) and Event 30 firmware handoff while excluding ordinary sleep/wake
  cycles, stores dedicated resume phase metrics (`hiber_read_ms`, `resume_devices_ms`, `bios_init_ms`,
  `driver_init_ms`, `wake_duration_ms`), renders them in the desktop waterfall chart, and keeps Fast Startup
  Shell-Core Run-key attribution intact.
- **Optional Hibernate Resume briefing notifications (#14)**: Adds an opt-in **Hibernate Resume Briefing**
  setting (GUI toggle + `boottime background enable-hibernate-notify` / `disable-hibernate-notify`) backed by
  a non-elevated Windows Scheduled Task (`BootTime Hibernate Resume`, triggered by `Power-Troubleshooter`
  Event 1 → `BootTime.exe --post-resume`), synchronized in lockstep with the parent Startup Task toggle and
  cleaned up automatically on uninstall.

### Fixed

- **Fast Startup current-boot anchor & notifications (#15)**: Uses the latest `Kernel-Boot` Event 27 as the
  effective current boot timestamp whenever it is newer than `Win32_OperatingSystem.LastBootUpTime`, so Fast
  Startup cycles surface as pending and deliver post-boot Toast briefings instead of being skipped.

### Removed

- **Legacy PowerShell 7 v2 module**: Removed `src/BootTime/`, `tests/`, `build.ps1`, and
  `PSScriptAnalyzerSettings.psd1`, along with obsolete PowerShell module editor settings and README notes.
  v3 installers (`scripts/*.ps1`, `scripts/*.sh`) remain unchanged.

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
