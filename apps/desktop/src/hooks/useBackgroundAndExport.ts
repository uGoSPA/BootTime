import { useCallback, useEffect, useRef, useState } from 'react';
import type { NavPage } from '../components/Layout';
import { t, type Lang } from '../i18n';
import type {
  BackgroundSettings,
  BootTimeClient,
  ConflictPolicy,
  ExportHistoryResultDto,
  ImportPlanDto,
  ImportReportDto,
} from '../types/boottime';
import type { PushToastFn } from './useAppShell';

export type LastExportRecord = Pick<ExportHistoryResultDto, 'path' | 'file_name' | 'bytes'>;

export type PendingHistoryImport =
  | {
      source: 'staged';
      token: string;
      fileName: string;
      plan: ImportPlanDto;
    }
  | {
      source: 'raw';
      fileName: string;
      rawJson: string;
      plan: ImportPlanDto;
    };

export interface LastImportRecord {
  fileName: string;
  report: ImportReportDto;
}

export const MAX_HISTORY_IMPORT_BYTES = 64 * 1024 * 1024;

export interface UseBackgroundAndExportOptions {
  client: BootTimeClient;
  lang: Lang;
  activePage: NavPage;
  pushToast: PushToastFn;
  onRefreshSystemAppearance: () => Promise<void>;
  onHistoryImported?: () => Promise<void>;
}

/**
 * Owns Windows background startup tasks, post-boot/hibernate notifications, administrator
 * elevation, live OS-settings sync on focus and Settings view (#18), and diagnostic/history
 * archive exports & conflict-aware imports (#9).
 */
