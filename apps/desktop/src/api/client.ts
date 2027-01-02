import type {
  AclStatus,
  BackgroundSettings,
  BootComparison,
  BootDetailDto,
  BootOverviewDto,
  BootRecord,
  BootTimeClient,
  ChangeBaseline,
  ClientActionOutcome,
  CompareBootsArgs,
  ConflictPolicy,
  DashboardSnapshotDto,
  ExportHistoryResultDto,
  ExportLogResultDto,
  GetBootDetailArgs,
  GetSlowdownRankingArgs,
  ImportPlanDto,
  ImportReportDto,
  LaunchTarget,
  ListBootsArgs,
  ListChangeHistoryArgs,
  ListStartupItemsArgs,
  LoadProgressDto,
  McpConfigDto,
  PickedHistoryImportDto,
  RelaunchOutcome,
  ReleaseInfo,
  SlowdownRankingEntry,
  StartupInventory,
  SystemAppearance,
  ToggleResultDto,
  ToggleStartupItemArgs,
  UpdateApplyOutcome,
  UpdateCheckResult,
  UpdateProgress,
  UpdateSettings,
  WindowVisualEffectsResult,
} from '../types/boottime';
import { createMockClient } from './mockClient';

type InvokeFn = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function resolveInvoke(): Promise<InvokeFn> {
  const mod = await import('@tauri-apps/api/core');
  return mod.invoke as InvokeFn;
}

