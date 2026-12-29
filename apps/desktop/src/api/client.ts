import type {
  AclStatus,
  BootComparison,
  BootDetailDto,
  BootOverviewDto,
  BootRecord,
  BootTimeClient,
  ChangeBaseline,
  CompareBootsArgs,
  GetBootDetailArgs,
  GetSlowdownRankingArgs,
  ListBootsArgs,
  ListChangeHistoryArgs,
  ListStartupItemsArgs,
  McpConfigDto,
  SlowdownRankingEntry,
  StartupInventory,
  ToggleResultDto,
  ToggleStartupItemArgs,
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
  };
}

let cachedClient: BootTimeClient | null = null;

export function getBootTimeClient(): BootTimeClient {
  if (!cachedClient) {
    cachedClient = isTauriRuntime() ? createTauriClient() : createMockClient();
  }
  return cachedClient;
}
