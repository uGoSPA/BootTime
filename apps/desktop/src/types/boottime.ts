// Mirrors crates/boottime-core/src/model.rs and crates/boottime-storage/src/store.rs
// verbatim (all Rust serde field names and enum variants use snake_case).

export type ReadStatus = 'ok' | 'empty' | 'access_denied' | 'error';

export type BootType = 'cold' | 'fast_startup' | 'hibernate' | 'unknown';

export interface BootPhaseBreakdown {
  firmware_ms: number | null;
  hiber_read_ms?: number | null;
  kernel_init_ms: number | null;
  driver_init_ms: number | null;
  devices_init_ms: number | null;
  prefetch_init_ms: number | null;
  smss_init_ms: number | null;
  winlogon_init_ms: number | null;
  explorer_init_ms: number | null;
  shell_startup_ms: number | null;
  main_path_ms: number;
  post_boot_ms: number;
  total_ms: number;
  user_logon_wait_ms: number;
}

export interface BootDegradationInfo {
  delta_ms?: number | null;
  is_step: boolean;
  is_gradual: boolean;
  root_cause_identified: boolean;
}

export interface BootRecord {
  boot_id: string;
  boot_start_utc: string;
  recorded_at_utc: string;
  start_known: boolean;
  boot_start_raw: string | null;
  boot_type: BootType;
  is_degraded: boolean;
  degradation?: BootDegradationInfo | null;
  firmware_ms: number | null;
  phases: BootPhaseBreakdown;
  startup_apps_count: number;
}

export interface CurrentBootInfo {
  last_boot_utc: string;
  firmware_ms: number | null;
  current_user_sid: string;
}

export type SlowdownKind =
  | 'app'
  | 'driver'
  | 'service'
  | 'core_system'
  | 'prefetch'
  | 'background_prefetch'
  | 'machine_policy'
  | 'user_policy'
  | 'device'
  | 'session_manager';

export type SlowdownPlacement = 'before_desktop' | 'unknown';

export interface SlowdownItem {
  boot_start_raw: string;
  event_id: number;
  kind: SlowdownKind;
  placement: SlowdownPlacement;
  name: string;
  friendly_name: string | null;
  display_name: string;
  total_ms: number;
  degradation_ms: number;
}

export interface AttributedRunCommand {
  command: string;
  executable_path: string | null;
  process_id: number;
  started_utc: string;
  after_desktop_ms: number;
  launch_duration_ms: number | null;
}

export type AttributionState =
  | 'ok'
  | 'log_unreadable'
  | 'no_boot_start'
  | 'out_of_range'
  | 'no_session'
  | 'late_only'
  | 'ambiguous'
  | 'other_user';

export interface AttributionPart {
  state: AttributionState;
  commands: AttributedRunCommand[];
  logon_at_utc: string | null;
  ambiguous_times: string[];
  later_logon_count: number;
}

export interface StartupAttribution {
  pre_desktop: AttributionPart;
  post_desktop: AttributionPart;
}

export type StartupSourceKind =
  | 'registry_run'
  | 'registry_run_once'
  | 'registry_policy_run'
  | 'startup_folder'
  | 'msix_startup_task'
  | 'scheduled_task'
  | 'windows_service'
  | 'advanced_autorun';

export type StartupTier = 'default' | 'advanced';

export type StartupScope = 'current_user' | 'machine';

export type StartupState = 'enabled' | 'disabled' | 'unknown';

export type ControlCapability =
  | 'toggleable'
  | 'elevation_required'
  | 'read_only'
  | 'system_protected'
  | 'policy_managed';

export type StartupTrigger =
  | 'boot'
  | 'logon'
  | 'time'
  | 'event'
  | 'shell_load'
  | 'application_launch'
  | 'other';

export interface StartupItem {
  id: string;
  name: string;
  source_kind: StartupSourceKind;
  tier: StartupTier;
  scope: StartupScope;
  state: StartupState;
  control_capability: ControlCapability;
  location: string;
  command: string;
  executable_path: string | null;
  exists: boolean | null;
  publisher: string | null;
  description: string | null;
  triggers: StartupTrigger[];
  requires_elevation: boolean;
  observed_delay_ms: number | null;
  observed_launch_ms: number | null;
}

export type CoverageStatus = 'complete' | 'partial' | 'unavailable' | 'access_denied';