function createTauriClient(): BootTimeClient {
  let invokePromise: Promise<InvokeFn> | null = null;

  const call = async <T>(cmd: string, args?: Record<string, unknown>): Promise<T> => {
    if (!invokePromise) {
      invokePromise = resolveInvoke();
    }
    const invoke = await invokePromise;
    return invoke<T>(cmd, args);
  };

  return {
    isDemo: false,
    getCachedDashboard: () => call<DashboardSnapshotDto>('get_cached_dashboard'),
    refreshLiveDashboard: async (onProgress?: (progress: LoadProgressDto) => void) => {
      let unlisten: (() => void) | null = null;
      try {
        if (onProgress) {
          const eventMod = await import('@tauri-apps/api/event');
          unlisten = await eventMod.listen<LoadProgressDto>(
            'boottime://load-progress',
            (event) => {
              onProgress(event.payload);
            },
          );
        }
        return await call<DashboardSnapshotDto>('refresh_live_dashboard');
      } finally {
        if (unlisten) {
          unlisten();
        }
      }
    },
    getBootOverview: () => call<BootOverviewDto>('get_boot_overview'),
    listBoots: (args?: ListBootsArgs) => call<BootRecord[]>('list_boots', args ? { ...args } : {}),
    getBootDetail: (args?: GetBootDetailArgs) =>
      call<BootDetailDto>('get_boot_detail', args ? { ...args } : {}),
    compareBoots: (args?: CompareBootsArgs) =>
      call<BootComparison>('compare_boots', args ? { ...args } : {}),
    getSlowdownRanking: (args?: GetSlowdownRankingArgs) =>
      call<SlowdownRankingEntry[]>('get_slowdown_ranking', args ? { ...args } : {}),
    listStartupItems: (args?: ListStartupItemsArgs) =>
      call<StartupInventory>('list_startup_items', args ? { ...args } : {}),
    toggleStartupItem: (args: ToggleStartupItemArgs) =>
      call<ToggleResultDto>('toggle_startup_item', { ...args }),
    listChangeHistory: (args?: ListChangeHistoryArgs) =>
      call<ChangeBaseline[]>('list_change_history', args ? { ...args } : {}),
    getAclStatus: () => call<AclStatus>('get_acl_status'),
    grantAcl: () => call<AclStatus>('grant_acl'),
    restoreAcl: () => call<AclStatus>('restore_acl'),
    getMcpConfig: () => call<McpConfigDto>('get_mcp_config'),
    exportHistoryJson: () => call<string>('export_history_json'),
    exportHistoryToFile: () => call<ExportHistoryResultDto>('export_history_to_file'),
    exportLogsToFile: () => call<ExportLogResultDto>('export_logs_to_file'),
    revealExportedFile: async (path: string): Promise<ClientActionOutcome> => {
      await call<void>('reveal_exported_file', { path });
      return { simulated: false };
    },
    planHistoryImport: (rawJson: string) => call<ImportPlanDto>('plan_history_import', { rawJson }),
    applyHistoryImport: (rawJson: string, policy: ConflictPolicy) =>
      call<ImportReportDto>('apply_history_import', { rawJson, policy }),
    pickAndPlanHistoryImport: (title: string, filterLabel: string) =>
      call<PickedHistoryImportDto | null>('pick_and_plan_history_import', { title, filterLabel }),
    applyStagedHistoryImport: (token: string, policy: ConflictPolicy) =>
      call<ImportReportDto>('apply_staged_history_import', { token, policy }),
    clearStagedHistoryImport: (token: string) =>
      call<void>('clear_staged_history_import', { token }),
    getBackgroundSettings: () => call<BackgroundSettings>('get_background_settings'),
    setStartupTaskEnabled: (enabled: boolean) =>
      call<BackgroundSettings>('set_startup_task_enabled', { enabled }),
    setPostBootNotifyEnabled: (enabled: boolean) =>
      call<BackgroundSettings>('set_post_boot_notify_enabled', { enabled }),
    setHibernateNotifyEnabled: (enabled: boolean) =>
      call<BackgroundSettings>('set_hibernate_notify_enabled', { enabled }),
    setPreferredLanguage: (lang: string) => call<void>('set_preferred_language', { lang }),
    sendTestBootNotification: (lang?: string) =>
      call<void>('send_test_boot_notification', lang ? { lang } : {}),
    repairWindowsIdentity: () => call<BackgroundSettings>('repair_windows_identity'),
    setAlwaysRunAsAdmin: (enabled: boolean) =>
      call<BackgroundSettings>('set_always_run_as_admin', { enabled }),
    relaunchAsAdmin: async (): Promise<RelaunchOutcome> => {
      const relaunched = await call<boolean>('relaunch_as_admin');
      return { status: relaunched ? 'restarting' : 'already_elevated' };
    },
    openWindowsSettings: async (uri: string): Promise<ClientActionOutcome> => {
      await call<void>('open_windows_settings', { uri });
      return { simulated: false };
    },
    getLaunchTarget: () => call<LaunchTarget | null>('get_launch_target'),
    getSystemAppearance: () => call<SystemAppearance>('get_system_appearance'),
    setWindowVisualEffects: (transparency: boolean, darkMode: boolean) =>
      call<WindowVisualEffectsResult>('set_window_visual_effects', { transparency, darkMode }),
    getUpdateSettings: () => call<UpdateSettings>('get_update_settings'),
    setAutoCheckUpdates: (enabled: boolean) =>
      call<UpdateSettings>('set_auto_check_updates', { enabled }),
    setIncludePrereleases: (enabled: boolean) =>
      call<UpdateSettings>('set_include_prereleases', { enabled }),
    skipUpdateVersion: (version: string | null) =>
      call<UpdateSettings>('skip_update_version', { version }),
    checkForUpdates: () => call<UpdateCheckResult>('check_for_updates'),
    applyUpdate: async (
      release: ReleaseInfo,
      onProgress?: (progress: UpdateProgress) => void,
    ) => {
      let unlisten: (() => void) | null = null;
      try {
        if (onProgress) {
          const eventMod = await import('@tauri-apps/api/event');
          unlisten = await eventMod.listen<UpdateProgress>(
            'boottime://update-progress',
            (event) => {
              onProgress(event.payload);
            },
          );
        }
        return await call<UpdateApplyOutcome>('apply_update', { release });
      } finally {
        if (unlisten) {
          unlisten();
        }
      }
    },
    openExternalUrl: async (url: string): Promise<ClientActionOutcome> => {
      await call<void>('open_external_url', { url });
      return { simulated: false };
    },
  };
}

let cachedClient: BootTimeClient | null = null;

export function getBootTimeClient(): BootTimeClient {
  if (!cachedClient) {
    cachedClient = isTauriRuntime() ? createTauriClient() : createMockClient();
  }
  return cachedClient;
}
