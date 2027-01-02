import { useCallback, useEffect, useRef, useState } from 'react';
import { APP_VERSION } from '../data/whatsNew';
import { t, type Lang } from '../i18n';
import type {
  BootTimeClient,
  UpdateCheckResult,
  UpdateProgress,
  UpdateSettings,
} from '../types/boottime';
import type { PushToastFn } from './useAppShell';

export interface UseUpdateWorkflowOptions {
  client: BootTimeClient;
  lang: Lang;
  loading: boolean;
  pushToast: PushToastFn;
}

/**
 * Owns update settings, deferred launch auto-check, manual update checks, verified installation
 * progress, version skipping, external release links, and UpdateModal visibility.
 */
export function useUpdateWorkflow({
  client,
  lang,
  loading,
  pushToast,
}: UseUpdateWorkflowOptions) {
  const [updateSettings, setUpdateSettings] = useState<UpdateSettings | null>(null);
  const [updateCheck, setUpdateCheck] = useState<UpdateCheckResult | null>(null);
  const [updateModalOpen, setUpdateModalOpen] = useState(false);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [applyingUpdate, setApplyingUpdate] = useState(false);
  const [updateProgress, setUpdateProgress] = useState<UpdateProgress | null>(null);
  const [updateBusy, setUpdateBusy] = useState(false);

  const autoCheckedRef = useRef(false);
  const mountedRef = useRef(true);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const refreshUpdateSettings = useCallback(async () => {
    try {
      const next = await client.getUpdateSettings();
      setUpdateSettings(next);
    } catch {
      // ignore initial probe failures
    }
  }, [client]);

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

  const closeUpdateModal = useCallback(() => {
    setUpdateModalOpen(false);
    setUpdateProgress(null);
  }, []);

  const handleOpenExternalUrl = useCallback(
    async (url: string) => {
      try {
        const outcome = await client.openExternalUrl(url);
        if (outcome.simulated) {
          pushToast('info', t(lang, 'updateDemoExternalLinkToast', { url }));
        }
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
      if (!outcome.requires_restart) {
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
          prev ? { ...prev, is_skipped: true, should_notify: false } : prev,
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
        prev ? { ...prev, is_skipped: false, should_notify: prev.update_available } : prev,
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

  const handleToggleIncludePrereleases = useCallback(
    async (enabled: boolean) => {
      try {
        setUpdateBusy(true);
        const next = await client.setIncludePrereleases(enabled);
        setUpdateSettings(next);
        setUpdateCheck(null);
        pushToast(
          enabled ? 'success' : 'info',
          t(lang, enabled ? 'updatePrereleaseEnabledToast' : 'updatePrereleaseDisabledToast'),
        );
      } catch (err) {
        pushToast('error', err instanceof Error ? err.message : String(err));
      } finally {
        setUpdateBusy(false);
      }
    },
    [client, lang, pushToast],
  );

  return {
    updateSettings,
    updateCheck,
    updateModalOpen,
    setUpdateModalOpen,
    closeUpdateModal,
    checkingUpdate,
    applyingUpdate,
    updateProgress,
    updateBusy,
    refreshUpdateSettings,
    handleCheckForUpdates,
    handleApplyUpdate,
    handleSkipVersion,
    handleClearSkippedVersion,
    handleToggleAutoCheckUpdates,
    handleToggleIncludePrereleases,
    handleOpenExternalUrl,
  };
}
