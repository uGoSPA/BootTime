import { useCallback, useEffect, useRef, useState } from 'react';
import type { NavPage } from '../components/Layout';
import { t, type Lang } from '../i18n';
import type {
  BackgroundSettings,
  BootTimeClient,
  ExportHistoryResultDto,
} from '../types/boottime';
import type { PushToastFn } from './useAppShell';

export type LastExportRecord = Pick<ExportHistoryResultDto, 'path' | 'file_name' | 'bytes'>;

export interface UseBackgroundAndExportOptions {
  client: BootTimeClient;
  lang: Lang;
  activePage: NavPage;
  pushToast: PushToastFn;
  onRefreshSystemAppearance: () => Promise<void>;
}

/**
 * Owns Windows background startup tasks, post-boot/hibernate notifications, administrator
 * elevation, live OS-settings sync on focus and Settings view (#18), and diagnostic/history
 * archive exports (natural seam for upcoming #9 History JSON import).
 */
export function useBackgroundAndExport({
  client,
  lang,
  activePage,
  pushToast,
  onRefreshSystemAppearance,
}: UseBackgroundAndExportOptions) {
  const [backgroundSettings, setBackgroundSettings] = useState<BackgroundSettings | null>(null);
  const [bgBusy, setBgBusy] = useState(false);
  const bgBusyRef = useRef(false);
  const bgSyncInFlightRef = useRef(false);

  const [exportingHistory, setExportingHistory] = useState(false);
  const exportInFlightRef = useRef(false);
  const [exportingLogs, setExportingLogs] = useState(false);
  const exportLogsInFlightRef = useRef(false);
  const [lastExport, setLastExport] = useState<LastExportRecord | null>(null);

  useEffect(() => {
    bgBusyRef.current = bgBusy;
  }, [bgBusy]);

  const refreshBackgroundSettings = useCallback(async () => {
    try {
      const next = await client.getBackgroundSettings();
      setBackgroundSettings(next);
    } catch {
      // ignore initial probe failures
    }
  }, [client]);

  const syncBackgroundSettings = useCallback(() => {
    if (bgBusyRef.current || bgSyncInFlightRef.current) return;
    bgSyncInFlightRef.current = true;
    void client
      .getBackgroundSettings()
      .then((next) => {
        if (!bgBusyRef.current) {
          setBackgroundSettings(next);
        }
      })
      .catch(() => {})
      .finally(() => {
        bgSyncInFlightRef.current = false;
      });
  }, [client]);

  // Refresh Windows 11 system accent & Startup/Notification settings when returning to BootTime (#18)
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const syncExternalWindowsState = () => {
      void onRefreshSystemAppearance();
      syncBackgroundSettings();
    };
    const onVisibilityChange = () => {
      if (document.visibilityState === 'visible') {
        syncExternalWindowsState();
      }
    };
    window.addEventListener('focus', syncExternalWindowsState);
    document.addEventListener('visibilitychange', onVisibilityChange);
    return () => {
      window.removeEventListener('focus', syncExternalWindowsState);
      document.removeEventListener('visibilitychange', onVisibilityChange);
    };
  }, [onRefreshSystemAppearance, syncBackgroundSettings]);

  // Keep Startup / Notification toggles live-synced while Settings is visible (#18)
  useEffect(() => {
    if (typeof window === 'undefined' || activePage !== 'settings') return;
    syncBackgroundSettings();
    const timer = window.setInterval(() => {
      if (!document.hidden) {
        syncBackgroundSettings();
      }
    }, 3000);
    return () => window.clearInterval(timer);
  }, [activePage, syncBackgroundSettings]);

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
      const outcome = await client.relaunchAsAdmin();
      if (outcome.status === 'simulated') {
        setBackgroundSettings(outcome.settings);
        pushToast('info', t(lang, 'adminDemoElevatedToast'));
      } else if (outcome.status === 'restarting') {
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
      try {
        const outcome = await client.openWindowsSettings(uri);
        if (outcome.simulated) {
          pushToast('info', t(lang, 'bgDemoSettingsOpened', { uri }));
        }
      } catch (err) {
        pushToast('error', err instanceof Error ? err.message : String(err));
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
      try {
        const outcome = await client.revealExportedFile(path);
        if (outcome.simulated) {
          pushToast('info', t(lang, 'dbDemoRevealToast', { path }));
        }
      } catch (err) {
        pushToast('error', err instanceof Error ? err.message : String(err));
      }
    },
    [client, lang, pushToast],
  );

  return {
    backgroundSettings,
    bgBusy,
    refreshBackgroundSettings,
    handleToggleStartupTask,
    handleTogglePostBootNotify,
    handleToggleHibernateNotify,
    handleSendTestNotification,
    handleRepairIdentity,
    handleToggleAlwaysRunAsAdmin,
    handleRelaunchAsAdmin,
    handleOpenWindowsSettings,
    exportingHistory,
    exportingLogs,
    lastExport,
    handleExportJson,
    handleExportLogs,
    handleRevealExportedFile,
  };
}