export interface StartupSourceResult {
  source_id: string;
  source_kind: StartupSourceKind;
  tier: StartupTier;
  status: CoverageStatus;
  items: StartupItem[];
  error_message: string | null;
}

export interface StartupInventory {
  scanned_at_utc: string;
  include_advanced: boolean;
  sources: StartupSourceResult[];
  items: StartupItem[];
}

export interface ChangeBaseline {
  id: string;
  changed_at_utc: string;
  startup_item_id: string;
  startup_item_name: string;
  source_kind: StartupSourceKind;
  previous_state: StartupState;
  new_state: StartupState;
  note: string | null;
}

export interface PhaseDelta {
  phase: string;
  before_ms: number | null;
  after_ms: number | null;
  delta_ms: number;
  delta_pct: number | null;
}

export interface StartupInventoryDiff {
  added: StartupItem[];
  removed: StartupItem[];
  enabled: StartupItem[];
  disabled: StartupItem[];
  unchanged_count: number;
}

export interface BootComparison {
  before_label: string;
  after_label: string;
  before_boot_count: number;
  after_boot_count: number;
  phase_deltas: PhaseDelta[];
  startup_diff: StartupInventoryDiff | null;
}

export interface SlowdownRankingEntry {
  key: string;
  display_name: string;
  kind: SlowdownKind;
  occurrences: number;
  total_boots_sampled: number;
  avg_degradation_ms: number;
  max_degradation_ms: number;
  avg_total_ms: number;
  linked_startup_item_id: string | null;
}

export interface PhaseWaterfallEntry {
  phase: string;
  label: string;
  duration_ms: number | null;
  start_offset_ms: number | null;
  is_summary: boolean;
  is_firmware: boolean;
}

export type AclState = 'granted' | 'not_granted' | 'unknown';

export interface AclStatus {
  state: AclState;
  backup_exists: boolean;
  message: string | null;
}

export interface ToggleOutcome {
  previous_state: StartupState;
  new_state: StartupState;
  verified: boolean;
  message: string | null;
}

// Mirrors crates/boottime-storage/src/store.rs
export interface HistoryStats {
  boot_count: number;
  oldest_boot_utc: string | null;
  newest_boot_utc: string | null;
  snapshot_count: number;
  baseline_count: number;
}

// Composite IPC DTOs matching tauri-shell verbatim
export interface BootOverviewDto {
  current_boot: CurrentBootInfo | null;
  firmware_ms: number | null;
  pending_current_boot: boolean;
  acl: AclStatus;
  stats: HistoryStats;
  latest_boot: BootRecord | null;
  db_path: string;
  log_path: string;
}

export interface BootDetailDto {
  boot: BootRecord;
  phases: PhaseWaterfallEntry[];
  slowdowns: SlowdownItem[];
  attribution: StartupAttribution | null;
}

export interface ToggleResultDto {
  outcome: ToggleOutcome;
  baseline: ChangeBaseline;
}

export interface McpConfigDto {
  command: string;
  args: string[];
  json_config: string;
  ai_prompt: string;
  tools: string[];
}

// IPC parameter types (camelCase, mapped automatically by Tauri v2)
export interface ListBootsArgs {
  limit?: number;
}

export interface GetBootDetailArgs {
  bootId?: string;
}

export interface CompareBootsArgs {
  beforeBootId?: string;
  afterBootId?: string;
  baselineId?: string;
  window?: number;
}

export interface GetSlowdownRankingArgs {
  limitBoots?: number;
  top?: number;
}

export interface ListStartupItemsArgs {
  includeAdvanced?: boolean;
}

export interface ToggleStartupItemArgs {
  itemId: string;
  enabled: boolean;
  note?: string;
}

export interface ListChangeHistoryArgs {
  limit?: number;
}

export type StartupRegistrationState = 'not_registered' | 'enabled' | 'disabled';

export interface BackgroundSettings {
  startup_task_enabled: boolean;
  startup_registration: StartupRegistrationState;
  startup_command: string | null;
  post_boot_notify_enabled: boolean;
  effective_post_boot_notify: boolean;
  hibernate_notify_enabled: boolean;
  hibernate_task_registration: StartupRegistrationState;
  hibernate_task_command: string | null;
  effective_hibernate_notify: boolean;
  windows_app_identity_registered: boolean;
  windows_notifications_enabled: boolean | null;
  last_notified_boot_id: string | null;
  last_post_boot_run_utc: string | null;
  is_elevated: boolean;
  always_run_as_admin: boolean;
}

