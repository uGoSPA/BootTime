import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { getBootTimeClient } from './api/client';
import { InitProgressView } from './components/InitProgressView';
import { Layout, type NavPage } from './components/Layout';
import { UpdateModal } from './components/UpdateModal';
import { ToastStack, type ToastMessage } from './components/ui/Badges';
import { detectInitialLang, persistLang, t, type Lang } from './i18n';
import { AboutPage, APP_VERSION } from './pages/AboutPage';
import { OverviewPage } from './pages/OverviewPage';
import { SettingsAiPage } from './pages/SettingsAiPage';
import { StartupManagerPage } from './pages/StartupManagerPage';
import {
  WaterfallComparePage,
  type CompareSubMode,
  type WaterfallMode,
} from './pages/WaterfallComparePage';
import type {
  BackgroundSettings,
  BootComparison,
  BootDetailDto,
  BootOverviewDto,
  BootRecord,
  ChangeBaseline,
  DashboardSnapshotDto,
  ExportHistoryResultDto,
  LoadProgressDto,
  McpConfigDto,
  SlowdownRankingEntry,
  StartupInventory,
  StartupItem,
  SystemAppearance,
  UpdateCheckResult,
  UpdateProgress,
  UpdateSettings,
} from './types/boottime';
import { applyAccent, getInitialAccent, type AccentPreference } from './utils/accent';
import { handleAppContextMenu } from './utils/contextMenu';
import { filterStartupInventory } from './utils/startupFilter';
import { applyTheme, getInitialTheme, resolveDarkMode, type ThemePreference } from './utils/theme';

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

