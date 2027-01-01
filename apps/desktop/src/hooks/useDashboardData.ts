import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { t, type Lang } from '../i18n';
import type {
  BootOverviewDto,
  BootRecord,
  BootTimeClient,
  ChangeBaseline,
  DashboardSnapshotDto,
  LoadProgressDto,
  McpConfigDto,
  SlowdownRankingEntry,
  StartupInventory,
  StartupItem,
} from '../types/boottime';
import { filterStartupInventory } from '../utils/startupFilter';
import type { PushToastFn } from './useAppShell';

const LAST_REFRESHED_STORAGE_KEY = 'boottime.lastRefreshedAt';
const MIN_REFRESH_SPIN_MS = 550;

function readLastRefreshedAt(): string | null {
  if (typeof window === 'undefined') return null;
  try {
    const raw = window.localStorage.getItem(LAST_REFRESHED_STORAGE_KEY);
    return raw && !Number.isNaN(new Date(raw).getTime()) ? raw : null;
  } catch {
    return null;
  }
}

function persistLastRefreshedAt(iso: string): void {
  if (typeof window === 'undefined') return;
  try {
    window.localStorage.setItem(LAST_REFRESHED_STORAGE_KEY, iso);
  } catch {
    // ignore storage errors
  }
}

export interface UseDashboardDataOptions {
  client: BootTimeClient;
  lang: Lang;
  pushToast: PushToastFn;
  onRefreshAuxData: () => Promise<void>;
}

/**
 * Owns dashboard bootstrap (cache-first + background live refresh), startup inventory caching and
 * toggling, Event Log ACL management, and MCP configuration.
 */