export interface LaunchTarget {
  page: string;
  boot_id: string | null;
}

export type InstallEdition = 'full_installed' | 'full_portable' | 'cli_only';

export type UpdateArch = 'x64' | 'arm64';

export interface ReleaseAsset {
  name: string;
  download_url: string;
  size: number;
}

export interface ReleaseInfo {
  tag_name: string;
  version: string;
  name: string;
  body: string;
  localized_notes?: Record<string, string>;
  html_url: string;
  published_at: string | null;
  prerelease: boolean;
  assets: ReleaseAsset[];
}

export interface UpdateSettings {
  current_version: string;
  edition: InstallEdition;
  arch: UpdateArch;
  auto_check_updates: boolean;
  include_prereleases: boolean;
  skipped_version: string | null;
  last_checked_utc: string | null;
}

export interface UpdateCheckResult {
  current_version: string;
  edition: InstallEdition;
  arch: UpdateArch;
  update_available: boolean;
  is_skipped: boolean;
  should_notify: boolean;
  latest: ReleaseInfo | null;
  asset_name: string | null;
  checked_at_utc: string;
}

export interface UpdateApplyOutcome {
  applied_version: string;
  edition: InstallEdition;
  asset_name: string;
  sha256: string;
  requires_restart: boolean;
  message: string;
}

export type UpdateProgressStage =
  | 'preparing'
  | 'downloading_checksums'
  | 'downloading_asset'
  | 'verifying_checksum'
  | 'extracting'
  | 'launching'
  | 'completed';

export interface UpdateProgress {
  stage: UpdateProgressStage;
  percent: number | null;
  downloaded_bytes: number;
  total_bytes: number | null;
  asset_name: string;
}

export interface SystemAppearance {
  supports_system_accent: boolean;
  supports_mica?: boolean;
  windows_build: number | null;
  accent_hex: string | null;
  accent_light_hex: string | null;
  accent_dark_hex: string | null;
  transparency_enabled?: boolean | null;
  always_show_scrollbars?: boolean | null;
}

export interface WindowVisualEffectsResult {
  mica_applied: boolean;
}

export type LoadProgressStage =
  | 'opening_db'
  | 'checking_access'
  | 'reading_telemetry'
  | 'scanning_startup'
  | 'correlating'
  | 'ready';

export interface LoadProgressDto {
  stage: LoadProgressStage;
  percent: number;
}

export interface DashboardSnapshotDto {
  from_cache: boolean;
  has_cached_data: boolean;
  overview: BootOverviewDto;
  boots: BootRecord[];
  ranking: SlowdownRankingEntry[];
  baselines: ChangeBaseline[];
  inventory: StartupInventory | null;
}

export interface ExportHistoryResultDto {
  path: string;
  file_name: string;
  bytes: number;
  boot_count: number;
}

export interface ExportLogResultDto {
  path: string;
  file_name: string;
  bytes: number;
  line_count: number;
}

export interface HistoryArchiveDto {
  format_version: number;
  exported_at_utc: string;
  stats: HistoryStats;
  boots: BootRecord[];
  slowdowns_by_boot: Record<string, SlowdownItem[]>;
  attributions_by_boot?: Record<string, StartupAttribution>;
  baselines: ChangeBaseline[];
  startup_snapshots: StartupInventory[];
  latest_startup_snapshot: StartupInventory | null;
}

export type ConflictPolicy = 'keep_local' | 'overwrite_with_imported';

export interface SnapshotConflictKey {
  scanned_at_utc: string;
  include_advanced: boolean;
}

export interface ImportPlanDto {
  archive_format_version: number;
  new_boots: number;
  identical_boots: number;
  conflicting_boot_ids: string[];
  new_baselines: number;
  identical_baselines: number;
  conflicting_baseline_ids: string[];
  new_snapshots: number;
  identical_snapshots: number;
  conflicting_snapshots: SnapshotConflictKey[];
}