export function App() {
  const client = useRef(getBootTimeClient()).current;

  const [activePage, setActivePage] = useState<NavPage>('overview');
  const [lang, setLang] = useState<Lang>(() => detectInitialLang());
  const [theme, setTheme] = useState<ThemePreference>(() => getInitialTheme());
  const [accent, setAccent] = useState<AccentPreference>(() => getInitialAccent());
  const [systemAppearance, setSystemAppearance] = useState<SystemAppearance | null>(null);

  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [loadProgress, setLoadProgress] = useState<LoadProgressDto | null>(null);
  const [minSpinActive, setMinSpinActive] = useState(true);
  const [lastRefreshedAt, setLastRefreshedAt] = useState<string | null>(() => readLastRefreshedAt());
  const [refreshNonce, setRefreshNonce] = useState(0);
  const spinTimerRef = useRef<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  const [overview, setOverview] = useState<BootOverviewDto | null>(null);
  const [boots, setBoots] = useState<BootRecord[]>([]);
  const [ranking, setRanking] = useState<SlowdownRankingEntry[]>([]);
  const [baselines, setBaselines] = useState<ChangeBaseline[]>([]);
  const [mcpConfig, setMcpConfig] = useState<McpConfigDto | null>(null);
  const [backgroundSettings, setBackgroundSettings] = useState<BackgroundSettings | null>(null);
  const [bgBusy, setBgBusy] = useState(false);

  // Update & What's New state
  const [updateSettings, setUpdateSettings] = useState<UpdateSettings | null>(null);
  const [updateCheck, setUpdateCheck] = useState<UpdateCheckResult | null>(null);
  const [updateModalOpen, setUpdateModalOpen] = useState(false);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [applyingUpdate, setApplyingUpdate] = useState(false);
  const [updateProgress, setUpdateProgress] = useState<UpdateProgress | null>(null);
  const [updateBusy, setUpdateBusy] = useState(false);
  const autoCheckedRef = useRef(false);

  // Waterfall & Compare state
  const [waterfallMode, setWaterfallMode] = useState<WaterfallMode>('single');
  const [selectedBootId, setSelectedBootId] = useState<string>('');
  const [bootDetail, setBootDetail] = useState<BootDetailDto | null>(null);
  const [compareSubMode, setCompareSubMode] = useState<CompareSubMode>('baseline');
  const [beforeBootId, setBeforeBootId] = useState<string>('');
  const [afterBootId, setAfterBootId] = useState<string>('');
  const [selectedBaselineId, setSelectedBaselineId] = useState<string>('');
  const [compareWindow, setCompareWindow] = useState<number | undefined>(undefined);
  const [comparison, setComparison] = useState<BootComparison | null>(null);

  // Startup Manager state (always caches full inventory so toggling advanced is 0ms)
  const [includeAdvanced, setIncludeAdvanced] = useState(false);
  const [fullInventory, setFullInventory] = useState<StartupInventory | null>(null);
  const [startupScanning, setStartupScanning] = useState(false);
  const [togglingItemId, setTogglingItemId] = useState<string | null>(null);
  const [highlightedItemId, setHighlightedItemId] = useState<string | null>(null);

  const visibleInventory = useMemo(
    () => filterStartupInventory(fullInventory, includeAdvanced),
    [fullInventory, includeAdvanced],
  );

  // ACL action flag, History export state & Toasts
  const [aclAction, setAclAction] = useState<'grant' | 'revoke' | null>(null);
  const [exportingHistory, setExportingHistory] = useState(false);
  const exportInFlightRef = useRef(false);
  const [exportingLogs, setExportingLogs] = useState(false);
  const exportLogsInFlightRef = useRef(false);
  const [lastExport, setLastExport] = useState<Pick<
    ExportHistoryResultDto,
    'path' | 'file_name' | 'bytes'
  > | null>(null);
  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const toastIdRef = useRef(1);

  const pushToast = useCallback((kind: ToastMessage['kind'], text: string) => {
    const id = toastIdRef.current++;
    setToasts((prev) => [...prev, { id, kind, text }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((item) => item.id !== id));
    }, 4200);
  }, []);

  const dismissToast = useCallback((id: number) => {
    setToasts((prev) => prev.filter((item) => item.id !== id));
  }, []);

  // Theme & accent application + OS preference listener
  useEffect(() => {
    applyTheme(theme);
    applyAccent(accent, resolveDarkMode(theme), systemAppearance);
    if (theme !== 'system' || typeof window === 'undefined' || !window.matchMedia) return;
    const media = window.matchMedia('(prefers-color-scheme: dark)');
    const handler = () => {
      applyTheme('system');
      applyAccent(accent, resolveDarkMode('system'), systemAppearance, false);
    };
    media.addEventListener?.('change', handler);
    return () => media.removeEventListener?.('change', handler);
  }, [theme, accent, systemAppearance]);

  // Refresh Windows 11 system accent color when returning to the app window
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const onFocus = () => {
      void client
        .getSystemAppearance()
        .then((next) => setSystemAppearance(next))
        .catch(() => {});
    };
    window.addEventListener('focus', onFocus);
    return () => window.removeEventListener('focus', onFocus);
  }, [client]);

  // Disable default browser/WebView2 right-click context menu outside editable inputs (#12)
  useEffect(() => {
    if (typeof window === 'undefined') return;
    window.addEventListener('contextmenu', handleAppContextMenu);
    return () => window.removeEventListener('contextmenu', handleAppContextMenu);
  }, []);

  // Argus-style Ctrl+1..5 keyboard navigation
  useEffect(() => {
    const pageOrder: NavPage[] = ['overview', 'waterfall', 'startup', 'settings', 'about'];
    const onKeyDown = (event: KeyboardEvent) => {
      if (!event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) return;
      const target = event.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable)
      ) {
        return;
      }
      const idx = Number(event.key) - 1;
      if (idx >= 0 && idx < pageOrder.length) {
        event.preventDefault();
        setActivePage(pageOrder[idx]);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  // Sync initial UI language and handle deep-link activation from `boottime://` Toast clicks
  useEffect(() => {
    void client.setPreferredLanguage(lang).catch(() => {});
    void client
      .getLaunchTarget()
      .then((target) => {
        if (!target) return;
        if (target.page === 'waterfall') {
          if (target.boot_id) setSelectedBootId(target.boot_id);
          setWaterfallMode('single');
          setActivePage('waterfall');
        } else if (target.page === 'settings') {
          setActivePage('settings');
        } else if (target.page === 'overview') {
          setActivePage('overview');
        }
      })
      .catch(() => {});
    // Only run once on initial mount.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [client]);

  const handleLangChange = useCallback(
    (next: Lang) => {
      setLang(next);
      persistLang(next);
      void client.setPreferredLanguage(next).catch(() => {});
    },
    [client],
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

  const hasOverviewRef = useRef(false);

  const applyDashboardSnapshot = useCallback((snap: DashboardSnapshotDto) => {
    setOverview(snap.overview);
    hasOverviewRef.current = true;
    setBoots(snap.boots);
    setRanking(snap.ranking);
    setBaselines(snap.baselines);
    if (snap.inventory) {
      setFullInventory(snap.inventory);
    }

    if (snap.boots.length > 0) {
      setSelectedBootId((prev) =>
        prev && snap.boots.some((b) => b.boot_id === prev) ? prev : snap.boots[0].boot_id,
      );
      setAfterBootId((prev) =>
        prev && snap.boots.some((b) => b.boot_id === prev) ? prev : snap.boots[0].boot_id,
      );
      setBeforeBootId((prev) => {
        if (prev && snap.boots.some((b) => b.boot_id === prev)) return prev;
        return snap.boots[Math.min(snap.boots.length - 1, 8)].boot_id;
      });
    }
    if (snap.baselines.length > 0) {
      setSelectedBaselineId((prev) =>
        prev && snap.baselines.some((bl) => bl.id === prev) ? prev : snap.baselines[0].id,
      );
    }
  }, []);

  const loadSettingsData = useCallback(async () => {
    const [mcpRes, bgRes, updRes, sysRes] = await Promise.allSettled([
      client.getMcpConfig(),
      client.getBackgroundSettings(),
      client.getUpdateSettings(),
      client.getSystemAppearance(),
    ]);
    if (mcpRes.status === 'fulfilled') setMcpConfig(mcpRes.value);
    if (bgRes.status === 'fulfilled') setBackgroundSettings(bgRes.value);
    if (updRes.status === 'fulfilled') setUpdateSettings(updRes.value);
    if (sysRes.status === 'fulfilled' && sysRes.value) setSystemAppearance(sysRes.value);
  }, [client]);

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
          loadSettingsData(),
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
    [client, applyDashboardSnapshot, loadSettingsData, pushToast, startVisualSpin],
  );

  useEffect(() => {
    let cancelled = false;

    const bootstrap = async () => {
      try {
        const [cached] = await Promise.all([client.getCachedDashboard(), loadSettingsData()]);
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
  }, [client, applyDashboardSnapshot, loadSettingsData, refreshLive]);

  const mountedRef = useRef(true);
  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const autoCheckUpdates = updateSettings?.auto_check_updates ?? null;

  // Automatic update check once on app launch when enabled in Settings (deferred until init finishes)
  useEffect(() => {
    if (loading || autoCheckUpdates === null || autoCheckedRef.current) return;
    autoCheckedRef.current = true;
    if (!autoCheckUpdates) return;

    setCheckingUpdate(true);
    client
      .checkForUpdates()
      .then((res) => {
        if (!mountedRef.current) return;
        setUpdateCheck(res);
        setUpdateSettings((prev) =>
          prev ? { ...prev, last_checked_utc: res.checked_at_utc } : prev,
        );
        if (res.should_notify && res.latest) {
          setUpdateModalOpen(true);
        }
      })
      .catch(() => {
        // Silent failure on automatic background launch check (never nag offline users).
      })
      .finally(() => {
        if (mountedRef.current) setCheckingUpdate(false);
      });
  }, [client, loading, autoCheckUpdates]);

  // Load selected boot detail
  useEffect(() => {
    if (!selectedBootId) return;
    let cancelled = false;
    client
      .getBootDetail({ bootId: selectedBootId })
      .then((detail) => {
        if (!cancelled) setBootDetail(detail);
      })
      .catch((err) => {
        if (!cancelled) {
          pushToast('error', err instanceof Error ? err.message : String(err));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [client, selectedBootId, pushToast, refreshNonce]);

  // Load comparison when inputs change
  useEffect(() => {
    if (boots.length === 0) return;
    let cancelled = false;

    const runCompare = async () => {
      try {
        if (compareSubMode === 'baseline') {
          if (!selectedBaselineId) {
            setComparison(null);
            return;
          }
          const res = await client.compareBoots({
            baselineId: selectedBaselineId,
            window: compareWindow,
          });
          if (!cancelled) setComparison(res);
        } else {
          if (!beforeBootId || !afterBootId) {
            setComparison(null);
            return;
          }
          const res = await client.compareBoots({
            beforeBootId,
            afterBootId,
          });
          if (!cancelled) setComparison(res);
        }
      } catch (err) {
        if (!cancelled) {
          pushToast('error', err instanceof Error ? err.message : String(err));
        }
      }
    };

    void runCompare();
    return () => {
      cancelled = true;
    };
  }, [
    client,
    boots.length,
    compareSubMode,
    selectedBaselineId,
    compareWindow,
    beforeBootId,
    afterBootId,
    pushToast,
    refreshNonce,
  ]);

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

  const handleToggleStartupTask = useCallback(
    async (enabled: boolean) => {
      try {
        setBgBusy(true);
        const next = await client.setStartupTaskEnabled(enabled);
        setBackgroundSettings(next);
        pushToast(
          enabled ? 'success' : 'info',
          t(lang, enabled ? 'bgStartupEnabledToast' : 'bgStartupDisabledToast'),
        );
      } catch (err) {
        pushToast('error', err instanceof Error ? err.message : String(err));
      } finally {
        setBgBusy(false);
      }
    },
    [client, lang, pushToast],
  );

  const handleTogglePostBootNotify = useCallback(
    async (enabled: boolean) => {
      try {
        setBgBusy(true);
        const next = await client.setPostBootNotifyEnabled(enabled);
        setBackgroundSettings(next);
        pushToast(
          enabled ? 'success' : 'info',
          t(lang, enabled ? 'bgNotifyEnabledToast' : 'bgNotifyDisabledToast'),
        );
      } catch (err) {
        pushToast('error', err instanceof Error ? err.message : String(err));
      } finally {
        setBgBusy(false);
      }
    },
    [client, lang, pushToast],
  );

  const handleToggleHibernateNotify = useCallback(
    async (enabled: boolean) => {
      try {
        setBgBusy(true);
        const next = await client.setHibernateNotifyEnabled(enabled);
        setBackgroundSettings(next);
        pushToast(
          enabled ? 'success' : 'info',
          t(lang, enabled ? 'bgHibernateEnabledToast' : 'bgHibernateDisabledToast'),
        );
      } catch (err) {
        pushToast('error', err instanceof Error ? err.message : String(err));
      } finally {
        setBgBusy(false);
      }
    },
    [client, lang, pushToast],
  );

  const handleEnableStartupAndNotify = useCallback(async () => {
    try {
      setBgBusy(true);
      await client.setStartupTaskEnabled(true);
      const next = await client.setPostBootNotifyEnabled(true);
      setBackgroundSettings(next);
      pushToast('success', t(lang, 'bgBothEnabledToast'));
    } catch (err) {
      pushToast('error', err instanceof Error ? err.message : String(err));
    } finally {
      setBgBusy(false);
    }
  }, [client, lang, pushToast]);

  const handleSendTestNotification = useCallback(async () => {
    try {
      setBgBusy(true);
      await client.sendTestBootNotification(lang);
      pushToast('success', t(lang, 'bgTestSentToast'));
    } catch (err) {
      pushToast('error', err instanceof Error ? err.message : String(err));
    } finally {
      setBgBusy(false);
    }
  }, [client, lang, pushToast]);

  const handleRepairIdentity = useCallback(async () => {
    try {
      setBgBusy(true);
      const next = await client.repairWindowsIdentity();
      setBackgroundSettings(next);
      pushToast('success', t(lang, 'bgIdentityRepairedToast'));
    } catch (err) {
      pushToast('error', err instanceof Error ? err.message : String(err));
    } finally {
      setBgBusy(false);
    }
  }, [client, lang, pushToast]);

  const handleToggleAlwaysRunAsAdmin = useCallback(
    async (enabled: boolean) => {
      try {
        setBgBusy(true);
        const next = await client.setAlwaysRunAsAdmin(enabled);
        setBackgroundSettings(next);
        pushToast(
          enabled ? 'success' : 'info',
          t(lang, enabled ? 'adminEnabledToast' : 'adminDisabledToast'),
        );
      } catch (err) {
        pushToast('error', err instanceof Error ? err.message : String(err));
      } finally {
        setBgBusy(false);
      }
    },
    [client, lang, pushToast],
  );

  const handleRelaunchAsAdmin = useCallback(async () => {
    try {
      setBgBusy(true);
      const relaunched = await client.relaunchAsAdmin();
      if (client.isDemo) {
        const refreshed = await client.getBackgroundSettings();
        setBackgroundSettings(refreshed);
        pushToast('info', t(lang, 'adminDemoElevatedToast'));
      } else if (relaunched) {
        pushToast('success', t(lang, 'adminRestartingToast'));
      } else {
        pushToast('info', t(lang, 'adminAlreadyElevatedToast'));
      }
    } catch (err) {
      pushToast('error', err instanceof Error ? err.message : String(err));
    } finally {
      setBgBusy(false);
    }
  }, [client, lang, pushToast]);

  const handleOpenWindowsSettings = useCallback(
    async (uri: string) => {
      if (client.isDemo) {
        pushToast('info', t(lang, 'bgDemoSettingsOpened', { uri }));
        return;
      }
      try {
        await client.openWindowsSettings(uri);
      } catch (err) {
        pushToast('error', err instanceof Error ? err.message : String(err));
      }
    },
    [client, lang, pushToast],
  );

  const handleOpenExternalUrl = useCallback(
    async (url: string) => {
      if (client.isDemo) {
        pushToast('info', t(lang, 'updateDemoExternalLinkToast', { url }));
        return;
      }
      try {
        await client.openExternalUrl(url);
      } catch (err) {
        pushToast('error', err instanceof Error ? err.message : String(err));
      }
    },
    [client, lang, pushToast],
  );

  const handleCheckForUpdates = useCallback(async () => {
    try {
      setCheckingUpdate(true);
      const res = await client.checkForUpdates();
      setUpdateCheck(res);
      setUpdateSettings((prev) =>
        prev ? { ...prev, last_checked_utc: res.checked_at_utc } : prev,
      );
      if (res.update_available && res.latest) {
        setUpdateModalOpen(true);
      } else {
        pushToast('success', t(lang, 'updateUpToDate', { version: APP_VERSION }));
      }
    } catch (err) {
      pushToast('error', err instanceof Error ? err.message : String(err));
    } finally {
      setCheckingUpdate(false);
    }
  }, [client, lang, pushToast]);

  const handleApplyUpdate = useCallback(async () => {
    const target = updateCheck?.latest;
    if (!target) return;
    try {
      setApplyingUpdate(true);
      setUpdateProgress(null);
      const outcome = await client.applyUpdate(target, (progress) => {
        setUpdateProgress(progress);
      });
      if (client.isDemo) {
        pushToast(
          'info',
          t(lang, 'updateDemoAppliedToast', {
            version: outcome.applied_version,
            asset: outcome.asset_name,
          }),
        );
        setUpdateModalOpen(false);
        setUpdateProgress(null);
      } else {
        pushToast(
          'success',
          t(lang, 'updateAppliedToast', {
            sha: outcome.sha256.slice(0, 12),
            version: outcome.applied_version,
          }),
        );
      }
    } catch (err) {
      setUpdateProgress(null);
      pushToast('error', err instanceof Error ? err.message : String(err));
    } finally {
      setApplyingUpdate(false);
    }
  }, [client, lang, pushToast, updateCheck]);

  const handleSkipVersion = useCallback(
    async (version: string) => {
      try {
        setUpdateBusy(true);
        const next = await client.skipUpdateVersion(version);
        setUpdateSettings(next);
        setUpdateCheck((prev) =>
          prev
            ? { ...prev, is_skipped: true, should_notify: false }
            : prev,
        );
        setUpdateModalOpen(false);
        pushToast('info', t(lang, 'updateSkippedToast', { version }));
      } catch (err) {
        pushToast('error', err instanceof Error ? err.message : String(err));
      } finally {
        setUpdateBusy(false);
      }
    },
    [client, lang, pushToast],
  );

  const handleClearSkippedVersion = useCallback(async () => {
    try {
      setUpdateBusy(true);
      const next = await client.skipUpdateVersion(null);
      setUpdateSettings(next);
      setUpdateCheck((prev) =>
        prev
          ? { ...prev, is_skipped: false, should_notify: prev.update_available }
          : prev,
      );
      pushToast('success', t(lang, 'updateRestoredToast'));
    } catch (err) {
      pushToast('error', err instanceof Error ? err.message : String(err));
    } finally {
      setUpdateBusy(false);
    }
  }, [client, lang, pushToast]);

  const handleToggleAutoCheckUpdates = useCallback(
    async (enabled: boolean) => {
      try {
        setUpdateBusy(true);
        const next = await client.setAutoCheckUpdates(enabled);
        setUpdateSettings(next);
        pushToast(
          enabled ? 'success' : 'info',
          t(lang, enabled ? 'updateAutoCheckEnabledToast' : 'updateAutoCheckDisabledToast'),
        );
      } catch (err) {
        pushToast('error', err instanceof Error ? err.message : String(err));
      } finally {
        setUpdateBusy(false);
      }
    },
    [client, lang, pushToast],
  );

  const handleExportJson = useCallback(async () => {
    if (exportInFlightRef.current) return;
    exportInFlightRef.current = true;
    setExportingHistory(true);
    try {
      const res = await client.exportHistoryToFile();
      if (client.isDemo) {
        const json = await client.exportHistoryJson();
        const blob = new Blob([json], { type: 'application/json;charset=utf-8' });
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = res.file_name;
        document.body.appendChild(a);
        a.click();
        a.remove();
        URL.revokeObjectURL(url);
      }
      setLastExport(res);
      pushToast('success', t(lang, 'dbExportSuccessPath', { path: res.path }));
    } catch (err) {
      pushToast('error', err instanceof Error ? err.message : String(err));
    } finally {
      exportInFlightRef.current = false;
      setExportingHistory(false);
    }
  }, [client, lang, pushToast]);

  const handleExportLogs = useCallback(async () => {
    if (exportLogsInFlightRef.current) return;
    exportLogsInFlightRef.current = true;
    setExportingLogs(true);
    try {
      const res = await client.exportLogsToFile();
      if (client.isDemo) {
        const sample = [
          'BootTime Diagnostic Logs (Demo Mode)',
          `Exported: ${new Date().toISOString()}`,
          `Version: v${APP_VERSION}`,
          '',
          `${new Date().toISOString()} [INFO] [app] launch v${APP_VERSION} elevated=false`,
        ].join('\n');
        const blob = new Blob([sample], { type: 'text/plain;charset=utf-8' });
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = res.file_name;
        document.body.appendChild(a);
        a.click();
        a.remove();
        URL.revokeObjectURL(url);
      }
      setLastExport({ path: res.path, file_name: res.file_name, bytes: res.bytes });
      pushToast('success', t(lang, 'dbExportSuccessPath', { path: res.path }));
    } catch (err) {
      pushToast('error', err instanceof Error ? err.message : String(err));
    } finally {
      exportLogsInFlightRef.current = false;
      setExportingLogs(false);
    }
  }, [client, lang, pushToast]);

  const handleRevealExportedFile = useCallback(
    async (path: string) => {
      if (client.isDemo) {
        pushToast('info', t(lang, 'dbDemoRevealToast', { path }));
        return;
      }
      try {
        await client.revealExportedFile(path);
      } catch (err) {
        pushToast('error', err instanceof Error ? err.message : String(err));
      }
    },
    [client, lang, pushToast],
  );

  const handleCopyText = useCallback(
    async (text: string) => {
      try {
        await navigator.clipboard.writeText(text);
        pushToast('success', t(lang, 'copied'));
      } catch {
        pushToast('error', t(lang, 'copyFailed'));
      }
    },
    [lang, pushToast],
  );

  const handleJumpToBaselineCompare = useCallback((baselineId: string) => {
    setSelectedBaselineId(baselineId);
    setCompareSubMode('baseline');
    setWaterfallMode('compare');
    setActivePage('waterfall');
  }, []);

  const handleJumpToBootDetail = useCallback((bootId: string) => {
    setSelectedBootId(bootId);
    setWaterfallMode('single');
    setActivePage('waterfall');
  }, []);

  const handleJumpToStartupItem = useCallback(
    async (itemId: string) => {
      const inCurrent = visibleInventory?.items.some((i) => i.id === itemId);
      if (!inCurrent && !includeAdvanced) {
        await handleIncludeAdvancedChange(true);
      }
      setHighlightedItemId(itemId);
      setActivePage('startup');
      window.setTimeout(() => setHighlightedItemId(null), 4000);
    },
    [visibleInventory, includeAdvanced, handleIncludeAdvancedChange],
  );

  return (
    <Layout
      activePage={activePage}
      onNavigate={setActivePage}
      lang={lang}
      isDemo={client.isDemo}
      appVersion={updateSettings?.current_version ?? APP_VERSION}
      onRefresh={() => void refreshLive(true)}
      refreshing={loading || refreshing}
      refreshSpinning={loading || refreshing || minSpinActive}
      lastRefreshedAt={lastRefreshedAt}
      updateAvailableDot={Boolean(updateCheck?.update_available && !updateCheck.is_skipped)}
    >
      {activePage === 'about' ? (
        <AboutPage
          lang={lang}
          updateSettings={updateSettings}
          updateCheck={updateCheck}
          checkingUpdate={checkingUpdate}
          applyingUpdate={applyingUpdate}
          onCheckForUpdates={() => void handleCheckForUpdates()}
          onOpenUpdateModal={() => setUpdateModalOpen(true)}
          onApplyUpdate={() => void handleApplyUpdate()}
          onClearSkippedVersion={() => void handleClearSkippedVersion()}
          onOpenExternalUrl={(url) => void handleOpenExternalUrl(url)}
        />
      ) : loading && !overview ? (
        <InitProgressView progress={loadProgress} lang={lang} />
      ) : error && !overview ? (
        <div className="rounded-lg border border-[var(--win-danger-stroke)] bg-[var(--win-danger-bg)] p-5 text-[13px] text-[var(--win-danger)]">
          <div className="font-semibold">{t(lang, 'loadError')}</div>
          <p className="mt-1 text-[12px] opacity-90">{error}</p>
          <button
            type="button"
            onClick={() => void refreshLive(false)}
            className="win-control mt-3 px-3.5 py-1.5 text-[12px] font-medium"
          >
            {t(lang, 'retry')}
          </button>
        </div>
      ) : (
        overview && (
          <>
            {activePage === 'overview' && (
              <OverviewPage
                overview={overview}
                boots={boots}
                baselines={baselines}
                ranking={ranking}
                lang={lang}
                grantingAcl={aclAction !== null}
                onGrantAcl={() => void handleGrantAcl()}
                onJumpToBaselineCompare={handleJumpToBaselineCompare}
                onJumpToBootDetail={handleJumpToBootDetail}
                onJumpToStartupItem={(id) => void handleJumpToStartupItem(id)}
              />
            )}
            {activePage === 'waterfall' && (
              <WaterfallComparePage
                mode={waterfallMode}
                onModeChange={setWaterfallMode}
                boots={boots}
                selectedBootId={selectedBootId}
                onSelectBootId={setSelectedBootId}
                bootDetail={bootDetail}
                baselines={baselines}
                compareSubMode={compareSubMode}
                onCompareSubModeChange={setCompareSubMode}
                beforeBootId={beforeBootId}
                afterBootId={afterBootId}
                onBeforeBootChange={setBeforeBootId}
                onAfterBootChange={setAfterBootId}
                selectedBaselineId={selectedBaselineId}
                onSelectBaselineId={setSelectedBaselineId}
                compareWindow={compareWindow}
                onCompareWindowChange={setCompareWindow}
                comparison={comparison}
                lang={lang}
              />
            )}
            {activePage === 'startup' && (
              <StartupManagerPage
                inventory={visibleInventory}
                scanning={startupScanning}
                includeAdvanced={includeAdvanced}
                onIncludeAdvancedChange={(v) => void handleIncludeAdvancedChange(v)}
                togglingItemId={togglingItemId}
                onToggleItem={(item, enabled) => void handleToggleItem(item, enabled)}
                highlightedItemId={highlightedItemId}
                lang={lang}
              />
            )}
            {activePage === 'settings' && (
              <SettingsAiPage
                overview={overview}
                mcpConfig={mcpConfig}
                baselines={baselines}
                backgroundSettings={backgroundSettings}
                bgBusy={bgBusy}
                onToggleStartupTask={(enabled) => void handleToggleStartupTask(enabled)}
                onTogglePostBootNotify={(enabled) => void handleTogglePostBootNotify(enabled)}
                onToggleHibernateNotify={(enabled) => void handleToggleHibernateNotify(enabled)}
                onEnableStartupAndNotify={() => void handleEnableStartupAndNotify()}
                onSendTestNotification={() => void handleSendTestNotification()}
                onRepairIdentity={() => void handleRepairIdentity()}
                onToggleAlwaysRunAsAdmin={(enabled) => void handleToggleAlwaysRunAsAdmin(enabled)}
                onRelaunchAsAdmin={() => void handleRelaunchAsAdmin()}
                onOpenWindowsSettings={(uri) => void handleOpenWindowsSettings(uri)}
                updateSettings={updateSettings}
                updateBusy={updateBusy}
                onToggleAutoCheckUpdates={(enabled) => void handleToggleAutoCheckUpdates(enabled)}
                onClearSkippedVersion={() => void handleClearSkippedVersion()}
                lang={lang}
                onLangChange={handleLangChange}
                theme={theme}
                onThemeChange={setTheme}
                accent={accent}
                onAccentChange={setAccent}
                systemAppearance={systemAppearance}
                aclBusy={aclAction !== null}
                aclAction={aclAction}
                onGrantAcl={() => void handleGrantAcl()}
                onRestoreAcl={() => void handleRestoreAcl()}
                exportingHistory={exportingHistory}
                exportingLogs={exportingLogs}
                lastExport={lastExport}
                onRevealExportedFile={(p) => void handleRevealExportedFile(p)}
                onExportJson={() => void handleExportJson()}
                onExportLogs={() => void handleExportLogs()}
                onCopyText={handleCopyText}
                onJumpToBaselineCompare={handleJumpToBaselineCompare}
              />
            )}
          </>
        )
      )}

      {updateCheck?.latest && (
        <UpdateModal
          open={updateModalOpen}
          currentVersion={APP_VERSION}
          edition={updateCheck.edition}
          assetName={updateCheck.asset_name}
          release={updateCheck.latest}
          applying={applyingUpdate}
          progress={updateProgress}
          lang={lang}
          onUpdateNow={() => void handleApplyUpdate()}
          onOpenGitHub={() => void handleOpenExternalUrl(updateCheck.latest!.html_url)}
          onRemindLater={() => {
            setUpdateModalOpen(false);
            setUpdateProgress(null);
          }}
          onSkipVersion={(ver) => void handleSkipVersion(ver)}
          onOpenSettings={() => {
            setUpdateModalOpen(false);
            setUpdateProgress(null);
            setActivePage('settings');
          }}
        />
      )}

      <ToastStack toasts={toasts} onDismiss={dismissToast} />
    </Layout>
  );
}

export default App;
