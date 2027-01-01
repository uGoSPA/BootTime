import type { Lang } from '../utils/format';

export type { Lang };

const LANG_STORAGE_KEY = 'boottime.lang';

const enUS = {
  // App shell
  appTitle: 'BootTime',
  appSubtitle: 'Boot & Startup Diagnostics',
  demoMode: 'Demo Mode',
  demoModeHint: 'Showing simulated telemetry because the Tauri native backend is not attached.',
  navOverview: 'Overview & Trends',
  navWaterfall: 'Waterfall & Compare',
  navStartup: 'Startup Manager',
  navSettings: 'Settings & AI',
  loading: 'Loading boot telemetry…',
  refresh: 'Refresh',
  retry: 'Retry',
  dismiss: 'Dismiss',
  loadError: 'Failed to load telemetry',
  copied: 'Copied to clipboard',
  copyFailed: 'Copy failed — please select and copy manually',

  // Themes & languages
  themeSystem: 'System',
  themeLight: 'Light',
  themeDark: 'Dark',
  langEn: 'English',
  langZh: '简体中文',

  // Boot types
  bootCold: 'Cold Boot',
  bootFastStartup: 'Fast Startup',
  bootHibernate: 'Hibernate Resume',
  bootUnknown: 'Unknown',
  degraded: 'Degraded',
  healthy: 'Normal',

  // ACL banner & card
  aclBannerTitle: 'Event Log read-only access is not granted',
  aclBannerBody:
    'Windows Diagnostics-Performance logs require read permission to capture completed Boot Records and Slowdown Items. Grant reversible read-only access once — no background service is installed.',
  aclGrantBtn: 'Grant Read-Only Access',
  aclGranting: 'Granting…',
  aclRestoreBtn: 'Revoke Read-Only Access',
  aclRestoring: 'Revoking…',
  aclRevokeHint:
    'You can revoke Event Log read-only access here anytime without uninstalling BootTime (restores from backup if present, or removes your ACE directly).',
  aclGranted: 'Granted',
  aclNotGranted: 'Not granted',
  aclUnknown: 'Unknown',
  aclBackupYes: 'Original ACL backup saved',
  aclBackupNo: 'No backup yet',
  aclGrantedToast: 'Read-only Event Log access granted.',
  aclRestoredToast: 'Event Log read-only access revoked.',

  // Pending current boot
  pendingBadge: 'Current boot pending',
  pendingBanner:
    'The Boot Record for the current boot has not been written yet (Windows emits Event 100 after startup finishes and the system settles to idle).',
  recordedBadge: 'Latest boot recorded',

  // Overview KPIs
  overviewTitle: 'Overview & Trends',
  overviewSubtitle: 'Track OS startup duration, firmware POST, baseline changes, and recurring slowdowns.',
  kpiCurrentBoot: 'Current Boot',
  kpiCurrentBootHint: 'Session start anchor',
  kpiFirmware: 'BIOS / UEFI Time',
  kpiFirmwareHint: 'Firmware POST',
  kpiTotalLatest: 'Latest Total Boot',
  kpiTotalLatestHint: 'To desktop + after desktop',
  kpiStartupApps: 'Startup Apps',
  kpiStartupAppsHint: 'Event 100 reported',
  kpiHistoryCoverage: 'History Coverage',
  kpiHistoryBoots: 'recorded boots',
  kpiHistoryBaselines: 'baselines',

  // Boot Trend Chart
  trendTitle: 'Boot Time Trend',
  trendSubtitle: 'Stacked MainPath (to desktop) + PostBoot (after desktop). Click any vertical Change Baseline marker to compare.',
  trendWindow7: 'Last 7',
  trendWindow12: 'Last 12',
  trendWindowAll: 'All',
  trendMainPath: 'To desktop (MainPath)',
  trendPostBoot: 'After desktop (PostBoot)',
  trendDegraded: 'Degraded',
  trendBaselineMarker: 'Change Baseline',
  trendBaselineClickHint: 'Click marker to open A/B Compare',
  trendNoData: 'No recorded boots available yet.',
  trendTooltipFirmware: 'Firmware POST',
  trendTooltipTotal: 'Total OS boot',
  trendTooltipStartupApps: 'Startup apps',
  trendTooltipClickHint: 'Click to inspect phases & slowdowns',

  // Degradation supplementary reasons (#19)
  degradedLegendTooltip:
    'Flagged by Windows Event 100/300 (BootIsDegradation) when slower than Windows\' recent rolling baseline — not a comparison against all-time max.',
  degradedKindStep: 'Step increase',
  degradedKindGradual: 'Gradual slowdown',
  degradedKindStepAndGradual: 'Step & gradual',
  degradedDeltaVsBaseline: '+{delta} vs baseline',
  degradedRootCauseIdentified: 'Root cause flagged',
  degradedTooltipStepDelta:
    'Windows rolling baseline: sudden +{delta} jump vs preceding boots (not all-time max).',
  degradedTooltipGradualDelta:
    'Windows rolling baseline: gradual +{delta} slowdown vs preceding boots (not all-time max).',
  degradedTooltipBothDelta:
    'Windows rolling baseline: sudden & gradual +{delta} slowdown vs preceding boots (not all-time max).',
  degradedTooltipDeltaOnly:
    'Windows rolling baseline: +{delta} slower than preceding boots (not all-time max).',
  degradedTooltipStepOnly:
    'Windows rolling baseline: sudden slowdown vs preceding boots (not all-time max).',
  degradedTooltipGradualOnly:
    'Windows rolling baseline: gradual slowdown across recent boots (not all-time max).',
  degradedTooltipBothOnly:
    'Windows rolling baseline: sudden & gradual slowdown vs preceding boots (not all-time max).',
  degradedTooltipFallback:
    'Flagged by Windows rolling baseline as slower than preceding boots (not all-time max).',
  degradedBannerTitle: 'Flagged as Degraded by Windows',
  degradedBannerExplain:
    'Directly reported by Windows Diagnostics-Performance (BootIsDegradation) by comparing this boot against a rolling baseline of immediately preceding boots—so a boot can be flagged even if it is not your longest overall.',
  degradedBannerTopSlowdowns: 'Companion slowdowns logged for this boot: {items}.',
  degradedBannerNoSlowdowns:
    'Windows did not log a specific Event 101–110 slowdown component for this boot; check the phase waterfall below to see which stage increased.',

  // Baselines quick strip
  baselinesTitle: 'Recorded Change Baselines',
  baselinesEmpty: 'No startup item changes recorded yet. Toggling an item creates a baseline marker automatically.',
  baselineCompareBtn: 'Compare',
  baselineActionDisabled: 'Disabled',
  baselineActionEnabled: 'Enabled',

  // Slowdown ranking
  rankingTitle: 'Top Recurring Slowdown Items',
  rankingSubtitle: 'Aggregated across recent Boot Records by average degradation contribution.',
  colItem: 'Item',
  colKind: 'Category',
  colOccurrences: 'Occurrences',
  colAvgDelay: 'Avg Delay',
  colMaxDelay: 'Max Delay',
  colAvgTotal: 'Avg Total',
  colLinked: 'Linked Startup Item',
  linkedBadge: 'Manage item',
  noRankingData: 'No slowdown items recorded in the sampled boots.',

  // Waterfall & Compare page
  waterfallTitle: 'Phase Waterfall & A/B Compare',
  waterfallSubtitle: 'Inspect every Boot Phase down to Shell-Core Run-Key launches, or quantify changes across boots.',
  modeSingle: 'Single Boot',
  modeCompare: 'A/B Compare',
  selectBootLabel: 'Select Boot Record',
  phaseWaterfallTitle: 'Boot Phase Waterfall',
  phaseWaterfallSubtitle: 'Sequential pre-desktop phases followed by aggregate MainPath, PostBoot, and Total OS boot bars. Firmware time precedes OS boot.',
  phaseOffset: 'Start offset',
  phaseDuration: 'Duration',
  phaseShare: 'of total',
  phaseMissing: 'Not reported',
  phaseFirmwareNote: 'Precedes OS boot',

  // Phase names
  phase_firmware_ms: 'Firmware (BIOS/UEFI POST)',
  phase_hiber_read_ms: 'Hibernate image read',
  phase_kernel_init_ms: 'Kernel init',
  phase_driver_init_ms: 'Driver init',
  phase_devices_init_ms: 'Devices init',
  phase_prefetch_init_ms: 'Prefetch init',
  phase_smss_init_ms: 'Session Manager (SMSS)',
  phase_winlogon_init_ms: 'Winlogon init',
  phase_explorer_init_ms: 'Explorer init',
  phase_shell_startup_ms: 'Shell startup',
  phase_main_path_ms: 'To desktop (MainPath)',
  phase_user_logon_wait_ms: 'User logon wait',
  phase_post_boot_ms: 'After desktop (PostBoot)',
  phase_total_ms: 'Total OS boot',

  // Slowdown sections
  slowdownsBeforeTitle: 'Before Desktop Slowdowns',
  slowdownsBeforeSubtitle: 'Drivers, services, devices, policies, core system, and session manager phases known to execute before the desktop appears.',
  slowdownsUnknownTitle: 'Unplaced / Concurrent Slowdowns (Event 101 / 106)',
  slowdownsUnknownSubtitle: 'Windows does not record when Event 101/106 items started. They may run during busy post-boot activity and are not necessarily Startup Items.',
  slowdownsCaveat:
    'Caveat: Event 101 application slowdowns (e.g., Search, Defender, or an app you opened right after sign-in) often reflect concurrent activity rather than configured autostart entries.',
  slowdownsEmpty: 'None reported for this boot.',
  totalLabel: 'Total',
  delayLabel: 'Delay',

  // Attribution timeline
  attributionTitle: 'Shell-Core Run-Key Attribution',
  attributionSubtitle: 'Paired Events 9707 (start) and 9708 (finish) anchored to Event 62170 AllLogonTasks. Duration reflects launcher handoff, not full app readiness.',
  attrPreDesktop: 'Before Desktop',
  attrPostDesktop: 'After Desktop',
  attrNoCommands: 'No Run-Key commands recorded in this window.',
  attrLogonAnchor: 'Logon anchor',
  attrAfterDesktop: 'vs desktop',
  attrHandoff: 'Handoff',
  attrMissingData: 'Shell-Core attribution is unavailable for this boot.',
  attr_ok: 'Verified',
  attr_log_unreadable: 'Shell-Core log unreadable',
  attr_no_boot_start: 'Boot start timestamp missing',
  attr_out_of_range: 'Outside rolling Shell-Core log retention window',
  attr_no_session: 'No matching user logon anchor found',
  attr_late_only: 'Only later re-logons found (excluded)',
  attr_ambiguous: 'Multiple ambiguous logon anchors',
  attr_other_user: 'Logon belonged to another user SID',

  // A/B Compare
  compareSubTwoBoots: 'Compare Two Boots',
  compareSubBaseline: 'Around Change Baseline',
  compareBeforeBoot: 'Before Boot',
  compareAfterBoot: 'After Boot',
  compareBaselineSelect: 'Change Baseline',
  compareWindowLabel: 'Window per side',
  compareWindowAll: 'All',
  compareMixedWarning:
    'Mixed boot types detected: comparing a Cold Boot against a Fast Startup boot can skew Kernel, Driver, and MainPath timings.',
  comparePhaseDeltaTitle: 'Boot Phase Delta',
  comparePhaseDeltaSubtitle: 'Green (left) = faster after change. Red (right) = slower after change.',
  compareFaster: 'Faster',
  compareSlower: 'Slower',
  compareUnchanged: 'Unchanged',
  compareBeforeAvg: 'Before',
  compareAfterAvg: 'After',
  compareDelta: 'Delta',
  compareBootsSuffix: 'boot(s)',
  compareNeedTwo: 'Select a valid pair or baseline with boots on both sides to view deltas.',
  startupDiffTitle: 'Startup Inventory Diff',
  startupDiffSubtitle: 'Configuration changes between the compared snapshots.',
  diffAdded: 'Added',
  diffRemoved: 'Removed',
  diffEnabled: 'Enabled',
  diffDisabled: 'Disabled',
  diffUnchanged: 'Unchanged',
  diffNone: 'No items in this category.',
  diffUnavailable: 'No paired startup snapshots available for this comparison.',

  // Startup Manager page
  startupTitle: 'Startup Manager',
  startupSubtitle: 'Inspect and control persistent startup entries with automatic Change Baseline recording.',
  showAdvanced: 'Show system & advanced autoruns',
  showAdvancedHint: 'Adds scheduled tasks, Windows services, and advanced autoruns.',
  searchPlaceholder: 'Search name, publisher, command, or path…',
  filterAllSources: 'All sources',
  filterAllStates: 'All states',
  filterStateEnabled: 'Enabled',
  filterStateDisabled: 'Disabled',
  filterHasSlowdown: 'Has observed slowdown',
  coverageTitle: 'Source Coverage',
  colName: 'Startup Item',
  colPublisher: 'Publisher',
  colSource: 'Source',
  colTriggers: 'Triggers',
  colControl: 'State / Control',
  colObserved: 'Observed',
  colObservedTooltip:
    'Shows Event 101–103 slowdown delays aggregated across recent boots and Shell-Core Run-key launch handoff times. Windows does not report individual timings for items that neither exceed slowdown thresholds nor launch via Registry Run keys.',
  observedEmptyTooltip:
    'No slowdown (Event 101–103) or Shell-Core Run-key launch time was recorded by Windows in recent boots.',
  colPath: 'Executable Path',
  scopeCurrentUser: 'User',
  scopeMachine: 'Machine',
  noStartupMatches: 'No startup items match the current filters.',
  toggleConfirmEnabled: 'Enabled "{name}" and recorded a Change Baseline.',
  toggleConfirmDisabled: 'Disabled "{name}" and recorded a Change Baseline.',
  toggleFailed: 'Could not change startup item',
  capElevationTooltip: 'Requires administrator elevation on Windows',
  capReadOnlyTooltip: 'Read-only entry; BootTime cannot toggle this source',
  capSystemProtectedTooltip: 'Protected system entry; modification is blocked for safety',
  capPolicyManagedTooltip: 'Managed by Group Policy; edit policy instead',
  observedLaunchLabel: 'Launch',
  observedDelayLabel: 'Delay',
  missingTargetBadge: 'Missing file',
  stateEnabled: 'Enabled',
  stateDisabled: 'Disabled',
  stateUnknown: 'Unknown',

  // Startup sources
  src_registry_run: 'Registry Run',
  src_registry_run_once: 'Registry RunOnce',
  src_registry_policy_run: 'Policy Run',
  src_startup_folder: 'Startup Folder',
  src_msix_startup_task: 'MSIX Startup Task',
  src_scheduled_task: 'Scheduled Task',
  src_windows_service: 'Windows Service',
  src_advanced_autorun: 'Advanced Autorun',

  // Triggers
  trig_boot: 'Boot',
  trig_logon: 'Logon',
  trig_time: 'Time',
  trig_event: 'Event',
  trig_shell_load: 'Shell Load',
  trig_application_launch: 'App Launch',
  trig_other: 'Other',

  // Coverage
  cov_complete: 'Complete',
  cov_partial: 'Partial',
  cov_unavailable: 'Unavailable',
  cov_access_denied: 'Access denied',

  // Slowdown kinds
  kind_app: 'App (101)',
  kind_driver: 'Driver (102)',
  kind_service: 'Service (103)',
  kind_core_system: 'Core System (104)',
  kind_prefetch: 'Prefetch (105)',
  kind_background_prefetch: 'Bg Prefetch (106)',
  kind_machine_policy: 'Machine Policy (107)',
  kind_user_policy: 'User Policy (108)',
  kind_device: 'Device (109)',
  kind_session_manager: 'SMSS (110)',

  // Settings & AI Access page
  settingsTitle: 'Settings & AI Access',
  settingsSubtitle: 'Configure appearance, Event Log permissions, local archival database, and read-only MCP integration.',
  prefCardTitle: 'Language & Appearance',
  prefLanguage: 'Display Language',
  prefTheme: 'Color Theme',
  prefAccent: 'Accent Color',
  accentRed: 'Red',
  accentOrange: 'Orange',
  accentYellow: 'Yellow',
  accentGreen: 'Green',
  accentCyan: 'Cyan',
  accentBlue: 'Blue',
  accentPurple: 'Purple',
  accentMagenta: 'Magenta',
  accentSystemWin11: 'Sync with Windows 11',
  accentSystemWin11Desc: 'Follow Personalization > Colors automatically',
  accentOpenWinColors: 'Open Colors',

  aclCardTitle: 'Event Log Read-Only Access',
  aclCardDesc:
    'BootTime only reads Diagnostics-Performance Event Logs. Granting read-only ACL saves a backup first so you can restore the exact original permissions at any time.',
  aclStatusLabel: 'ACL Status',
  aclBackupLabel: 'Backup Status',

  dbCardTitle: 'Local History Database',
  dbCardDesc: 'Stored locally in WAL-mode SQLite. No telemetry ever leaves your machine unless you export or query it via MCP.',
  dbPathLabel: 'Database Path',
  dbBootsLabel: 'Boot Records',
  dbRangeLabel: 'Date Range',
  dbSnapshotsLabel: 'Startup Snapshots',
  dbBaselinesLabel: 'Change Baselines',
  dbExportBtn: 'Export History JSON',
  dbExporting: 'Exporting…',
  dbExportLogsBtn: 'Export Logs',
  dbExportingLogs: 'Exporting Logs…',
  dbExportSuccess: 'History exported to boottime-history.json.',
  dbExportSuccessPath: 'Exported to {path}',
  dbLastExportLabel: 'Exported to',
  dbOpenFolderBtn: 'Show in Folder',
  dbCopyPathBtn: 'Copy Path',
  dbDemoRevealToast: 'In the desktop app this highlights {path} in File Explorer.',
  dbUninstallNoteTitle: 'Uninstall safety guarantee',
  dbUninstallNoteBody:
    'Uninstalling BootTime NEVER re-enables startup items you previously disabled. Your startup choices stay under your control.',

  aiCardTitle: 'AI Access (MCP)',
  aiCardBadge: 'Strictly Read-Only',
  aiCardDesc:
    'Connect Claude Desktop, Cursor, or any MCP-compatible assistant to inspect boot trends, slowdowns, and startup changes over local stdio — with zero write tools.',
  aiCopyPromptBtn: 'Copy AI Setup Prompt',
  aiCopyJsonBtn: 'Copy JSON Config',
  aiJsonLabel: 'mcpServers Configuration',
  aiToolsLabel: 'Exposed Read-Only Tools',
  aiPrivacyTitle: 'Privacy Normalization Preview',
  aiPrivacySubtitle: 'Applied automatically before any path or command leaves the MCP server:',
  aiPrivacyBefore: 'Raw local value',
  aiPrivacyAfter: 'Sent to AI assistant',

  changeHistoryTitle: 'Recent Change History',
  changeHistorySubtitle: 'Every startup item toggle creates an anchored Change Baseline for before/after verification.',
  colChangedAt: 'Timestamp',
  colTransition: 'Change',
  colNote: 'Note',

  // About page
  navAbout: 'About',
  aboutTitle: 'About BootTime',
  aboutSubtitle: 'Windows boot-time analyzer, tiered startup manager, and A/B comparator.',
  aboutVersionLabel: 'Version',
  aboutRepoBtn: 'GitHub Repository',
  aboutReleasesBtn: 'Releases',
  aboutIssuesBtn: 'Report Issue',
  aboutTechTitle: 'Architecture & Runtime',
  aboutEngineLabel: 'Core Engine',
  aboutEngineValue: 'Rust workspace + WAL-mode SQLite local history',
  aboutUiLabel: 'Desktop Shell',
  aboutUiValue: 'Tauri v2 + React 19 (Windows 11 Fluent styling)',
  aboutCliLabel: 'CLI & MCP',
  aboutCliValue: 'boottime.exe (--mcp read-only stdio server, 7 tools)',
  aboutFootprintLabel: 'Background Footprint',
  aboutFootprintValue: 'No resident daemon; optional one-shot post-boot check (toggleable in Settings)',
  aboutShortcutsTitle: 'Keyboard & Mouse Shortcuts',
  shortcutMinimizeWindow: 'Minimize BootTime (or close open dialog)',
  shortcutCloseWindow: 'Close BootTime',
  shortcutNavBack: 'Navigate back',
  shortcutNavForward: 'Navigate forward',
  shortcutMouseBackKey: 'Mouse Back / Alt+←',
  shortcutMouseForwardKey: 'Mouse Forward / Alt+→',
  aboutSafetyTitle: 'Privacy & Uninstall Guarantee',
  aboutPrivacyBody:
    'Boot records, slowdowns, startup snapshots, and Change Baselines stay in a local SQLite database with zero telemetry. MCP automatically redacts user/host paths and command arguments. Uninstalling BootTime NEVER re-enables Windows startup items you previously disabled.',
  aboutLicenseTitle: 'License',
  aboutLicenseBody:
    'MIT + NO CLAUDE License (MITNC-1.0) © 2026 Jiaze Xiao. Custom license excluding Anthropic, PBC and its affiliates from the license grant.',

  // Background tasks & post-boot notifications
  bgCardTitle: 'Background Tasks & Boot Notifications',
  bgCardSubtitle:
    'Every non-user-initiated background action is transparent and controllable. Nothing runs continuously or stays in the system tray.',
  bgCardBadge: '1-shot on logon · no daemon',
  bgParentTitle: 'Post-boot startup check',
  bgParentDesc:
    'Runs once after Windows sign-in (BootTime.exe --post-boot), waits for the boot record (Cold Boot or Fast Startup) to finalize, syncs local history, and exits immediately.',
  bgParentRegistryNote: 'Two-way synced with Windows Settings > Apps > Startup via StartupApproved.',
  bgParentCommandLabel: 'HKCU Run command',
  bgLastRunLabel: 'Last run',
  bgNeverRun: 'Not run yet',
  bgRegEnabled: 'Enabled in Startup',
  bgRegDisabled: 'Disabled in Startup',
  bgRegNotRegistered: 'Not registered',
  bgChildTitle: 'Post-boot duration briefing notification',
  bgChildDesc:
    'Shows a native Windows Toast summarizing total boot time, firmware/main-path/post-boot breakdown, delta vs. previous same-type boot, and top delay. Clicking opens the waterfall view.',
  bgHibernateTitle: 'Hibernate resume notification',
  bgHibernateDesc:
    'Registers a one-shot Windows Scheduled Task triggered only when resuming from Hibernate (Power-Troubleshooter Event 1), records the resume timing, shows a Toast briefing, and exits immediately.',
  bgHibernateTaskNote: 'Windows Task Scheduler · "BootTime Hibernate Resume" (non-elevated, ignores normal sleep)',
  bgHibernateCommandLabel: 'Scheduled task action',
  bgHibernateRegEnabled: 'Scheduled task active',
  bgHibernateRegDisabled: 'Scheduled task disabled',
  bgHibernateRegNotRegistered: 'Not registered',
  bgHibernatePausedNote:
    'Paused (scheduled task removed) because the post-boot startup check is turned off. Your preference is preserved and the task is re-registered when the startup check is enabled again.',
  bgHibernateEnabledToast: 'Hibernate resume notification enabled (Windows Scheduled Task registered).',
  bgHibernateDisabledToast: 'Hibernate resume notification disabled (Windows Scheduled Task removed).',
  bgDependsPill: 'Depends on startup check',
  bgPausedNote:
    'Paused because the post-boot startup check is turned off. Your notification preference is preserved and resumes once the startup check is enabled again.',
  bgQuickEnableBtn: 'Enable startup check & notifications',
  bgWinMutedWarning:
    'Notifications for BootTime are currently turned off in Windows Settings. Re-enable them there to receive boot briefings.',
  bgWinOpenNotifLink: 'Open Notification Settings',
  bgIdentityTitle: 'Windows Settings Integration & Icon',
  bgIdentityRegistered: 'Identity & icon registered',
  bgIdentityMissing: 'Not registered',
  bgSendTestBtn: 'Send Test Briefing',
  bgOpenStartupSettingsBtn: 'Windows Startup Settings',
  bgOpenNotifSettingsBtn: 'Windows Notification Settings',
  bgRepairBtn: 'Repair Registration',
  bgTestSentToast: 'Sent a test boot briefing notification.',
  bgIdentityRepairedToast: 'Windows app identity, icon, and protocol handler updated.',
  bgStartupEnabledToast: 'Post-boot startup check enabled.',
  bgStartupDisabledToast: 'Post-boot startup check disabled (preserved in Windows Startup as Off).',
  bgNotifyEnabledToast: 'Post-boot briefing notifications enabled.',
  bgNotifyDisabledToast: 'Post-boot briefing notifications disabled.',
  bgBothEnabledToast: 'Post-boot startup check and briefing notifications enabled.',
  bgDemoSettingsOpened: 'In the desktop app this opens Windows Settings ({uri}).',

  // Launch Privileges (Administrator Mode)
  adminLaunchTitle: 'Always run as Administrator on launch',
  adminLaunchDesc:
    'Automatically request Administrator (UAC) elevation whenever you open BootTime so you can toggle HKLM / Scheduled Task / Service startup items immediately. The background post-boot logon check stays non-elevated so Windows never blocks it.',
  adminStatusElevated: 'Running as Administrator',
  adminStatusStandard: 'Standard user',
  adminRestartBtn: 'Restart as Administrator',
  adminEnabledToast: 'BootTime will request Administrator elevation on next launch.',
  adminDisabledToast: 'Automatic Administrator elevation turned off.',
  adminRestartingToast: 'Launching BootTime as Administrator...',
  adminAlreadyElevatedToast: 'BootTime is already running as Administrator.',
  adminDemoElevatedToast: 'Demo preview: simulated switching to Administrator mode.',

  // First-run initialization & live refresh progress
  initTitle: 'Initializing BootTime',
  initSubtitle:
    'Building your local history database for the first time. Future launches open immediately while refreshing in the background.',
  initStageOpeningDb: 'Opening local history database…',
  initStageCheckingAccess: 'Checking Event Log read access…',
  initStageReadingTelemetry: 'Reading boot telemetry events…',
  initStageScanningStartup: 'Scanning startup items & autoruns…',
  initStageCorrelating: 'Correlating slowdown history…',
  initStageReady: 'Ready',
  startupScanning: 'Refreshing startup items…',

  // Updates & What's New
  updateCardTitle: 'Software Updates',
  updateCardSubtitle:
    'Checks GitHub Releases over HTTPS on launch or on demand. Every download is strictly verified against SHA256SUMS.txt.',
  updateEditionInstalled: 'Full Desktop (NSIS Installer)',
  updateEditionPortable: 'Full Desktop (Portable ZIP)',
  updateEditionCli: 'CLI + MCP only',
  updateCurrentVersionLabel: 'Installed',
  updateLastCheckedLabel: 'Last checked',
  updateNeverChecked: 'Not checked yet',
  updateAutoCheckOnBadge: 'Auto-check on',
  updateAutoCheckOffBadge: 'Auto-check off',
  updateCheckBtn: 'Check for Updates',
  updateCheckingBtn: 'Checking…',
  updateUpToDate: 'You are up to date (v{version}).',
  updateAvailableStatus: 'Update available: v{current} → v{latest}',
  updateViewNotesBtn: 'View Update',
  updateNowBtn: 'Update Now',
  updateApplyingBtn: 'Preparing Update…',
  updateStagePreparing: 'Preparing update…',
  updateStageChecksums: 'Fetching SHA256SUMS.txt…',
  updateStageDownloading: 'Downloading package…',
  updateStageVerifying: 'Verifying SHA-256 checksum…',
  updateStageExtracting: 'Extracting archive…',
  updateStageLaunching: 'Starting one-click upgrade…',
  updateStageCompleted: 'Restarting to finish upgrade…',
  updateSkippedLabel: 'Notifications muted for v{version}',
  updateRestoreReminderBtn: 'Restore Reminder',
  updateSkippedToast: 'Won\'t remind you again for v{version}.',
  updateRestoredToast: 'Update reminder restored.',
  updateAppliedToast: 'SHA-256 verified ({sha}). Upgrading in place to v{version} and restarting…',
  updateDemoAppliedToast: 'Demo mode: would verify SHA-256 and update to v{version} ({asset}).',
  updateDemoExternalLinkToast: 'In the desktop app this opens {url}.',
  updateModalTitle: 'New Version Available',
  updateSha256VerifiedHint: 'Verified against SHA256SUMS.txt before running',
  updateNoNotes: 'No release notes were attached to this release.',
  updateSkipVersionBtn: 'Don\'t remind me for this version',
  updateViewGitHubBtn: 'View on GitHub',
  updateRemindLaterBtn: 'Remind Later',
  updateAutoCheckSettingsHint: 'You can turn off automatic launch checks anytime in',
  updateAutoCheckTitle: 'Check for updates on launch',
  updateAutoCheckDesc:
    'Sends one read-only HTTPS request to GitHub Releases when you open BootTime. Never checks in the background when closed.',
  updateAutoCheckEnabledToast: 'Automatic update check on launch enabled.',
  updateAutoCheckDisabledToast: 'Automatic update check on launch disabled.',
  updateBadgeAvailable: 'Update',
  whatsNewTitle: 'What\'s New',
  whatsNewSubtitle: 'Release highlights across recent BootTime v3 iterations.',
  whatsNewIncomingTab: 'New · v{version}',
  whatsNewCurrentTab: 'Current · v{version}',
  refreshingNow: 'Refreshing…',
  lastRefreshedAt: 'Updated {time}',
  lastRefreshedNever: 'Not refreshed yet',
  lastRefreshedTooltip: 'Last refreshed: {time}',
};

