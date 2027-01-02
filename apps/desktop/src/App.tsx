import { useCallback, useRef } from 'react';
import { getBootTimeClient } from './api/client';
import { HistoryImportModal } from './components/HistoryImportModal';
import { InitProgressView } from './components/InitProgressView';
import { Layout } from './components/Layout';
import { UpdateModal } from './components/UpdateModal';
import { ToastStack } from './components/ui/Badges';
import { useAppShell, type AppShellBridge } from './hooks/useAppShell';
import { useBackgroundAndExport } from './hooks/useBackgroundAndExport';
import { useDashboardData } from './hooks/useDashboardData';
import { useUpdateWorkflow } from './hooks/useUpdateWorkflow';
import { useWaterfallCompare } from './hooks/useWaterfallCompare';
import { t } from './i18n';
import { AboutPage, APP_VERSION } from './pages/AboutPage';
import { OverviewPage } from './pages/OverviewPage';
import { SettingsAiPage } from './pages/SettingsAiPage';
import { StartupManagerPage } from './pages/StartupManagerPage';
import { WaterfallComparePage } from './pages/WaterfallComparePage';

export function App() {
  const client = useRef(getBootTimeClient()).current;

  const shellBridgeRef = useRef<AppShellBridge>({
    updateModalOpen: false,
    applyingUpdate: false,
  });
  const shell = useAppShell(client, shellBridgeRef);

  const auxRefreshRef = useRef<() => Promise<void>>(async () => {});
  const dashboard = useDashboardData({
    client,
    lang: shell.lang,
    pushToast: shell.pushToast,
    onRefreshAuxData: () => auxRefreshRef.current(),
  });

  const waterfall = useWaterfallCompare({
    client,
    boots: dashboard.boots,
    baselines: dashboard.baselines,
    refreshNonce: dashboard.refreshNonce,
    pushToast: shell.pushToast,
  });

  const updates = useUpdateWorkflow({
    client,
    lang: shell.lang,
    loading: dashboard.loading,
    pushToast: shell.pushToast,
  });

  const bgExport = useBackgroundAndExport({
    client,
    lang: shell.lang,
    activePage: shell.activePage,
    pushToast: shell.pushToast,
    onRefreshSystemAppearance: shell.refreshSystemAppearance,
    onHistoryImported: dashboard.reloadCachedDashboard,
  });

  const anyModalOpen = updates.updateModalOpen || bgExport.pendingImport !== null;
  const anyModalBusy = updates.applyingUpdate || bgExport.importingHistory;

  shellBridgeRef.current = {
    onApplyWaterfallNav: waterfall.applyWaterfallNav,
    updateModalOpen: anyModalOpen,
    applyingUpdate: anyModalBusy,
    onCloseUpdateModal: () => {
      if (bgExport.pendingImport) {
        bgExport.handleCancelHistoryImport();
      } else {
        updates.closeUpdateModal();
      }
    },
  };

  auxRefreshRef.current = async () => {
    await Promise.allSettled([
      bgExport.refreshBackgroundSettings(),
      updates.refreshUpdateSettings(),
      shell.refreshSystemAppearance(),
    ]);
  };

  const handleJumpToBaselineCompare = useCallback(
    (baselineId: string) => {
      shell.navigateTo({
        page: 'waterfall',
        waterfallMode: 'compare',
        compareSubMode: 'baseline',
        selectedBaselineId: baselineId,
      });
    },
    [shell.navigateTo],
  );

  const handleJumpToBootDetail = useCallback(
    (bootId: string) => {
      shell.navigateTo({
        page: 'waterfall',
        waterfallMode: 'single',
        selectedBootId: bootId,
      });
    },
    [shell.navigateTo],
  );

  const handleJumpToStartupItem = useCallback(
    async (itemId: string) => {
      const inCurrent = dashboard.visibleInventory?.items.some((i) => i.id === itemId);
      if (!inCurrent && !dashboard.includeAdvanced) {
        await dashboard.handleIncludeAdvancedChange(true);
      }
      shell.navigateTo({
        page: 'startup',
        highlightedItemId: itemId,
      });
    },
    [
      dashboard.visibleInventory,
      dashboard.includeAdvanced,
      dashboard.handleIncludeAdvancedChange,
      shell.navigateTo,
    ],
  );

  return (
    <Layout
      activePage={shell.activePage}
      onNavigate={shell.handleNavigatePage}
      lang={shell.lang}
      isDemo={client.isDemo}
      appVersion={updates.updateSettings?.current_version ?? APP_VERSION}
      onRefresh={() => void dashboard.refreshLive(true)}
      refreshing={dashboard.loading || dashboard.refreshing}
      refreshSpinning={dashboard.loading || dashboard.refreshing || dashboard.minSpinActive}
      lastRefreshedAt={dashboard.lastRefreshedAt}
      updateAvailableDot={Boolean(
        updates.updateCheck?.update_available && !updates.updateCheck.is_skipped,
      )}
    >
      {shell.activePage === 'about' ? (
        <AboutPage
          lang={shell.lang}
          updateSettings={updates.updateSettings}
          updateCheck={updates.updateCheck}
          checkingUpdate={updates.checkingUpdate}
          applyingUpdate={updates.applyingUpdate}
          updateProgress={updates.updateProgress}
          onCheckForUpdates={() => void updates.handleCheckForUpdates()}
          onOpenUpdateModal={() => updates.setUpdateModalOpen(true)}
          onApplyUpdate={() => void updates.handleApplyUpdate()}
          onClearSkippedVersion={() => void updates.handleClearSkippedVersion()}
          onOpenExternalUrl={(url) => void updates.handleOpenExternalUrl(url)}
        />
      ) : dashboard.loading && !dashboard.overview ? (
        <InitProgressView progress={dashboard.loadProgress} lang={shell.lang} />
      ) : dashboard.error && !dashboard.overview ? (
        <div className="rounded-lg border border-[var(--win-danger-stroke)] bg-[var(--win-danger-bg)] p-5 text-[13px] text-[var(--win-danger)]">
          <div className="font-semibold">{t(shell.lang, 'loadError')}</div>
          <p className="mt-1 text-[12px] opacity-90">{dashboard.error}</p>
          <button
            type="button"
            onClick={() => void dashboard.refreshLive(false)}
            className="win-control mt-3 px-3.5 py-1.5 text-[12px] font-medium"
          >
            {t(shell.lang, 'retry')}
          </button>
        </div>
      ) : (
        dashboard.overview && (
          <>
            {shell.activePage === 'overview' && (
              <OverviewPage
                overview={dashboard.overview}
                boots={dashboard.boots}
                baselines={dashboard.baselines}
                ranking={dashboard.ranking}
                lang={shell.lang}
                grantingAcl={dashboard.aclAction !== null}
                onGrantAcl={() => void dashboard.handleGrantAcl()}
                onJumpToBaselineCompare={handleJumpToBaselineCompare}
                onJumpToBootDetail={handleJumpToBootDetail}
                onJumpToStartupItem={(id) => void handleJumpToStartupItem(id)}
              />
            )}
            {shell.activePage === 'waterfall' && (
              <WaterfallComparePage
                mode={waterfall.mode}
                onModeChange={waterfall.setMode}
                boots={dashboard.boots}
                baselines={dashboard.baselines}
                single={waterfall.single}
                compare={waterfall.compare}
                lang={shell.lang}
              />
            )}
            {shell.activePage === 'startup' && (
              <StartupManagerPage
                inventory={dashboard.visibleInventory}
                scanning={dashboard.startupScanning}
                includeAdvanced={dashboard.includeAdvanced}
                onIncludeAdvancedChange={(v) => void dashboard.handleIncludeAdvancedChange(v)}
                togglingItemId={dashboard.togglingItemId}
                onToggleItem={(item, enabled) => void dashboard.handleToggleItem(item, enabled)}
                highlightedItemId={shell.highlightedItemId}
                highlightNonce={shell.highlightNonce}
                lang={shell.lang}
              />
            )}
            {shell.activePage === 'settings' && (
              <SettingsAiPage
                overview={dashboard.overview}
                mcpConfig={dashboard.mcpConfig}
                baselines={dashboard.baselines}
                background={{
                  settings: bgExport.backgroundSettings,
                  busy: bgExport.bgBusy,
                  onToggleStartupTask: (enabled) => void bgExport.handleToggleStartupTask(enabled),
                  onTogglePostBootNotify: (enabled) =>
                    void bgExport.handleTogglePostBootNotify(enabled),
                  onToggleHibernateNotify: (enabled) =>
                    void bgExport.handleToggleHibernateNotify(enabled),
                  onSendTestNotification: () => void bgExport.handleSendTestNotification(),
                  onRepairIdentity: () => void bgExport.handleRepairIdentity(),
                  onToggleAlwaysRunAsAdmin: (enabled) =>
                    void bgExport.handleToggleAlwaysRunAsAdmin(enabled),
                  onRelaunchAsAdmin: () => void bgExport.handleRelaunchAsAdmin(),
                  onOpenWindowsSettings: (uri) => void bgExport.handleOpenWindowsSettings(uri),
                }}
                updates={{
                  settings: updates.updateSettings,
                  busy: updates.updateBusy,
                  onToggleAutoCheck: (enabled) =>
                    void updates.handleToggleAutoCheckUpdates(enabled),
                  onToggleIncludePrereleases: (enabled) =>
                    void updates.handleToggleIncludePrereleases(enabled),
                  onClearSkippedVersion: () => void updates.handleClearSkippedVersion(),
                }}
                appearance={{
                  lang: shell.lang,
                  onLangChange: shell.handleLangChange,
                  theme: shell.theme,
                  onThemeChange: shell.setTheme,
                  motion: shell.motion,
                  onMotionChange: shell.setMotion,
                  transparency: shell.transparency,
                  onTransparencyChange: shell.setTransparency,
                  scrollbars: shell.scrollbars,
                  onScrollbarsChange: shell.setScrollbars,
                  accent: shell.accent,
                  onAccentChange: shell.setAccent,
                  systemAppearance: shell.systemAppearance,
                }}
                acl={{
                  busy: dashboard.aclAction !== null,
                  action: dashboard.aclAction,
                  onGrant: () => void dashboard.handleGrantAcl(),
                  onRestore: () => void dashboard.handleRestoreAcl(),
                }}
                storage={{
                  exportingHistory: bgExport.exportingHistory,
                  exportingLogs: bgExport.exportingLogs,
                  importingHistory: bgExport.importingHistory,
                  lastHistoryExport: bgExport.lastHistoryExport,
                  lastLogExport: bgExport.lastLogExport,
                  lastImport: bgExport.lastImport,
                  onRevealExportedFile: (p) => void bgExport.handleRevealExportedFile(p),
                  onExportJson: () => void bgExport.handleExportJson(),
                  onExportLogs: () => void bgExport.handleExportLogs(),
                  onPickHistoryImport: bgExport.hasNativeHistoryPicker
                    ? () => void bgExport.handlePickHistoryImport()
                    : undefined,
                  onImportHistoryFile: (fileName, rawJson, byteSize) =>
                    void bgExport.handleImportHistoryFile(fileName, rawJson, byteSize),
                }}
                onCopyText={shell.handleCopyText}
                onJumpToBaselineCompare={handleJumpToBaselineCompare}
              />
            )}
          </>
        )
      )}

      {updates.updateCheck?.latest && (
        <UpdateModal
          open={updates.updateModalOpen}
          currentVersion={APP_VERSION}
          edition={updates.updateCheck.edition}
          assetName={updates.updateCheck.asset_name}
          release={updates.updateCheck.latest}
          applying={updates.applyingUpdate}
          progress={updates.updateProgress}
          lang={shell.lang}
          onUpdateNow={() => void updates.handleApplyUpdate()}
          onOpenGitHub={() => void updates.handleOpenExternalUrl(updates.updateCheck!.latest!.html_url)}
          onRemindLater={updates.closeUpdateModal}
          onSkipVersion={(ver) => void updates.handleSkipVersion(ver)}
          onOpenSettings={() => {
            updates.closeUpdateModal();
            shell.handleNavigatePage('settings');
          }}
        />
      )}

      {bgExport.pendingImport && (
        <HistoryImportModal
          open={true}
          fileName={bgExport.pendingImport.fileName}
          plan={bgExport.pendingImport.plan}
          applying={bgExport.importingHistory}
          lang={shell.lang}
          onChoosePolicy={(policy) => void bgExport.handleConfirmHistoryImport(policy)}
          onCancel={bgExport.handleCancelHistoryImport}
        />
      )}

      <ToastStack toasts={shell.toasts} onDismiss={shell.dismissToast} />
    </Layout>
  );
}

export default App;