export function useDashboardData({
  client,
  lang,
  pushToast,
  onRefreshAuxData,
}: UseDashboardDataOptions) {
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [loadProgress, setLoadProgress] = useState<LoadProgressDto | null>(null);
  const [minSpinActive, setMinSpinActive] = useState(true);
  const [lastRefreshedAt, setLastRefreshedAt] = useState<string | null>(() => readLastRefreshedAt());
  const [refreshNonce, setRefreshNonce] = useState(0);
  const [error, setError] = useState<string | null>(null);

  const [overview, setOverview] = useState<BootOverviewDto | null>(null);
  const [boots, setBoots] = useState<BootRecord[]>([]);
  const [ranking, setRanking] = useState<SlowdownRankingEntry[]>([]);
  const [baselines, setBaselines] = useState<ChangeBaseline[]>([]);
  const [mcpConfig, setMcpConfig] = useState<McpConfigDto | null>(null);

  // Startup Manager state (always caches full inventory so toggling advanced is 0ms)
  const [includeAdvanced, setIncludeAdvanced] = useState(false);
  const [fullInventory, setFullInventory] = useState<StartupInventory | null>(null);
  const [startupScanning, setStartupScanning] = useState(false);
  const [togglingItemId, setTogglingItemId] = useState<string | null>(null);
  const [aclAction, setAclAction] = useState<'grant' | 'revoke' | null>(null);

  const spinTimerRef = useRef<number | null>(null);
  const hasOverviewRef = useRef(false);
  const onRefreshAuxRef = useRef(onRefreshAuxData);
  onRefreshAuxRef.current = onRefreshAuxData;

  const visibleInventory = useMemo(
    () => filterStartupInventory(fullInventory, includeAdvanced),
    [fullInventory, includeAdvanced],
  );

  const startVisualSpin = useCallback(() => {
    setMinSpinActive(true);
    if (spinTimerRef.current !== null) {
      window.clearTimeout(spinTimerRef.current);
    }
    spinTimerRef.current = window.setTimeout(() => {
      setMinSpinActive(false);
      spinTimerRef.current = null;
    }, MIN_REFRESH_SPIN_MS);
  }, []);

  useEffect(() => {
    return () => {
      if (spinTimerRef.current !== null) {
        window.clearTimeout(spinTimerRef.current);
      }
    };
  }, []);

  const applyDashboardSnapshot = useCallback((snap: DashboardSnapshotDto) => {
    setOverview(snap.overview);
    hasOverviewRef.current = true;
    setBoots(snap.boots);
    setRanking(snap.ranking);
    setBaselines(snap.baselines);
    if (snap.inventory) {
      setFullInventory(snap.inventory);
    }
  }, []);

  const loadAuxAndMcp = useCallback(async () => {
    await Promise.allSettled([
      client.getMcpConfig().then((cfg) => setMcpConfig(cfg)),
      onRefreshAuxRef.current(),
    ]);
  }, [client]);

  const reloadCachedDashboard = useCallback(async () => {
    try {
      const snap = await client.getCachedDashboard();
      if (snap.has_cached_data) {
        applyDashboardSnapshot(snap);
        setRefreshNonce((n) => n + 1);
      }
    } catch (err) {
      pushToast('error', err instanceof Error ? err.message : String(err));
    }
  }, [client, applyDashboardSnapshot, pushToast]);

  const refreshLive = useCallback(
    async (isManualRefresh = false, showInitProgress = false) => {
      try {
        startVisualSpin();
        if (isManualRefresh) setRefreshing(true);
        else if (showInitProgress || !hasOverviewRef.current) setLoading(true);
        else setRefreshing(true);
        setStartupScanning(true);
        setError(null);

        const [snap] = await Promise.all([
          client.refreshLiveDashboard((progress) => {
            setLoadProgress(progress);
          }),
          loadAuxAndMcp(),
        ]);

        applyDashboardSnapshot(snap);

        const nowIso = new Date().toISOString();
        setLastRefreshedAt(nowIso);
        persistLastRefreshedAt(nowIso);
        setRefreshNonce((n) => n + 1);
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        if (!hasOverviewRef.current) {
          setError(msg);
        } else {
          pushToast('error', msg);
        }
      } finally {
        setLoading(false);
        setRefreshing(false);
        setStartupScanning(false);
      }
    },
    [client, applyDashboardSnapshot, loadAuxAndMcp, pushToast, startVisualSpin],
  );

  useEffect(() => {
    let cancelled = false;

    const bootstrap = async () => {
      try {
        const [cached] = await Promise.all([client.getCachedDashboard(), loadAuxAndMcp()]);
        if (cancelled) return;

        if (cached.has_cached_data) {
          applyDashboardSnapshot(cached);
          setLoading(false);
          void refreshLive(false, false);
        } else {
          setLoading(true);
          setLoadProgress({ stage: 'opening_db', percent: 8 });
          await refreshLive(false, true);
        }
      } catch {
        if (cancelled) return;
        setLoading(true);
        setLoadProgress({ stage: 'opening_db', percent: 8 });
        await refreshLive(false, true);
      }
    };

    void bootstrap();
    return () => {
      cancelled = true;
    };
  }, [client, applyDashboardSnapshot, loadAuxAndMcp, refreshLive]);

  // Toggle advanced/system autoruns instantaneously when fullInventory is already cached
  const handleIncludeAdvancedChange = useCallback(
    async (value: boolean) => {
      setIncludeAdvanced(value);
      if (!value || fullInventory?.include_advanced) {
        return;
      }
      try {
        setStartupScanning(true);
        const nextInv = await client.listStartupItems({ includeAdvanced: true });
        setFullInventory(nextInv);
      } catch (err) {
        pushToast('error', err instanceof Error ? err.message : String(err));
      } finally {
        setStartupScanning(false);
      }
    },
    [client, fullInventory, pushToast],
  );

  const handleToggleItem = useCallback(
    async (item: StartupItem, enabled: boolean) => {
      try {
        setTogglingItemId(item.id);
        await client.toggleStartupItem({
          itemId: item.id,
          enabled,
        });
        const [nextInv, nextBaselines, nextOverview] = await Promise.all([
          client.listStartupItems({ includeAdvanced: true }),
          client.listChangeHistory({ limit: 50 }),
          client.getBootOverview(),
        ]);
        setFullInventory(nextInv);
        setBaselines(nextBaselines);
        setOverview(nextOverview);
        pushToast(
          'success',
          t(lang, enabled ? 'toggleConfirmEnabled' : 'toggleConfirmDisabled', {
            name: item.name,
          }),
        );
      } catch (err) {
        pushToast(
          'error',
          `${t(lang, 'toggleFailed')}: ${err instanceof Error ? err.message : String(err)}`,
        );
      } finally {
        setTogglingItemId(null);
      }
    },
    [client, lang, pushToast],
  );

  const handleGrantAcl = useCallback(async () => {
    try {
      setAclAction('grant');
      const nextAcl = await client.grantAcl();
      setOverview((prev) => (prev ? { ...prev, acl: nextAcl } : prev));
      pushToast('success', t(lang, 'aclGrantedToast'));
    } catch (err) {
      pushToast('error', err instanceof Error ? err.message : String(err));
    } finally {
      setAclAction(null);
    }
  }, [client, lang, pushToast]);

  const handleRestoreAcl = useCallback(async () => {
    try {
      setAclAction('revoke');
      const nextAcl = await client.restoreAcl();
      setOverview((prev) => (prev ? { ...prev, acl: nextAcl } : prev));
      pushToast('info', t(lang, 'aclRestoredToast'));
    } catch (err) {
      pushToast('error', err instanceof Error ? err.message : String(err));
    } finally {
      setAclAction(null);
    }
  }, [client, lang, pushToast]);

  return {
    loading,
    refreshing,
    loadProgress,
    minSpinActive,
    lastRefreshedAt,
    refreshNonce,
    error,
    overview,
    boots,
    ranking,
    baselines,
    mcpConfig,
    includeAdvanced,
    visibleInventory,
    startupScanning,
    togglingItemId,
    aclAction,
    refreshLive,
    reloadCachedDashboard,
    handleIncludeAdvancedChange,
    handleToggleItem,
    handleGrantAcl,
    handleRestoreAcl,
  };
}