export function useBackgroundAndExport({
  client,
  lang,
  activePage,
  pushToast,
  onRefreshSystemAppearance,
  onHistoryImported,
}: UseBackgroundAndExportOptions) {
  const [backgroundSettings, setBackgroundSettings] = useState<BackgroundSettings | null>(null);
  const [bgBusy, setBgBusy] = useState(false);
  const bgBusyRef = useRef(false);
  const bgSyncInFlightRef = useRef(false);

  const [exportingHistory, setExportingHistory] = useState(false);
  const exportInFlightRef = useRef(false);
  const [exportingLogs, setExportingLogs] = useState(false);
  const exportLogsInFlightRef = useRef(false);
  const [lastHistoryExport, setLastHistoryExport] = useState<LastExportRecord | null>(null);
  const [lastLogExport, setLastLogExport] = useState<LastExportRecord | null>(null);

  const [importingHistory, setImportingHistory] = useState(false);
  const importInFlightRef = useRef(false);
  const [pendingImport, setPendingImport] = useState<PendingHistoryImport | null>(null);
  const [lastImport, setLastImport] = useState<LastImportRecord | null>(null);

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

  // Keep Startup / Notification / Visual Effects toggles live-synced while Settings is visible (#18, #21)
  useEffect(() => {
    if (typeof window === 'undefined' || activePage !== 'settings') return;
    syncBackgroundSettings();
    const timer = window.setInterval(() => {
      if (!document.hidden) {
        syncBackgroundSettings();
        void onRefreshSystemAppearance();
      }
    }, 3000);
    return () => window.clearInterval(timer);
  }, [activePage, onRefreshSystemAppearance, syncBackgroundSettings]);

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
      setLastHistoryExport({ path: res.path, file_name: res.file_name, bytes: res.bytes });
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
      setLastLogExport({ path: res.path, file_name: res.file_name, bytes: res.bytes });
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

  const finishImportReport = useCallback(
    async (fileName: string, report: ImportReportDto, hadConflicts: boolean) => {
      setLastImport({ fileName, report });
      await onHistoryImported?.();

      if (hadConflicts) {
        const inserted =
          report.boots_inserted + report.baselines_inserted + report.snapshots_inserted;
        const overwritten =
          report.boots_overwritten + report.baselines_overwritten + report.snapshots_overwritten;
        const skipped =
          report.boots_skipped + report.baselines_skipped + report.snapshots_skipped;
        const policyLabel = t(
          lang,
          report.policy === 'overwrite_with_imported'
            ? 'dbImportPolicyOverwrite'
            : 'dbImportPolicyKeep',
        );
        pushToast(
          'success',
          t(lang, 'dbImportMergedToast', {
            file: fileName,
            policy: policyLabel,
            inserted,
            overwritten,
            skipped,
          }),
        );
      } else {
        pushToast(
          'success',
          t(lang, 'dbImportSuccessToast', {
            file: fileName,
            boots: report.boots_inserted,
            baselines: report.baselines_inserted,
            snapshots: report.snapshots_inserted,
          }),
        );
      }
    },
    [lang, onHistoryImported, pushToast],
  );

  const hasNativeHistoryPicker = Boolean(client.pickAndPlanHistoryImport);

  const handlePickHistoryImport = useCallback(async () => {
    if (
      !client.pickAndPlanHistoryImport ||
      !client.applyStagedHistoryImport ||
      importInFlightRef.current
    ) {
      return;
    }
    importInFlightRef.current = true;
    setImportingHistory(true);
    try {
      const picked = await client.pickAndPlanHistoryImport(
        t(lang, 'dbImportDialogTitle'),
        t(lang, 'dbImportFilterLabel'),
      );
      if (!picked) {
        return;
      }
      const { token, file_name: fileName, plan } = picked;
      const totalConflicts =
        plan.conflicting_boot_ids.length +
        plan.conflicting_baseline_ids.length +
        plan.conflicting_snapshots.length;
      const totalNew = plan.new_boots + plan.new_baselines + plan.new_snapshots;

      if (totalConflicts > 0) {
        setPendingImport({ source: 'staged', token, fileName, plan });
        return;
      }
      if (totalNew === 0) {
        void client.clearStagedHistoryImport?.(token).catch(() => {});
        pushToast('info', t(lang, 'dbImportUpToDateToast', { file: fileName }));
        return;
      }

      const report = await client.applyStagedHistoryImport(token, 'keep_local');
      await finishImportReport(fileName, report, false);
    } catch (err) {
      const reason = err instanceof Error ? err.message : String(err);
      pushToast('error', t(lang, 'dbImportInvalidError', { reason }));
    } finally {
      importInFlightRef.current = false;
      setImportingHistory(false);
    }
  }, [client, finishImportReport, lang, pushToast]);

  const handleImportHistoryFile = useCallback(
    async (fileName: string, rawJson: string, byteSize?: number) => {
      if (importInFlightRef.current) return;
      if ((byteSize ?? rawJson.length) > MAX_HISTORY_IMPORT_BYTES) {
        pushToast('error', t(lang, 'dbImportTooLargeError'));
        return;
      }
      importInFlightRef.current = true;
      setImportingHistory(true);
      try {
        const plan = await client.planHistoryImport(rawJson);
        const totalConflicts =
          plan.conflicting_boot_ids.length +
          plan.conflicting_baseline_ids.length +
          plan.conflicting_snapshots.length;
        const totalNew = plan.new_boots + plan.new_baselines + plan.new_snapshots;

        if (totalConflicts > 0) {
          setPendingImport({ source: 'raw', fileName, rawJson, plan });
          return;
        }
        if (totalNew === 0) {
          pushToast('info', t(lang, 'dbImportUpToDateToast', { file: fileName }));
          return;
        }

        const report = await client.applyHistoryImport(rawJson, 'keep_local');
        await finishImportReport(fileName, report, false);
      } catch (err) {
        const reason = err instanceof Error ? err.message : String(err);
        pushToast('error', t(lang, 'dbImportInvalidError', { reason }));
      } finally {
        importInFlightRef.current = false;
        setImportingHistory(false);
      }
    },
    [client, finishImportReport, lang, pushToast],
  );

  const handleConfirmHistoryImport = useCallback(
    async (policy: ConflictPolicy) => {
      if (!pendingImport || importInFlightRef.current) return;
      importInFlightRef.current = true;
      setImportingHistory(true);
      try {
        const report =
          pendingImport.source === 'staged' && client.applyStagedHistoryImport
            ? await client.applyStagedHistoryImport(pendingImport.token, policy)
            : pendingImport.source === 'raw'
              ? await client.applyHistoryImport(pendingImport.rawJson, policy)
              : null;
        if (!report) {
          throw new Error('History import handler is unavailable.');
        }
        const { fileName } = pendingImport;
        setPendingImport(null);
        await finishImportReport(fileName, report, true);
      } catch (err) {
        const reason = err instanceof Error ? err.message : String(err);
        pushToast('error', t(lang, 'dbImportInvalidError', { reason }));
      } finally {
        importInFlightRef.current = false;
        setImportingHistory(false);
      }
    },
    [client, finishImportReport, lang, pendingImport, pushToast],
  );

  const handleCancelHistoryImport = useCallback(() => {
    if (importInFlightRef.current) return;
    if (pendingImport?.source === 'staged' && client.clearStagedHistoryImport) {
      void client.clearStagedHistoryImport(pendingImport.token).catch(() => {});
    }
    setPendingImport(null);
  }, [client, pendingImport]);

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
    lastHistoryExport,
    lastLogExport,
    handleExportJson,
    handleExportLogs,
    handleRevealExportedFile,
    importingHistory,
    pendingImport,
    lastImport,
    hasNativeHistoryPicker,
    handlePickHistoryImport,
    handleImportHistoryFile,
    handleConfirmHistoryImport,
    handleCancelHistoryImport,
  };
}