export interface ImportReportDto {
  policy: ConflictPolicy;
  boots_inserted: number;
  boots_overwritten: number;
  boots_skipped: number;
  baselines_inserted: number;
  baselines_overwritten: number;
  baselines_skipped: number;
  snapshots_inserted: number;
  snapshots_overwritten: number;
  snapshots_skipped: number;
}

export interface PickedHistoryImportDto {
  token: string;
  file_name: string;
  plan: ImportPlanDto;
}

export interface ClientActionOutcome {
  simulated: boolean;
}

export type RelaunchOutcome =
  | { status: 'restarting' }
  | { status: 'already_elevated' }
  | { status: 'simulated'; settings: BackgroundSettings };

export interface BootTimeClient {
  /** Purely presentational badge flag for Demo Mode UI; callers must not branch behavior on it. */
  isDemo: boolean;
  getCachedDashboard(): Promise<DashboardSnapshotDto>;
  refreshLiveDashboard(
    onProgress?: (progress: LoadProgressDto) => void,
  ): Promise<DashboardSnapshotDto>;
  getBootOverview(): Promise<BootOverviewDto>;
  listBoots(args?: ListBootsArgs): Promise<BootRecord[]>;
  getBootDetail(args?: GetBootDetailArgs): Promise<BootDetailDto>;
  compareBoots(args?: CompareBootsArgs): Promise<BootComparison>;
  getSlowdownRanking(args?: GetSlowdownRankingArgs): Promise<SlowdownRankingEntry[]>;
  listStartupItems(args?: ListStartupItemsArgs): Promise<StartupInventory>;
  toggleStartupItem(args: ToggleStartupItemArgs): Promise<ToggleResultDto>;
  listChangeHistory(args?: ListChangeHistoryArgs): Promise<ChangeBaseline[]>;
  getAclStatus(): Promise<AclStatus>;
  grantAcl(): Promise<AclStatus>;
  restoreAcl(): Promise<AclStatus>;
  getMcpConfig(): Promise<McpConfigDto>;
  exportHistoryJson(): Promise<string>;
  exportHistoryToFile(): Promise<ExportHistoryResultDto>;
  exportLogsToFile(): Promise<ExportLogResultDto>;
  revealExportedFile(path: string): Promise<ClientActionOutcome>;
  planHistoryImport(rawJson: string): Promise<ImportPlanDto>;
  applyHistoryImport(rawJson: string, policy: ConflictPolicy): Promise<ImportReportDto>;
  pickAndPlanHistoryImport?(
    title: string,
    filterLabel: string,
  ): Promise<PickedHistoryImportDto | null>;
  applyStagedHistoryImport?(token: string, policy: ConflictPolicy): Promise<ImportReportDto>;
  clearStagedHistoryImport?(token: string): Promise<void>;
  getBackgroundSettings(): Promise<BackgroundSettings>;
  setStartupTaskEnabled(enabled: boolean): Promise<BackgroundSettings>;
  setPostBootNotifyEnabled(enabled: boolean): Promise<BackgroundSettings>;
  setHibernateNotifyEnabled(enabled: boolean): Promise<BackgroundSettings>;
  setPreferredLanguage(lang: string): Promise<void>;
  sendTestBootNotification(lang?: string): Promise<void>;
  repairWindowsIdentity(): Promise<BackgroundSettings>;
  setAlwaysRunAsAdmin(enabled: boolean): Promise<BackgroundSettings>;
  relaunchAsAdmin(): Promise<RelaunchOutcome>;
  openWindowsSettings(uri: string): Promise<ClientActionOutcome>;
  getLaunchTarget(): Promise<LaunchTarget | null>;
  getSystemAppearance(): Promise<SystemAppearance>;
  setWindowVisualEffects?(
    transparency: boolean,
    darkMode: boolean,
  ): Promise<WindowVisualEffectsResult>;
  getUpdateSettings(): Promise<UpdateSettings>;
  setAutoCheckUpdates(enabled: boolean): Promise<UpdateSettings>;
  setIncludePrereleases(enabled: boolean): Promise<UpdateSettings>;
  skipUpdateVersion(version: string | null): Promise<UpdateSettings>;
  checkForUpdates(): Promise<UpdateCheckResult>;
  applyUpdate(
    release: ReleaseInfo,
    onProgress?: (progress: UpdateProgress) => void,
  ): Promise<UpdateApplyOutcome>;
  openExternalUrl(url: string): Promise<ClientActionOutcome>;
}