export type TranslationKeys = keyof typeof enUS;

const zhCN: Record<TranslationKeys, string> = {
  // App shell
  appTitle: 'BootTime',
  appSubtitle: '开机诊断与启动项',
  demoMode: '演示模式',
  demoModeHint: '当前未连接 Tauri 原生后端，正在展示模拟遥测数据。',
  navOverview: '总览与趋势',
  navWaterfall: '单次剖析与对比',
  navStartup: '开机项管理',
  navSettings: '设置与 AI 访问',
  loading: '正在加载开机遥测数据…',
  refresh: '刷新',
  retry: '重试',
  dismiss: '关闭',
  loadError: '加载遥测数据失败',
  copied: '已复制到剪贴板',
  copyFailed: '复制失败，请手动选中复制',

  // Themes & languages
  themeSystem: '跟随系统',
  themeLight: '浅色',
  themeDark: '深色',
  langEn: 'English',
  langZh: '简体中文',

  // Boot types
  bootCold: '冷启动',
  bootFastStartup: '快速启动',
  bootHibernate: '休眠恢复',
  bootUnknown: '未知',
  degraded: '偏慢异常',
  healthy: '正常',

  // ACL banner & card
  aclBannerTitle: '尚未授予事件日志只读权限',
  aclBannerBody:
    '读取 Windows Diagnostics-Performance 日志需要只读权限，才能记录已完成的开机摘要与拖慢项。只需一键授权一次（可随时恢复），不会安装任何后台服务。',
  aclGrantBtn: '一键授予只读权限',
  aclGranting: '正在授权…',
  aclRestoreBtn: '撤回只读访问权限',
  aclRestoring: '正在撤回…',
  aclRevokeHint:
    '无需卸载 BootTime，随时可在此主动撤回事件日志只读权限（有备份时按备份恢复，无备份时直接移除当前用户 ACE）。',
  aclGranted: '已授权',
  aclNotGranted: '未授权',
  aclUnknown: '未知',
  aclBackupYes: '已保存原始 ACL 备份',
  aclBackupNo: '尚无备份',
  aclGrantedToast: '已授予事件日志只读访问权限。',
  aclRestoredToast: '已撤回事件日志只读访问权限。',

  // Pending current boot
  pendingBadge: '本次开机待生成',
  pendingBanner:
    '本次开机的记录尚未生成（Windows 会在开机完成、系统空闲一段时间后才写入 Event 100）。',
  recordedBadge: '最新开机已记录',

  // Overview KPIs
  overviewTitle: '总览与趋势',
  overviewSubtitle: '持续追踪系统开机耗时、BIOS/UEFI 用时、变更基线与高频拖慢项。',
  kpiCurrentBoot: '本次开机时刻',
  kpiCurrentBootHint: '当前系统会话起始时间',
  kpiFirmware: 'BIOS / UEFI 用时',
  kpiFirmwareHint: '固件自检到移交内核',
  kpiTotalLatest: '最近总开机耗时',
  kpiTotalLatestHint: '进入桌面 + 桌面后',
  kpiStartupApps: '启动应用数',
  kpiStartupAppsHint: 'Event 100 上报',
  kpiHistoryCoverage: '历史记录',
  kpiHistoryBoots: '条开机记录',
  kpiHistoryBaselines: '条基线',

  // Boot Trend Chart
  trendTitle: '开机耗时趋势',
  trendSubtitle: '堆叠显示“到桌面 (MainPath)”与“桌面后 (PostBoot)”。点击任意垂直变更基线标记即可跳转 A/B 对比。',
  trendWindow7: '最近 7 次',
  trendWindow12: '最近 12 次',
  trendWindowAll: '全部',
  trendMainPath: '到桌面 (MainPath)',
  trendPostBoot: '桌面后 (PostBoot)',
  trendDegraded: '偏慢异常',
  trendBaselineMarker: '变更基线',
  trendBaselineClickHint: '点击标记进入 A/B 对比',
  trendNoData: '暂无已记录的开机数据。',
  trendTooltipFirmware: '固件 POST',
  trendTooltipTotal: '系统总开机耗时',
  trendTooltipStartupApps: '启动应用数',
  trendTooltipClickHint: '点击查看阶段瀑布图与拖慢项',

  // Degradation supplementary reasons (#19)
  degradedLegendTooltip:
    '直接读取自 Windows 事件日志（BootIsDegradation），由系统对比此前若干次开机的滚动基线判定，并非与全部历史最长对比。',
  degradedKindStep: '突发变慢',
  degradedKindGradual: '渐进变慢',
  degradedKindStepAndGradual: '突发 + 渐进变慢',
  degradedDeltaVsBaseline: '较基线 +{delta}',
  degradedRootCauseIdentified: '系统已识别根因',
  degradedTooltipStepDelta:
    'Windows 滚动基线判定：相对前几次开机突发变慢 +{delta}（并非与历史最长对比）。',
  degradedTooltipGradualDelta:
    'Windows 滚动基线判定：相对前几次开机渐进变慢 +{delta}（并非与历史最长对比）。',
  degradedTooltipBothDelta:
    'Windows 滚动基线判定：相对前几次开机突发且渐进变慢 +{delta}（并非与历史最长对比）。',
  degradedTooltipDeltaOnly:
    'Windows 滚动基线判定：较此前基线慢 +{delta}（并非与历史最长对比）。',
  degradedTooltipStepOnly:
    'Windows 滚动基线判定：相对前几次开机出现突发变慢（并非与历史最长对比）。',
  degradedTooltipGradualOnly:
    'Windows 滚动基线判定：近几次开机呈渐进变慢趋势（并非与历史最长对比）。',
  degradedTooltipBothOnly:
    'Windows 滚动基线判定：相对前几次开机出现突发且渐进变慢（并非与历史最长对比）。',
  degradedTooltipFallback:
    '由 Windows 滚动基线判定相对前几次开机变慢（并非与历史最长对比）。',
  degradedBannerTitle: 'Windows 判定本次开机偏慢异常',
  degradedBannerExplain:
    '该标记直接读取自 Windows Diagnostics-Performance 日志（BootIsDegradation），由系统将本次开机与此前若干次开机的滚动基线比较得出——因此即使总耗时不是全部历史最长，只要相对前几次显著变慢也会被标红。',
  degradedBannerTopSlowdowns: '本次同步记录的拖慢项：{items}。',
  degradedBannerNoSlowdowns:
    'Windows 未为本次开机单独记录 Event 101–110 拖慢组件，可结合下方阶段瀑布图查看具体变慢的阶段。',

  // Baselines quick strip
  baselinesTitle: '已记录的变更基线',
  baselinesEmpty: '暂无启动项变更记录。启停任意启动项会自动生成变更基线标记。',
  baselineCompareBtn: '对比',
  baselineActionDisabled: '已禁用',
  baselineActionEnabled: '已启用',

  // Slowdown ranking
  rankingTitle: '跨启动高频拖慢项排行',
  rankingSubtitle: '按最近多次开机记录的平均额外延迟聚合排序。',
  colItem: '项目',
  colKind: '类别',
  colOccurrences: '出现次数',
  colAvgDelay: '平均延迟',
  colMaxDelay: '最大延迟',
  colAvgTotal: '平均耗时',
  colLinked: '关联启动项',
  linkedBadge: '前往管理',
  noRankingData: '采样开机记录中未发现拖慢项。',

  // Waterfall & Compare page
  waterfallTitle: '单次剖析与 A/B 对比',
  waterfallSubtitle: '深入查看每个开机阶段与 Shell-Core Run 键启动时间线，或量化优化前后的差异。',
  modeSingle: '单次剖析',
  modeCompare: 'A/B 对比',
  selectBootLabel: '选择开机记录',
  phaseWaterfallTitle: '开机阶段瀑布图',
  phaseWaterfallSubtitle: '按顺序展示桌面出现前的各子阶段，并汇总到桌面、桌面后与总耗时。固件时间独立于 OS 启动之前。',
  phaseOffset: '起始偏移',
  phaseDuration: '耗时',
  phaseShare: '占比',
  phaseMissing: '未上报',
  phaseFirmwareNote: '位于系统启动前',

  // Phase names
  phase_firmware_ms: '固件 (BIOS/UEFI POST)',
  phase_hiber_read_ms: '休眠镜像读取',
  phase_kernel_init_ms: '内核初始化',
  phase_driver_init_ms: '驱动初始化',
  phase_devices_init_ms: '设备初始化',
  phase_prefetch_init_ms: '预读 (Prefetch)',
  phase_smss_init_ms: '会话管理器 (SMSS)',
  phase_winlogon_init_ms: '登录初始化 (Winlogon)',
  phase_explorer_init_ms: '桌面外壳 (Explorer)',
  phase_shell_startup_ms: 'Shell 启动阶段',
  phase_main_path_ms: '到桌面 (MainPath)',
  phase_user_logon_wait_ms: '等待用户输入密码',
  phase_post_boot_ms: '桌面后 (PostBoot)',
  phase_total_ms: '系统总开机耗时',

  // Slowdown sections
  slowdownsBeforeTitle: '桌面出现前的拖慢项',
  slowdownsBeforeSubtitle: '语义上确定运行于桌面出现之前的驱动、服务、设备、策略、核心系统与会话管理器阶段。',
  slowdownsUnknownTitle: '未标明起点的拖慢项 (Event 101 / 106)',
  slowdownsUnknownSubtitle: 'Windows 未记录 Event 101/106 项的启动时刻，可能发生在桌面出现后的繁忙并发期，不一定是开机自启项。',
  slowdownsCaveat:
    '注意：Event 101 应用拖慢项（例如搜索、Defender 或登录后立即手动打开的软件）往往反映并发活动，而非配置的自启动项。',
  slowdownsEmpty: '本次开机未报告此类拖慢项。',
  totalLabel: '总耗时',
  delayLabel: '额外延迟',

  // Attribution timeline
  attributionTitle: 'Shell-Core Run 键启动归因',
  attributionSubtitle: '基于 Event 62170 AllLogonTasks 锚点配对 Event 9707（启动）与 9708（结束）。耗时仅代表启动交接，不等同于应用完全就绪。',
  attrPreDesktop: '桌面出现前',
  attrPostDesktop: '桌面出现后',
  attrNoCommands: '该时间窗口内未捕获到 Run 键命令。',
  attrLogonAnchor: '登录锚点',
  attrAfterDesktop: '相对桌面',
  attrHandoff: '启动交接',
  attrMissingData: '本次开机无 Shell-Core 归因数据。',
  attr_ok: '已归因',
  attr_log_unreadable: 'Shell-Core 日志不可读',
  attr_no_boot_start: '缺少开机起始时间戳',
  attr_out_of_range: '已超出 Shell-Core 滚动日志保留窗口',
  attr_no_session: '未找到匹配的登录锚点',
  attr_late_only: '仅发现更晚的重新登录（已排除）',
  attr_ambiguous: '存在多个模糊的登录锚点',
  attr_other_user: '登录属于其他用户 SID',

  // A/B Compare
  compareSubTwoBoots: '任意两次对比',
  compareSubBaseline: '围绕变更基线',
  compareBeforeBoot: '变更前开机',
  compareAfterBoot: '变更后开机',
  compareBaselineSelect: '变更基线',
  compareWindowLabel: '每侧采样次数',
  compareWindowAll: '全部',
  compareMixedWarning:
    '检测到混合启动类型：冷启动与快速启动对比会导致内核、驱动和到桌面耗时出现偏差。',
  comparePhaseDeltaTitle: '开机阶段耗时变化',
  comparePhaseDeltaSubtitle: '绿色（向左）= 变快；红色（向右）= 变慢。',
  compareFaster: '变快',
  compareSlower: '变慢',
  compareUnchanged: '无变化',
  compareBeforeAvg: '之前',
  compareAfterAvg: '之后',
  compareDelta: '变化',
  compareBootsSuffix: '次开机',
  compareNeedTwo: '请选择有效的两次开机，或两侧均有样本的变更基线以查看差异。',
  startupDiffTitle: '启动项快照差异',
  startupDiffSubtitle: '对比快照之间的配置变更。',
  diffAdded: '新增',
  diffRemoved: '移除',
  diffEnabled: '启用',
  diffDisabled: '禁用',
  diffUnchanged: '未变化',
  diffNone: '该分类下没有变更项。',
  diffUnavailable: '此次对比没有可用的配对启动项快照。',

  // Startup Manager page
  startupTitle: '开机项管理',
  startupSubtitle: '管理持久化启动项，每次启停变更都会自动记录变更基线以便后续验证效果。',
  showAdvanced: '显示系统与高级自启项',
  showAdvancedHint: '追加扫描计划任务、Windows 服务与高级自启项。',
  searchPlaceholder: '搜索名称、发布商、命令或路径…',
  filterAllSources: '全部来源',
  filterAllStates: '全部状态',
  filterStateEnabled: '已启用',
  filterStateDisabled: '已禁用',
  filterHasSlowdown: '存在观测拖慢',
  coverageTitle: '来源覆盖状态',
  colName: '启动项',
  colPublisher: '发布商',
  colSource: '来源',
  colTriggers: '触发方式',
  colControl: '状态 / 控制',
  colObserved: '观测耗时',
  colObservedTooltip:
    '展示近期多次开机中由 Windows Event 101–103 记录的拖慢延迟，以及 Shell-Core 捕获的注册表 Run 键启动交接耗时。未超出 Windows 拖慢阈值或非 Run 键触发的启动项，系统本身不会单独上报耗时。',
  observedEmptyTooltip:
    '近期开机中 Windows 未记录到该项的拖慢事件（Event 101–103）或 Run 键启动耗时。',
  colPath: '可执行文件路径',
  scopeCurrentUser: '用户',
  scopeMachine: '系统',
  noStartupMatches: '没有符合当前筛选条件的启动项。',
  toggleConfirmEnabled: '已启用「{name}」，并记录变更基线。',
  toggleConfirmDisabled: '已禁用「{name}」，并记录变更基线。',
  toggleFailed: '修改启动项失败',
  capElevationTooltip: '在 Windows 上修改此项需要管理员权限',
  capReadOnlyTooltip: '只读项：BootTime 无法切换此来源',
  capSystemProtectedTooltip: '受保护的系统项：为确保安全禁止修改',
  capPolicyManagedTooltip: '由组策略托管，请通过策略调整',
  observedLaunchLabel: '启动',
  observedDelayLabel: '延迟',
  missingTargetBadge: '文件缺失',
  stateEnabled: '已启用',
  stateDisabled: '已禁用',
  stateUnknown: '未知',

  // Startup sources
  src_registry_run: '注册表 Run',
  src_registry_run_once: '注册表 RunOnce',
  src_registry_policy_run: '策略 Run',
  src_startup_folder: '启动文件夹',
  src_msix_startup_task: 'MSIX 启动任务',
  src_scheduled_task: '计划任务',
  src_windows_service: 'Windows 服务',
  src_advanced_autorun: '高级自启项',

  // Triggers
  trig_boot: '开机',
  trig_logon: '登录',
  trig_time: '定时',
  trig_event: '事件',
  trig_shell_load: 'Shell 加载',
  trig_application_launch: '应用启动',
  trig_other: '其他',

  // Coverage
  cov_complete: '完整',
  cov_partial: '部分',
  cov_unavailable: '不可用',
  cov_access_denied: '无权限',

  // Slowdown kinds
  kind_app: '应用 (101)',
  kind_driver: '驱动 (102)',
  kind_service: '服务 (103)',
  kind_core_system: '核心系统 (104)',
  kind_prefetch: '预读 (105)',
  kind_background_prefetch: '后台预读 (106)',
  kind_machine_policy: '计算机策略 (107)',
  kind_user_policy: '用户策略 (108)',
  kind_device: '设备 (109)',
  kind_session_manager: '会话管理器 (110)',

  // Settings & AI Access page
  settingsTitle: '设置与 AI 访问',
  settingsSubtitle: '配置界面语言、主题、事件日志权限、本地历史数据库与只读 MCP 服务。',
  prefCardTitle: '语言与外观',
  prefLanguage: '界面语言',
  prefTheme: '配色主题',
  prefAccent: '主题色系',
  accentRed: '红',
  accentOrange: '橙',
  accentYellow: '黄',
  accentGreen: '绿',
  accentCyan: '青',
  accentBlue: '蓝',
  accentPurple: '紫',
  accentMagenta: '品红',
  accentSystemWin11: '与 Windows 11 系统色系同步',
  accentSystemWin11Desc: '自动跟随「个性化 > 颜色」设置',
  accentOpenWinColors: '打开颜色设置',

  aclCardTitle: '事件日志只读访问权限',
  aclCardDesc:
    'BootTime 仅读取 Diagnostics-Performance 事件日志。授权前会自动备份原始 ACL，随时可一键恢复。',
  aclStatusLabel: 'ACL 状态',
  aclBackupLabel: '备份状态',

  dbCardTitle: '本地历史数据库',
  dbCardDesc: '使用 WAL 模式 SQLite 本地存储。除非您主动导出或通过 MCP 查询，否则任何数据都不会离开本机。',
  dbPathLabel: '数据库路径',
  dbBootsLabel: '开机记录数',
  dbRangeLabel: '时间范围',
  dbSnapshotsLabel: '启动项快照数',
  dbBaselinesLabel: '变更基线数',
  dbExportBtn: '导出历史 JSON',
  dbExporting: '正在导出…',
  dbExportLogsBtn: '导出日志',
  dbExportingLogs: '正在导出日志…',
  dbExportSuccess: '历史记录已导出为 boottime-history.json。',
  dbExportSuccessPath: '已导出至 {path}',
  dbLastExportLabel: '已导出至',
  dbOpenFolderBtn: '打开所在文件夹',
  dbCopyPathBtn: '复制路径',
  dbDemoRevealToast: '在桌面应用中将在资源管理器中定位到 {path}。',
  dbUninstallNoteTitle: '卸载安全承诺',
  dbUninstallNoteBody:
    '卸载 BootTime 绝不会重新启用您此前禁用的任何启动项，所有启动配置始终由您掌控。',

  aiCardTitle: 'AI 访问 (MCP)',
  aiCardBadge: '严格只读',
  aiCardDesc:
    '连接 Claude Desktop、Cursor 或任意支持 MCP 的助手，通过本地 stdio 只读分析开机趋势、拖慢项与变更效果——零写入权限。',
  aiCopyPromptBtn: '一键复制 AI 配置提示词',
  aiCopyJsonBtn: '一键复制 JSON 配置',
  aiJsonLabel: 'mcpServers 配置',
  aiToolsLabel: '公开的只读工具',
  aiPrivacyTitle: '隐私脱敏预览',
  aiPrivacySubtitle: '在任何路径或命令离开 MCP 服务前自动执行标准化脱敏：',
  aiPrivacyBefore: '本机原始值',
  aiPrivacyAfter: '发送给 AI 助手',

  changeHistoryTitle: '最近变更历史',
  changeHistorySubtitle: '每次启停启动项都会生成变更基线，用于后续开机效果验证。',
  colChangedAt: '变更时间',
  colTransition: '状态变更',
  colNote: '备注',

  // About page
  navAbout: '关于',
  aboutTitle: '关于 BootTime',
  aboutSubtitle: 'Windows 开机耗时分析、分层启动项管理与优化前后对比工具。',
  aboutVersionLabel: '版本',
  aboutRepoBtn: 'GitHub 仓库',
  aboutReleasesBtn: '版本发布',
  aboutIssuesBtn: '反馈问题',
  aboutTechTitle: '架构与运行环境',
  aboutEngineLabel: '核心引擎',
  aboutEngineValue: 'Rust 工作区 + WAL 模式本地 SQLite 历史库',
  aboutUiLabel: '桌面端框架',
  aboutUiValue: 'Tauri v2 + React 19（Windows 11 Fluent 风格）',
  aboutCliLabel: 'CLI 与 MCP',
  aboutCliValue: 'boottime.exe（--mcp 严格只读 stdio 服务，7 个工具）',
  aboutFootprintLabel: '后台占用',
  aboutFootprintValue: '无后台常驻进程；仅可选的一次性登录后开机检查（可在设置中关闭）',
  aboutShortcutsTitle: '快捷键与鼠标导航',
  shortcutMinimizeWindow: '最小化 BootTime（弹窗打开时先关闭弹窗）',
  shortcutCloseWindow: '关闭 BootTime',
  shortcutNavBack: '后退到上一页',
  shortcutNavForward: '前进到下一页',
  shortcutMouseBackKey: '鼠标后退键 / Alt+←',
  shortcutMouseForwardKey: '鼠标前进键 / Alt+→',
  aboutSafetyTitle: '隐私与卸载承诺',
  aboutPrivacyBody:
    '所有开机记录、拖慢项、启动项快照与变更基线均仅保存在本地 SQLite 数据库中，无任何遥测上报；MCP 自动脱敏用户/主机路径与命令行参数。卸载 BootTime 绝不会重新启用你此前主动禁用的 Windows 启动项。',
  aboutLicenseTitle: '许可证',
  aboutLicenseBody:
    'MIT + NO CLAUDE License (MITNC-1.0) © 2026 Jiaze Xiao。自定义协议，明确排除 Anthropic, PBC 及其关联方获取授权。',

  // Background tasks & post-boot notifications
  bgCardTitle: '后台任务与开机简报通知',
  bgCardSubtitle:
    '一切非用户主动触发的后台动作均透明可见且可随时开关，无后台常驻守护进程或托盘驻留。',
  bgCardBadge: '登录后单次运行 · 无常驻进程',
  bgParentTitle: '开机后检查任务',
  bgParentDesc:
    '在 Windows 登录后执行一次（BootTime.exe --post-boot），等待冷启动或快速启动记录落盘并同步本地历史，随后立即退出。',
  bgParentRegistryNote: '通过 StartupApproved 与 Windows「设置 > 应用 > 启动」双向同步。',
  bgParentCommandLabel: 'HKCU Run 启动命令',
  bgLastRunLabel: '上次运行',
  bgNeverRun: '尚未运行',
  bgRegEnabled: '启动项已启用',
  bgRegDisabled: '启动项已禁用',
  bgRegNotRegistered: '未注册',
  bgChildTitle: '开机时长简报通知',
  bgChildDesc:
    '发送原生 Windows Toast 通知，汇总总耗时、固件/主路径/桌面后拆解、与上次同类型启动对比及主要拖慢项；点击可打开阶段瀑布图。',
  bgHibernateTitle: '休眠恢复通知',
  bgHibernateDesc:
    '注册一次性 Windows 计划任务，仅在休眠恢复时由系统唤醒事件（Power-Troubleshooter Event 1）触发，同步休眠恢复耗时并弹出简报通知后立即退出。',
  bgHibernateTaskNote: 'Windows 任务计划程序 · “BootTime Hibernate Resume”（普通权限，普通睡眠唤醒不触发）',
  bgHibernateCommandLabel: '计划任务命令',
  bgHibernateRegEnabled: '计划任务已启用',
  bgHibernateRegDisabled: '计划任务已禁用',
  bgHibernateRegNotRegistered: '未注册',
  bgHibernatePausedNote:
    '因「开机后检查任务」已关闭，计划任务当前已暂停移除；你的开关偏好已保留，重新开启上级任务后会自动恢复注册。',
  bgHibernateEnabledToast: '已开启休眠恢复通知（已注册 Windows 计划任务）。',
  bgHibernateDisabledToast: '已关闭休眠恢复通知（已移除 Windows 计划任务）。',
  bgDependsPill: '依赖于开机后检查任务',
  bgPausedNote:
    '因「开机后检查任务」已关闭，通知当前已暂停；你的开关偏好已保留，重新开启上级任务后自动恢复生效。',
  bgQuickEnableBtn: '一键开启检查任务与通知',
  bgWinMutedWarning:
    'Windows 系统设置中已关闭 BootTime 的通知权限，请前往系统设置重新开启以接收开机简报。',
  bgWinOpenNotifLink: '打开通知设置',
  bgIdentityTitle: 'Windows 系统设置集成与图标',
  bgIdentityRegistered: '身份与图标已注册',
  bgIdentityMissing: '未注册',
  bgSendTestBtn: '发送测试简报',
  bgOpenStartupSettingsBtn: 'Windows 启动设置',
  bgOpenNotifSettingsBtn: 'Windows 通知设置',
  bgRepairBtn: '修复注册信息',
  bgTestSentToast: '已发送一条测试开机简报通知。',
  bgIdentityRepairedToast: '已更新 Windows 应用身份、图标与协议处理器。',
  bgStartupEnabledToast: '已开启开机后检查任务。',
  bgStartupDisabledToast: '已关闭开机后检查任务（在 Windows 启动设置中保留为“关”）。',
  bgNotifyEnabledToast: '已开启开机时长简报通知。',
  bgNotifyDisabledToast: '已关闭开机时长简报通知。',
  bgBothEnabledToast: '已同时开启开机后检查任务与简报通知。',
  bgDemoSettingsOpened: '在桌面应用中将打开 Windows 系统设置（{uri}）。',

  // Launch Privileges (Administrator Mode)
  adminLaunchTitle: '启动时始终以管理员身份运行',
  adminLaunchDesc:
    '每次打开 BootTime 桌面窗口时自动请求管理员（UAC）提权，方便直接管理 HKLM / 计划任务 / 服务开机项。开机自启通知检测仍以普通权限静默运行，避免被 Windows 拦截。',
  adminStatusElevated: '当前为管理员权限',
  adminStatusStandard: '当前为标准权限',
  adminRestartBtn: '以管理员身份重启',
  adminEnabledToast: '已开启：下次打开 BootTime 时将自动请求管理员权限。',
  adminDisabledToast: '已关闭启动时自动请求管理员权限。',
  adminRestartingToast: '正在以管理员身份重启 BootTime...',
  adminAlreadyElevatedToast: 'BootTime 当前已处于管理员权限。',
  adminDemoElevatedToast: '演示预览：已模拟切换为管理员权限模式。',

  // First-run initialization & live refresh progress
  initTitle: '正在初始化 BootTime',
  initSubtitle: '首次运行正在构建本地历史数据库；后续启动将直接展示历史数据并在后台刷新。',
  initStageOpeningDb: '正在打开本地历史数据库…',
  initStageCheckingAccess: '正在检查事件日志读取权限…',
  initStageReadingTelemetry: '正在读取开机遥测事件…',
  initStageScanningStartup: '正在扫描开机项与自启项…',
  initStageCorrelating: '正在关联启动延迟历史…',
  initStageReady: '就绪',
  startupScanning: '正在刷新开机项…',

  // Updates & What's New
  updateCardTitle: '检查更新',
  updateCardSubtitle:
    '支持启动时或手动通过 HTTPS 检测 GitHub Releases，所有下载包均会严格校验 SHA256SUMS.txt。',
  updateEditionInstalled: '完整版（NSIS 安装包）',
  updateEditionPortable: '完整版（便携压缩包）',
  updateEditionCli: '仅 CLI + MCP 版',
  updateCurrentVersionLabel: '当前版本',
  updateLastCheckedLabel: '上次检测',
  updateNeverChecked: '尚未检测',
  updateAutoCheckOnBadge: '自动检测已开启',
  updateAutoCheckOffBadge: '自动检测已关闭',
  updateCheckBtn: '检查更新',
  updateCheckingBtn: '正在检查…',
  updateUpToDate: '当前已是最新版本（v{version}）。',
  updateAvailableStatus: '发现新版本：v{current} → v{latest}',
  updateViewNotesBtn: '查看更新',
  updateNowBtn: '立即更新',
  updateApplyingBtn: '正在准备更新…',
  updateStagePreparing: '正在准备更新…',
  updateStageChecksums: '正在获取 SHA256SUMS.txt…',
  updateStageDownloading: '正在下载安装包…',
  updateStageVerifying: '正在校验 SHA-256 哈希…',
  updateStageExtracting: '正在解压更新包…',
  updateStageLaunching: '正在启动一键原位更新…',
  updateStageCompleted: '正在重启完成升级…',
  updateSkippedLabel: '已静音 v{version} 的更新提醒',
  updateRestoreReminderBtn: '恢复提醒',
  updateSkippedToast: '已设为不再提示 v{version}。',
  updateRestoredToast: '已恢复更新提醒。',
  updateAppliedToast: '已完成 SHA-256 校验（{sha}），正在原位升级至 v{version} 并自动重启…',
  updateDemoAppliedToast: '演示模式：将校验 SHA-256 并更新至 v{version}（{asset}）。',
  updateDemoExternalLinkToast: '在桌面应用中将打开 {url}。',
  updateModalTitle: '发现新版本',
  updateSha256VerifiedHint: '执行前强制校验 SHA256SUMS.txt',
  updateNoNotes: '此版本未附带更新说明。',
  updateSkipVersionBtn: '不再提示此版本',
  updateViewGitHubBtn: '在 GitHub 查看',
  updateRemindLaterBtn: '稍后提醒',
  updateAutoCheckSettingsHint: '可随时关闭启动时自动检测：',
  updateAutoCheckTitle: '启动时自动检测更新',
  updateAutoCheckDesc:
    '打开 BootTime 时向 GitHub Releases 发起一次只读 HTTPS 请求；软件关闭后不会在后台检查。',
  updateAutoCheckEnabledToast: '已开启启动时自动检测更新。',
  updateAutoCheckDisabledToast: '已关闭启动时自动检测更新。',
  updateBadgeAvailable: '有更新',
  whatsNewTitle: '更新内容',
  whatsNewSubtitle: 'BootTime v3 近期版本迭代摘要。',
  whatsNewIncomingTab: '新版本 · v{version}',
  whatsNewCurrentTab: '当前 · v{version}',
  refreshingNow: '正在刷新…',
  lastRefreshedAt: '上次 {time}',
  lastRefreshedNever: '尚未刷新',
  lastRefreshedTooltip: '上次刷新时间：{time}',
};

export const translations: Record<Lang, Record<TranslationKeys, string>> = {
  'en-US': enUS,
  'zh-CN': zhCN,
};

export function detectInitialLang(): Lang {
  if (typeof window !== 'undefined') {
    try {
      const saved = window.localStorage.getItem(LANG_STORAGE_KEY);
      if (saved === 'en-US' || saved === 'zh-CN') return saved;
    } catch {
      // ignore storage errors
    }
    const navLang = (window.navigator?.language ?? '').toLowerCase();
    if (navLang.startsWith('zh')) return 'zh-CN';
  }
  return 'en-US';
}

export function persistLang(lang: Lang): void {
  if (typeof window === 'undefined') return;
  try {
    window.localStorage.setItem(LANG_STORAGE_KEY, lang);
  } catch {
    // ignore storage errors
  }
}

export function t(lang: Lang, key: TranslationKeys, vars?: Record<string, string | number>): string {
  const raw = translations[lang][key] ?? translations['en-US'][key] ?? key;
  if (!vars) return raw;
  return raw.replace(/\{(\w+)\}/g, (_, k: string) => String(vars[k] ?? `{${k}}`));
}
