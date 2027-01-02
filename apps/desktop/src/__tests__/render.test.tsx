import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { createMockClient } from '../api/mockClient';
import { InitProgressView } from '../components/InitProgressView';
import { Layout } from '../components/Layout';
import { UpdateModal } from '../components/UpdateModal';
import { BootTypeBadge, bootTypeLabel } from '../components/ui/Badges';
import { BootTrendChart } from '../components/charts/BootTrendChart';
import { PhaseWaterfallChart } from '../components/charts/PhaseWaterfallChart';
import { getLocalizedReleaseNotes, getReleaseHighlights } from '../data/whatsNew';
import { AboutPage } from '../pages/AboutPage';
import { OverviewPage } from '../pages/OverviewPage';
import {
  SettingsAiPage,
  type SettingsAclSection,
  type SettingsAiPageProps,
  type SettingsAppearanceSection,
  type SettingsBackgroundSection,
  type SettingsStorageSection,
  type SettingsUpdatesSection,
} from '../pages/SettingsAiPage';
import { StartupManagerPage } from '../pages/StartupManagerPage';
import {
  WaterfallComparePage,
  type WaterfallComparePageProps,
  type WaterfallCompareSection,
  type WaterfallSingleSection,
} from '../pages/WaterfallComparePage';
import type {
  BackgroundSettings,
  BootOverviewDto,
  BootRecord,
  ChangeBaseline,
  McpConfigDto,
  PhaseWaterfallEntry,
} from '../types/boottime';

const noop = () => {};

function makeSettingsProps(args: {
  overview: BootOverviewDto;
  mcpConfig: McpConfigDto | null;
  baselines: ChangeBaseline[];
  backgroundSettings: BackgroundSettings | null;
  background?: Partial<SettingsBackgroundSection>;
  updates?: SettingsUpdatesSection;
  appearance?: Partial<SettingsAppearanceSection>;
  acl?: Partial<SettingsAclSection>;
  storage?: Partial<SettingsStorageSection>;
}): SettingsAiPageProps {
  return {
    overview: args.overview,
    mcpConfig: args.mcpConfig,
    baselines: args.baselines,
    background: {
      settings: args.backgroundSettings,
      busy: false,
      onToggleStartupTask: noop,
      onTogglePostBootNotify: noop,
      onSendTestNotification: noop,
      onRepairIdentity: noop,
      onOpenWindowsSettings: noop,
      ...args.background,
    },
    updates: args.updates,
    appearance: {
      lang: 'en-US',
      onLangChange: noop,
      theme: 'system',
      onThemeChange: noop,
      ...args.appearance,
    },
    acl: {
      busy: false,
      onGrant: noop,
      onRestore: noop,
      ...args.acl,
    },
    storage: {
      onExportJson: noop,
      ...args.storage,
    },
    onCopyText: async () => {},
    onJumpToBaselineCompare: noop,
  };
}

function makeWaterfallProps(args: {
  mode: WaterfallComparePageProps['mode'];
  boots: BootRecord[];
  baselines: ChangeBaseline[];
  lang: WaterfallComparePageProps['lang'];
  single: Partial<WaterfallSingleSection>;
  compare?: Partial<WaterfallCompareSection>;
}): WaterfallComparePageProps {
  const { boots, baselines } = args;
  return {
    mode: args.mode,
    onModeChange: noop,
    boots,
    baselines,
    single: {
      selectedBootId: boots[0]?.boot_id ?? '',
      onSelectBootId: noop,
      bootDetail: null,
      ...args.single,
    },
    compare: {
      subMode: 'baseline',
      onSubModeChange: noop,
      beforeBootId: boots[boots.length - 1]?.boot_id ?? '',
      afterBootId: boots[0]?.boot_id ?? '',
      onBeforeBootChange: noop,
      onAfterBootChange: noop,
      selectedBaselineId: baselines[0]?.id ?? '',
      onSelectBaselineId: noop,
      window: undefined,
      onWindowChange: noop,
      comparison: null,
      ...args.compare,
    },
    lang: args.lang,
  };
}

describe('SSR rendering of all 4 core pages', () => {
  it('renders OverviewPage with ACL banner, KPIs, baseline markers, and ranking', async () => {
    const client = createMockClient();
    const [overview, boots, baselines, ranking] = await Promise.all([
      client.getBootOverview(),
      client.listBoots(),
      client.listChangeHistory(),
      client.getSlowdownRanking(),
    ]);

    const html = renderToStaticMarkup(
      <OverviewPage
        overview={overview}
        boots={boots}
        baselines={baselines}
        ranking={ranking}
        lang="en-US"
        grantingAcl={false}
        onGrantAcl={noop}
        onJumpToBaselineCompare={noop}
        onJumpToBootDetail={noop}
        onJumpToStartupItem={noop}
      />,
    );

    expect(html).toContain('Event Log read-only access is not granted');
    expect(html).toContain('Grant Read-Only Access');
    expect(html).toContain('data-baseline-marker="baseline-onedrive-001"');
    expect(html).toContain('Microsoft OneDrive');
    expect(html).toContain('cursor-pointer');
    expect(html).toContain('Manage item');
  });

  it('renders WaterfallComparePage in both Single Boot and A/B Compare modes', async () => {
    const client = createMockClient();
    const [boots, baselines] = await Promise.all([
      client.listBoots(),
      client.listChangeHistory(),
    ]);
    const detail = await client.getBootDetail({ bootId: boots[0].boot_id });
    const comparison = await client.compareBoots({ baselineId: 'baseline-onedrive-001' });

    const singleHtml = renderToStaticMarkup(
      <WaterfallComparePage
        {...makeWaterfallProps({
          mode: 'single',
          boots,
          baselines,
          lang: 'en-US',
          single: { selectedBootId: boots[0].boot_id, bootDetail: detail },
          compare: { selectedBaselineId: 'baseline-onedrive-001', comparison },
        })}
      />,
    );

    expect(singleHtml).toContain('Boot Phase Waterfall');
    expect(singleHtml).toContain('Event 101 application slowdowns');
    expect(singleHtml).toContain('Shell-Core Run-Key Attribution');
    expect(singleHtml).toContain('SecurityHealthSystray.exe');

    const compareHtml = renderToStaticMarkup(
      <WaterfallComparePage
        {...makeWaterfallProps({
          mode: 'compare',
          boots,
          baselines,
          lang: 'zh-CN',
          single: { selectedBootId: boots[0].boot_id, bootDetail: detail },
          compare: { selectedBaselineId: 'baseline-onedrive-001', comparison },
        })}
      />,
    );

    expect(compareHtml).toContain('开机阶段耗时变化');
    expect(compareHtml).toContain('OneDrive');
    expect(compareHtml).toContain('启动项快照差异');
  });

  it('renders StartupManagerPage default vs advanced views', async () => {
    const client = createMockClient();
    const defaultInv = await client.listStartupItems({ includeAdvanced: false });
    const advancedInv = await client.listStartupItems({ includeAdvanced: true });

    const defaultHtml = renderToStaticMarkup(
      <StartupManagerPage
        inventory={defaultInv}
        includeAdvanced={false}
        onIncludeAdvancedChange={noop}
        togglingItemId={null}
        onToggleItem={noop}
        lang="en-US"
      />,
    );

    expect(defaultHtml).toContain('Discord');
    expect(defaultHtml).toContain('Show system &amp; advanced autoruns');
    expect(defaultHtml).not.toContain('7-Zip Shell Extension');

    const advHtml = renderToStaticMarkup(
      <StartupManagerPage
        inventory={advancedInv}
        includeAdvanced={true}
        onIncludeAdvancedChange={noop}
        togglingItemId={null}
        onToggleItem={noop}
        highlightedItemId={advancedInv.items[0]?.id ?? null}
        lang="en-US"
      />,
    );

    expect(advHtml).toContain('7-Zip Shell Extension');
    expect(advHtml).toContain('Adobe Creative Cloud');
    expect(advHtml).toContain('data-highlighted="true"');
    expect(advHtml).toContain('Event 101–103 slowdown delays aggregated across recent boots');
    expect(advHtml).toContain('No slowdown (Event 101–103) or Shell-Core Run-key launch time');
  });

  it('renders SettingsAiPage with Argus-style MCP panel, exact 7 tools, and redaction preview', async () => {
    const client = createMockClient();
    const [overview, mcpConfig, baselines, backgroundSettings] = await Promise.all([
      client.getBootOverview(),
      client.getMcpConfig(),
      client.listChangeHistory(),
      client.getBackgroundSettings(),
    ]);

    const html = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings,
        })}
      />,
    );

    expect(html).toContain('Background Tasks &amp; Boot Notifications');
    expect(html).toContain('data-bg-child-settings="true"');
    expect(html).not.toContain('Depends on startup check');
    expect(html).not.toContain('Enable startup check &amp; notifications');
    expect(html).toContain('io.github.ugospa.boottime');
    expect(html).toContain('AI Access (MCP)');
    expect(html).toContain('Copy AI Setup Prompt');
    expect(html).toContain('Copy JSON Config');
    expect(html).toContain('%LOCALAPPDATA%');
    expect(html).toContain('%USERPROFILE%');
    expect(html).toContain('&lt;args redacted&gt;');
    expect(html).toContain('&lt;user&gt;');
    expect(html).toContain('&lt;host&gt;');
    expect(html).toContain('NEVER re-enables startup items');
    for (const tool of mcpConfig.tools) {
      expect(html).toContain(tool);
    }
  });

  it('renders SettingsAiPage dependency-paused and Windows-muted states cleanly', async () => {
    const client = createMockClient();
    const [overview, mcpConfig, baselines, bg] = await Promise.all([
      client.getBootOverview(),
      client.getMcpConfig(),
      client.listChangeHistory(),
      client.getBackgroundSettings(),
    ]);

    const pausedHtml = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: {
            ...bg,
            startup_task_enabled: false,
            startup_registration: 'disabled',
            post_boot_notify_enabled: true,
            effective_post_boot_notify: false,
            windows_app_identity_registered: false,
            windows_notifications_enabled: false,
          },
          appearance: { theme: 'light' },
        })}
      />,
    );

    expect(pausedHtml).toContain('Disabled in Startup');
    expect(pausedHtml).not.toContain('data-bg-child-settings');
    expect(pausedHtml).not.toContain('Enable startup check &amp; notifications');
    expect(pausedHtml).not.toContain('Depends on startup check');
    expect(pausedHtml).not.toContain('Post-boot duration briefing notification');
    expect(pausedHtml).toContain('Repair Registration');

    const mutedWhileActiveHtml = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: {
            ...bg,
            startup_task_enabled: true,
            startup_registration: 'enabled',
            post_boot_notify_enabled: true,
            effective_post_boot_notify: true,
            windows_app_identity_registered: true,
            windows_notifications_enabled: false,
          },
          appearance: { theme: 'light' },
        })}
      />,
    );
    expect(mutedWhileActiveHtml).toContain('data-bg-child-settings="true"');
    expect(mutedWhileActiveHtml).toContain('currently turned off in Windows Settings');

    const registeredHtml = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: {
            ...bg,
            windows_app_identity_registered: true,
            is_elevated: false,
            always_run_as_admin: false,
          },
          background: {
            onToggleAlwaysRunAsAdmin: noop,
            onRelaunchAsAdmin: noop,
          },
          appearance: { theme: 'light' },
        })}
      />,
    );
    expect(registeredHtml).toContain('Repair Registration');
    expect(registeredHtml).toContain('Always run as Administrator on launch');
    expect(registeredHtml).toContain('Standard user');
    expect(registeredHtml).toContain('Restart as Administrator');

    const elevatedHtml = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: {
            ...bg,
            windows_app_identity_registered: true,
            is_elevated: true,
            always_run_as_admin: true,
          },
          background: {
            onToggleAlwaysRunAsAdmin: noop,
            onRelaunchAsAdmin: noop,
          },
          appearance: { lang: 'zh-CN', theme: 'dark' },
        })}
      />,
    );
    expect(elevatedHtml).toContain('启动时始终以管理员身份运行');
    expect(elevatedHtml).toContain('当前为管理员权限');
    expect(elevatedHtml).not.toContain('以管理员身份重启');
  });

  it('renders AboutPage in en-US and zh-CN with version, updates, Whats New, shortcuts, and MITNC-1.0 license', async () => {
    const client = createMockClient();
    const [updateSettings, updateCheck] = await Promise.all([
      client.getUpdateSettings(),
      client.checkForUpdates(),
    ]);

    const enHtml = renderToStaticMarkup(
      <AboutPage
        lang="en-US"
        updateSettings={updateSettings}
        updateCheck={updateCheck}
        onCheckForUpdates={noop}
        onOpenUpdateModal={noop}
        onApplyUpdate={noop}
        onClearSkippedVersion={noop}
      />,
    );
    expect(enHtml).toContain('4.0.0-beta3');
    expect(enHtml).toContain('Software Updates');
    expect(enHtml).toContain('What&#x27;s New');
    expect(enHtml).toContain('Check for Updates');
    expect(enHtml).toContain('Boot Comparison Presets');
    expect(enHtml).not.toContain('开机对比预设');
    expect(enHtml).not.toContain('## Assets');
    expect(enHtml).toContain('MITNC-1.0');
    expect(enHtml).toContain('data-about-card="architecture"');
    expect(enHtml).toContain('data-about-card="shortcuts"');
    expect(enHtml).toContain('Ctrl+5');
    expect(enHtml).toContain('Ctrl+W');
    expect(enHtml).toContain('Esc');
    expect(enHtml).toContain('Mouse Back / Alt+←');
    expect(enHtml).toContain('Mouse Forward / Alt+→');
    expect(enHtml).toContain('Auto-check on');
    expect(enHtml).toContain('https://github.com/uGoSPA/BootTime');

    const zhHtml = renderToStaticMarkup(
      <AboutPage
        lang="zh-CN"
        updateSettings={updateSettings}
        updateCheck={updateCheck}
        onCheckForUpdates={noop}
      />,
    );
    expect(zhHtml).toContain('关于 BootTime');
    expect(zhHtml).toContain('检查更新');
    expect(zhHtml).toContain('更新内容');
    expect(zhHtml).toContain('开机对比预设');
    expect(zhHtml).not.toContain('Boot Comparison Presets');
    expect(zhHtml).not.toContain('## Assets');
    expect(zhHtml).toContain('4.0.0-beta3');
    expect(zhHtml).toContain('MITNC-1.0');
    expect(zhHtml).toContain('data-about-card="architecture"');
    expect(zhHtml).toContain('data-about-card="shortcuts"');
    expect(zhHtml).toContain('Ctrl+5');
    expect(zhHtml).toContain('Ctrl+W');
    expect(zhHtml).toContain('鼠标后退键 / Alt+←');
    expect(zhHtml).toContain('最小化 BootTime');
  });

  it('selects pre-localized ReleaseInfo notes and What\'s New highlights with en-US fallback', () => {
    const release = {
      tag_name: 'v3.9.0',
      version: '3.9.0',
      name: 'BootTime 3.9.0',
      body: '## Highlights\n- Raw fallback body',
      localized_notes: {
        'en-US': '- English notes',
        'zh-CN': '- 中文更新说明',
      },
      html_url: 'https://github.com/uGoSPA/BootTime/releases/tag/v3.9.0',
      published_at: null,
      prerelease: false,
      assets: [],
    };
    expect(getLocalizedReleaseNotes(release, 'en-US')).toBe('- English notes');
    expect(getLocalizedReleaseNotes(release, 'zh-CN')).toBe('- 中文更新说明');

    const enOnlyRelease = { ...release, localized_notes: { 'en-US': '- English only' } };
    expect(getLocalizedReleaseNotes(enOnlyRelease, 'zh-CN')).toBe('- English only');

    const legacyRelease = { ...release, localized_notes: undefined };
    expect(getLocalizedReleaseNotes(legacyRelease, 'zh-CN')).toBe(
      '## Highlights\n- Raw fallback body',
    );

    const partialWhatsNew = {
      version: '3.9.0',
      date: '2027-01-01',
      highlights: { 'en-US': ['English fallback highlight'] },
    };
    expect(getReleaseHighlights(partialWhatsNew, 'zh-CN')).toEqual(['English fallback highlight']);
  });

  it('renders UpdateModal in EN and ZH with parsed What\'s New, SHA-256 note, and skip action', async () => {
    const client = createMockClient();
    const check = await client.checkForUpdates();
    const enModal = renderToStaticMarkup(
      <UpdateModal
        open={true}
        currentVersion="3.9.0"
        edition={check.edition}
        assetName={check.asset_name}
        release={check.latest!}
        applying={false}
        lang="en-US"
        onUpdateNow={noop}
        onOpenGitHub={noop}
        onRemindLater={noop}
        onSkipVersion={noop}
        onOpenSettings={noop}
      />,
    );
    expect(enModal).toContain('New Version Available');
    expect(enModal).toContain('4.0.0');
    expect(enModal).toContain('Boot Comparison Presets');
    expect(enModal).not.toContain('开机对比预设');
    expect(enModal).not.toContain('## Assets');
    expect(enModal).toContain('Don&#x27;t remind me for this version');
    expect(enModal).toContain('SHA256SUMS.txt');

    const zhModal = renderToStaticMarkup(
      <UpdateModal
        open={true}
        currentVersion="3.9.0"
        edition={check.edition}
        assetName={check.asset_name}
        release={check.latest!}
        applying={false}
        lang="zh-CN"
        onUpdateNow={noop}
        onOpenGitHub={noop}
        onRemindLater={noop}
        onSkipVersion={noop}
        onOpenSettings={noop}
      />,
    );
    expect(zhModal).toContain('发现新版本');
    expect(zhModal).toContain('开机对比预设');
    expect(zhModal).not.toContain('Boot Comparison Presets');
    expect(zhModal).not.toContain('## Assets');
    expect(zhModal).toContain('不再提示此版本');
    expect(zhModal).toContain('稍后提醒');
    expect(zhModal).toContain('立即更新');
    expect(zhModal).toContain('overscroll-contain');

    const progressModal = renderToStaticMarkup(
      <UpdateModal
        open={true}
        currentVersion="3.9.0"
        edition={check.edition}
        assetName={check.asset_name}
        release={check.latest!}
        applying={true}
        progress={{
          stage: 'downloading_asset',
          percent: 54,
          downloaded_bytes: 5_100_000,
          total_bytes: 9_420_000,
          asset_name: 'BootTime_4.0.0_x64-setup.exe',
        }}
        lang="zh-CN"
        onUpdateNow={noop}
        onOpenGitHub={noop}
        onRemindLater={noop}
        onSkipVersion={noop}
        onOpenSettings={noop}
      />,
    );
    expect(progressModal).toContain('role="progressbar"');
    expect(progressModal).toContain('54%');
    expect(progressModal).toContain('4.9 MB / 9.0 MB');
    expect(progressModal).toContain('正在下载安装包…');
  });

  it('renders SettingsAiPage transparent auto-check updates toggle', async () => {
    const client = createMockClient();
    const [overview, mcpConfig, baselines, bg, updateSettings] = await Promise.all([
      client.getBootOverview(),
      client.getMcpConfig(),
      client.listChangeHistory(),
      client.getBackgroundSettings(),
      client.getUpdateSettings(),
    ]);

    const html = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: bg,
          updates: { settings: updateSettings, onToggleAutoCheck: noop },
        })}
      />,
    );
    expect(html).toContain('Check for updates on launch');
    expect(html).not.toContain('Auto-check on');
    expect(html).not.toContain('Auto-check off');
  });

  it('renders Layout sidebar footer with only Refresh, Settings, and About (no theme/language)', () => {
    const html = renderToStaticMarkup(
      <Layout
        activePage="overview"
        onNavigate={noop}
        lang="en-US"
        isDemo={true}
        onRefresh={noop}
        refreshSpinning={true}
        lastRefreshedAt="2026-12-30T08:15:30.000Z"
      >
        <div>content</div>
      </Layout>,
    );

    expect(html).toContain('Refresh');
    expect(html).toContain('data-scroll-container="main"');
    expect(html).toContain('h-screen');
    expect(html).toContain('Refreshing…');
    expect(html).toContain('animate-spin');
    expect(html).toContain('Settings &amp; AI');
    expect(html).toContain('About');
    expect(html).not.toContain('aria-label="Light"');
    expect(html).not.toContain('aria-label="Dark"');
    expect(html).not.toContain('&gt;中文&lt;');

    const idleHtml = renderToStaticMarkup(
      <Layout
        activePage="overview"
        onNavigate={noop}
        lang="zh-CN"
        isDemo={true}
        onRefresh={noop}
        refreshSpinning={false}
        lastRefreshedAt="2026-12-30T08:15:30.000Z"
      >
        <div>content</div>
      </Layout>,
    );
    expect(idleHtml).toContain('上次 ');
    expect(idleHtml).toContain('text-[9.5px]');
    expect(idleHtml).toContain('text-[var(--win-ink-3)]');
    expect(idleHtml).toContain('opacity-85');
    expect(idleHtml).not.toContain('animate-spin');
    expect(idleHtml).toContain('v4.0.0-beta3');
    expect(idleHtml).not.toContain('>v3<');
  });

  it('renders 8 accent color options and gates Windows 11 sync strictly on supports_system_accent', async () => {
    const client = createMockClient();
    const [overview, mcpConfig, baselines, bg, updateSettings, win11Appearance] = await Promise.all([
      client.getBootOverview(),
      client.getMcpConfig(),
      client.listChangeHistory(),
      client.getBackgroundSettings(),
      client.getUpdateSettings(),
      client.getSystemAppearance(),
    ]);

    const win11En = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: bg,
          updates: { settings: updateSettings },
          appearance: {
            lang: 'en-US',
            theme: 'light',
            accent: 'system',
            onAccentChange: noop,
            systemAppearance: win11Appearance,
          },
        })}
      />,
    );
    for (const label of ['Red', 'Orange', 'Yellow', 'Green', 'Cyan', 'Blue', 'Purple', 'Magenta']) {
      expect(win11En).toContain(label);
    }
    expect(win11En).toContain('Sync with Windows 11');
    expect(win11En).toContain('Open Colors');
    expect(win11En).toContain('#6b69d6');

    const win11Zh = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: bg,
          updates: { settings: updateSettings },
          appearance: {
            lang: 'zh-CN',
            theme: 'dark',
            accent: 'blue',
            onAccentChange: noop,
            systemAppearance: win11Appearance,
          },
        })}
      />,
    );
    for (const label of ['红', '橙', '黄', '绿', '青', '蓝', '紫', '品红']) {
      expect(win11Zh).toContain(label);
    }
    expect(win11Zh).toContain('与 Windows 11 系统色系同步');
    expect(win11Zh).toContain('打开颜色设置');

    // Windows 10 MUST hide the system color sync option completely.
    const win10En = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: bg,
          updates: { settings: updateSettings },
          appearance: {
            lang: 'en-US',
            theme: 'light',
            accent: 'blue',
            onAccentChange: noop,
            systemAppearance: {
              supports_system_accent: false,
              windows_build: 19045,
              accent_hex: null,
              accent_light_hex: null,
              accent_dark_hex: null,
            },
          },
        })}
      />,
    );
    expect(win10En).not.toContain('Sync with Windows 11');
    expect(win10En).not.toContain('Open Colors');
    expect(win10En).toContain('Magenta');
  });

  it('renders InitProgressView with progressbar and localized stages in EN and ZH-CN', () => {
    const enHtml = renderToStaticMarkup(
      <InitProgressView progress={{ stage: 'reading_telemetry', percent: 45 }} lang="en-US" />,
    );
    expect(enHtml).toContain('Initializing BootTime');
    expect(enHtml).toContain('Reading boot telemetry events…');
    expect(enHtml).toContain('role="progressbar"');
    expect(enHtml).toContain('aria-valuenow="45"');
    expect(enHtml).toContain('45%');

    const zhHtml = renderToStaticMarkup(
      <InitProgressView progress={{ stage: 'scanning_startup', percent: 75 }} lang="zh-CN" />,
    );
    expect(zhHtml).toContain('正在初始化 BootTime');
    expect(zhHtml).toContain('正在扫描开机项与自启项…');
    expect(zhHtml).toContain('aria-valuenow="75"');
    expect(zhHtml).toContain('75%');
  });

  it('renders StartupManagerPage inline scanning pill and empty-table loading state', () => {
    const html = renderToStaticMarkup(
      <StartupManagerPage
        inventory={null}
        scanning={true}
        includeAdvanced={false}
        onIncludeAdvancedChange={noop}
        togglingItemId={null}
        onToggleItem={noop}
        lang="en-US"
      />,
    );
    expect(html).toContain('Refreshing startup items…');
    expect(html).not.toContain('No startup items match your filters.');

    const zhHtml = renderToStaticMarkup(
      <StartupManagerPage
        inventory={null}
        scanning={true}
        includeAdvanced={false}
        onIncludeAdvancedChange={noop}
        togglingItemId={null}
        onToggleItem={noop}
        lang="zh-CN"
      />,
    );
    expect(zhHtml).toContain('正在刷新开机项…');
  });

  it('merges ACL action into one smart button and unifies Settings card headers (#28)', async () => {
    const client = createMockClient();
    const [baseOverview, mcpConfig, baselines, bg, updateSettings] = await Promise.all([
      client.getBootOverview(),
      client.getMcpConfig(),
      client.listChangeHistory(),
      client.getBackgroundSettings(),
      client.getUpdateSettings(),
    ]);

    const grantedNoBackup = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview: {
            ...baseOverview,
            acl: { state: 'granted', backup_exists: false, message: null },
          },
          mcpConfig,
          baselines,
          backgroundSettings: bg,
          updates: { settings: updateSettings },
          appearance: { lang: 'en-US', theme: 'light' },
          acl: { busy: false, action: null },
          storage: { onExportLogs: noop, onPickHistoryImport: noop },
        })}
      />,
    );
    expect(grantedNoBackup).toContain('data-acl-action="revoke"');
    expect(grantedNoBackup).toContain('data-icon-host="true"');
    expect(grantedNoBackup).toContain('data-icon-motion="shield-off"');
    expect(grantedNoBackup).toContain('Revoke Read-Only Access');
    expect(grantedNoBackup).toContain('without uninstalling BootTime');
    expect(grantedNoBackup).not.toContain('data-acl-action="grant"');
    expect(grantedNoBackup).toContain('data-settings-card="ai-mcp"');
    expect(grantedNoBackup).toContain('data-settings-card="history-db"');
    expect(grantedNoBackup).toContain('data-settings-card="diagnostic-logs"');
    expect(grantedNoBackup).toContain('data-settings-card="acl"');
    expect((grantedNoBackup.match(/data-card-actions="vertical"/g) ?? []).length).toBe(4);

    const notGrantedNoBackup = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview: {
            ...baseOverview,
            acl: { state: 'not_granted', backup_exists: false, message: null },
          },
          mcpConfig,
          baselines,
          backgroundSettings: bg,
          updates: { settings: updateSettings },
          appearance: { lang: 'zh-CN', theme: 'light' },
          acl: { busy: false, action: null },
        })}
      />,
    );
    expect(notGrantedNoBackup).toContain('data-acl-action="grant"');
    expect(notGrantedNoBackup).toContain('一键授予只读权限');
    expect(notGrantedNoBackup).not.toContain('data-acl-action="revoke"');
    expect(notGrantedNoBackup).not.toContain('data-acl-action="restore-backup"');
    expect(notGrantedNoBackup).not.toContain('无需卸载 BootTime');

    const notGrantedWithBackup = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview: {
            ...baseOverview,
            acl: { state: 'not_granted', backup_exists: true, message: null },
          },
          mcpConfig,
          baselines,
          backgroundSettings: bg,
          updates: { settings: updateSettings },
          appearance: { lang: 'zh-CN', theme: 'light' },
          acl: { busy: false, action: null },
        })}
      />,
    );
    expect(notGrantedWithBackup).toContain('data-acl-action="grant"');
    expect(notGrantedWithBackup).toContain('data-acl-action="restore-backup"');
    expect(notGrantedWithBackup).toContain('恢复原始 ACL 备份');
  });

  it('renders exporting spinner/lock and persistent saved-path banner for history export', async () => {
    const client = createMockClient();
    const [overview, mcpConfig, baselines, bg, updateSettings] = await Promise.all([
      client.getBootOverview(),
      client.getMcpConfig(),
      client.listChangeHistory(),
      client.getBackgroundSettings(),
      client.getUpdateSettings(),
    ]);

    const exportingHtml = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: bg,
          updates: { settings: updateSettings },
          appearance: { lang: 'zh-CN', theme: 'light' },
          storage: {
            exportingHistory: true,
            exportingLogs: true,
            onExportLogs: noop,
          },
        })}
      />,
    );
    expect(exportingHtml).toContain('正在导出…');
    expect(exportingHtml).toContain('正在导出日志…');
    expect(exportingHtml).toContain('animate-spin');

    const exportedHtml = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: bg,
          updates: { settings: updateSettings },
          appearance: { lang: 'en-US', theme: 'light' },
          storage: {
            exportingHistory: false,
            exportingLogs: false,
            lastHistoryExport: {
              path: 'C:\\Users\\Alice\\Downloads\\boottime-history-20261230-123000.json',
              file_name: 'boottime-history-20261230-123000.json',
              bytes: 4096,
            },
            lastLogExport: {
              path: 'C:\\Users\\Alice\\Downloads\\boottime-logs-20261230-123000.log',
              file_name: 'boottime-logs-20261230-123000.log',
              bytes: 2048,
            },
            onRevealExportedFile: noop,
            onExportLogs: noop,
            onPickHistoryImport: noop,
          },
        })}
      />,
    );
    expect(exportedHtml).toContain('data-settings-card="history-db"');
    expect(exportedHtml).toContain('data-settings-card="diagnostic-logs"');
    expect(exportedHtml).toContain('Diagnostic Logs');
    expect(exportedHtml).toContain(overview.log_path);
    expect(exportedHtml).toContain('Export Logs');
    expect(exportedHtml).toContain('Exported to');
    expect(exportedHtml).toContain('boottime-history-20261230-123000.json');
    expect(exportedHtml).toContain('boottime-logs-20261230-123000.log');
    expect(exportedHtml).not.toContain('type="file"');
    expect(exportedHtml).toContain('Show in Folder');
    expect(exportedHtml).toContain('Copy Path');
  });

  it('renders Hibernate Resume badge and accurate unknown label via bootTypeLabel', () => {
    const enHib = renderToStaticMarkup(<BootTypeBadge type="hibernate" lang="en-US" />);
    const zhHib = renderToStaticMarkup(<BootTypeBadge type="hibernate" lang="zh-CN" />);
    expect(enHib).toContain('Hibernate Resume');
    expect(zhHib).toContain('休眠恢复');
    expect(bootTypeLabel('unknown', 'en-US')).toBe('Unknown');
    expect(bootTypeLabel('unknown', 'zh-CN')).toBe('未知');
    expect(bootTypeLabel('hibernate', 'en-US')).toBe('Hibernate Resume');
    expect(bootTypeLabel('hibernate', 'zh-CN')).toBe('休眠恢复');
  });

  it('renders resume phase waterfall with hiber_read_ms and omits Cold-Boot-only rows', () => {
    const resumeBoot = {
      boot_id: '2026-12-31T17:20:31.853Z',
      boot_start_utc: '2026-12-31T17:20:31.853Z',
      recorded_at_utc: '2026-12-31T17:20:34.167Z',
      start_known: true,
      boot_start_raw: '2026-12-31T17:20:31.853Z',
      boot_type: 'hibernate' as const,
      is_degraded: false,
      firmware_ms: 2886,
      phases: {
        firmware_ms: 2886,
        hiber_read_ms: 2997,
        kernel_init_ms: null,
        driver_init_ms: 1378,
        devices_init_ms: null,
        prefetch_init_ms: null,
        smss_init_ms: null,
        winlogon_init_ms: null,
        explorer_init_ms: null,
        shell_startup_ms: null,
        main_path_ms: 5870,
        post_boot_ms: 0,
        total_ms: 5870,
        user_logon_wait_ms: 0,
      },
      startup_apps_count: 0,
    };

    const resumePhases: PhaseWaterfallEntry[] = [
      {
        phase: 'firmware_ms',
        label: 'Firmware (BIOS/UEFI POST)',
        duration_ms: 2886,
        start_offset_ms: 0,
        is_summary: false,
        is_firmware: true,
      },
      {
        phase: 'hiber_read_ms',
        label: 'Hibernate image read',
        duration_ms: 2997,
        start_offset_ms: 0,
        is_summary: false,
        is_firmware: false,
      },
      {
        phase: 'driver_init_ms',
        label: 'Driver init',
        duration_ms: 1378,
        start_offset_ms: 2997,
        is_summary: false,
        is_firmware: false,
      },
      {
        phase: 'main_path_ms',
        label: 'To desktop (MainPath)',
        duration_ms: 5870,
        start_offset_ms: 0,
        is_summary: true,
        is_firmware: false,
      },
      {
        phase: 'total_ms',
        label: 'Total OS boot',
        duration_ms: 5870,
        start_offset_ms: 0,
        is_summary: true,
        is_firmware: false,
      },
    ];

    const zhHtml = renderToStaticMarkup(
      <PhaseWaterfallChart boot={resumeBoot} phases={resumePhases} lang="zh-CN" />,
    );
    expect(zhHtml).toContain('休眠镜像读取');
    expect(zhHtml).not.toContain('内核初始化');

    // #4: Cold/Fast boot on Windows 10/11 renders precomputed phases without absent shell_startup_ms.
    const win11Boot: BootRecord = {
      ...resumeBoot,
      boot_type: 'cold',
      phases: {
        ...resumeBoot.phases,
        hiber_read_ms: null,
        kernel_init_ms: 49,
        driver_init_ms: 7097,
        devices_init_ms: 2208,
        prefetch_init_ms: 0,
        smss_init_ms: 14186,
        winlogon_init_ms: 1087,
        explorer_init_ms: 3715,
        shell_startup_ms: null,
        main_path_ms: 28829,
        post_boot_ms: 35944,
        total_ms: 64773,
      },
    };
    const win11Phases: PhaseWaterfallEntry[] = [
      {
        phase: 'winlogon_init_ms',
        label: 'Winlogon init',
        duration_ms: 1087,
        start_offset_ms: 23540,
        is_summary: false,
        is_firmware: false,
      },
      {
        phase: 'main_path_ms',
        label: 'To desktop (MainPath)',
        duration_ms: 28829,
        start_offset_ms: 0,
        is_summary: true,
        is_firmware: false,
      },
      {
        phase: 'total_ms',
        label: 'Total OS boot',
        duration_ms: 64773,
        start_offset_ms: 0,
        is_summary: true,
        is_firmware: false,
      },
    ];
    const win11Html = renderToStaticMarkup(
      <PhaseWaterfallChart boot={win11Boot} phases={win11Phases} lang="en-US" />,
    );
    expect(win11Html).toContain('Winlogon');
    expect(win11Html).toContain('1.09 s');
    expect(win11Html).not.toContain('Shell startup');
  });

  it('renders Hibernate Resume notification child card in SettingsAiPage (active and paused)', async () => {
    const client = createMockClient();
    const [overview, mcpConfig, baselines, bg] = await Promise.all([
      client.getBootOverview(),
      client.getMcpConfig(),
      client.listChangeHistory(),
      client.getBackgroundSettings(),
    ]);

    const activeHtml = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: {
            ...bg,
            startup_task_enabled: true,
            hibernate_notify_enabled: true,
            hibernate_task_registration: 'enabled',
            hibernate_task_command: '"C:\\Program Files\\BootTime\\BootTime.exe" --post-resume',
            effective_hibernate_notify: true,
          },
          background: { onToggleHibernateNotify: noop },
          appearance: { lang: 'zh-CN', theme: 'light' },
        })}
      />,
    );
    expect(activeHtml).toContain('休眠恢复通知');
    expect(activeHtml).toContain('data-bg-child-settings="true"');
    expect(activeHtml).not.toContain('计划任务已启用');
    expect(activeHtml).not.toContain('依赖于开机后检查任务');
    expect(activeHtml).toContain('--post-resume');

    const pausedHtml = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: {
            ...bg,
            startup_task_enabled: false,
            startup_registration: 'disabled',
            hibernate_notify_enabled: true,
            hibernate_task_registration: 'not_registered',
            hibernate_task_command: null,
            effective_hibernate_notify: false,
          },
          background: { onToggleHibernateNotify: noop },
          appearance: { lang: 'en-US', theme: 'light' },
        })}
      />,
    );
    expect(pausedHtml).not.toContain('data-bg-child-settings');
    expect(pausedHtml).not.toContain('Hibernate resume notification');
    expect(pausedHtml).not.toContain('Paused (scheduled task removed)');
  });

  it('switches BootTrendChart X-axis tick unit to month for dense multi-month All history (#13)', () => {
    const startMs = new Date('2026-08-01T12:00:00Z').getTime();
    const manyBoots = Array.from({ length: 60 }, (_, idx) => {
      const iso = new Date(startMs + idx * 60 * 3_600_000).toISOString();
      return {
        boot_id: `boot-dense-${idx}`,
        boot_start_utc: iso,
        recorded_at_utc: iso,
        start_known: true,
        boot_start_raw: null,
        boot_type: 'cold' as const,
        is_degraded: false,
        firmware_ms: 2800,
        phases: {
          firmware_ms: 2800,
          kernel_init_ms: 1500,
          driver_init_ms: 2000,
          devices_init_ms: 1200,
          prefetch_init_ms: null,
          smss_init_ms: 900,
          winlogon_init_ms: 1500,
          explorer_init_ms: 1800,
          shell_startup_ms: 1100,
          hiber_read_ms: null,
          main_path_ms: 10000,
          post_boot_ms: 4000,
          total_ms: 14000,
          user_logon_wait_ms: 500,
        },
        startup_apps_count: 4,
      };
    });

    const html = renderToStaticMarkup(
      <BootTrendChart
        boots={manyBoots}
        baselines={[]}
        lang="zh-CN"
        onSelectBaseline={noop}
      />,
    );

    expect(html).toContain('data-tick-unit="month"');
    expect(html).toContain('2026/09');
    expect(html).toContain('2026/10');
  });

  it('renders BootTrendChart full-column hit slots, PostBoot hatch pattern, and 2-tier stacked legend (#16, #17, #19)', async () => {
    const client = createMockClient();
    const [boots, baselines] = await Promise.all([
      client.listBoots(),
      client.listChangeHistory(),
    ]);

    const html = renderToStaticMarkup(
      <BootTrendChart
        boots={boots}
        baselines={baselines}
        lang="zh-CN"
        onSelectBaseline={noop}
        onSelectBoot={noop}
      />,
    );

    // #16: Every boot has a full-height transparent hit slot covering empty space above short bars & top degraded dots
    for (const boot of boots) {
      expect(html).toContain(`data-boot-hit-slot="${boot.boot_id}"`);
    }
    expect(html).toContain('height="218"');

    // #17: Distinct centered PostBoot hatch pattern + 2-tier stacked legend swatches + no mismatched opacity hack
    expect(html).toContain('id="bt-post-boot-hatch"');
    expect(html).toContain('x1="3"');
    expect(html).toContain('fill="url(#bt-post-boot-hatch)"');
    expect(html).toContain('data-legend-segment="main_path"');
    expect(html).toContain('data-legend-segment="post_boot"');
    expect(html).not.toContain('fill-opacity="0.68"');
    expect(html).not.toContain('bg-[var(--win-chart-post)] opacity-75');

    // #19: Degraded legend item explains Windows rolling baseline on hover
    expect(html).toContain('BootIsDegradation');

    // #17: Fast Startup BootTypeBadge uses matching --win-chart-post-subtle / --win-chart-post-stroke tokens
    const fastBadgeHtml = renderToStaticMarkup(
      <BootTypeBadge type="fast_startup" lang="en-US" />,
    );
    expect(fastBadgeHtml).toContain('--win-chart-post-subtle');
    expect(fastBadgeHtml).toContain('--win-chart-post-stroke');
    expect(fastBadgeHtml).not.toContain('--win-info-bg');

    // #19 + #16: Degraded Hibernate Resume boot with post_boot_ms === 0 renders degraded dot cleanly above mainY
    const hiberDegraded: BootRecord = {
      ...boots[0],
      boot_id: 'boot-hiber-degraded',
      boot_type: 'hibernate',
      is_degraded: true,
      phases: {
        ...boots[0].phases,
        main_path_ms: 40_000,
        post_boot_ms: 0,
        total_ms: 40_000,
      },
    };
    const hiberHtml = renderToStaticMarkup(
      <BootTrendChart
        boots={[hiberDegraded]}
        baselines={[]}
        lang="en-US"
        onSelectBaseline={noop}
        onSelectBoot={noop}
      />,
    );
    expect(hiberHtml).toContain('data-boot-hit-slot="boot-hiber-degraded"');
    expect(hiberHtml).toContain('fill="var(--win-chart-degraded)"');
    expect(hiberHtml).not.toContain('fill="url(#bt-post-boot-hatch)"');
  });

  it('renders WaterfallComparePage degradation InfoBar for degraded boots with and without Event 100 details (#19)', async () => {
    const client = createMockClient();
    const [boots, baselines] = await Promise.all([
      client.listBoots(),
      client.listChangeHistory(),
    ]);

    const degradedBoot = boots.find((b) => b.is_degraded)!;
    const healthyBoot = boots.find((b) => !b.is_degraded)!;
    const degradedDetail = await client.getBootDetail({ bootId: degradedBoot.boot_id });
    const healthyDetail = await client.getBootDetail({ bootId: healthyBoot.boot_id });

    const degradedZhHtml = renderToStaticMarkup(
      <WaterfallComparePage
        {...makeWaterfallProps({
          mode: 'single',
          boots,
          baselines,
          lang: 'zh-CN',
          single: { selectedBootId: degradedBoot.boot_id, bootDetail: degradedDetail },
        })}
      />,
    );
    expect(degradedZhHtml).toContain('data-degradation-banner="true"');
    expect(degradedZhHtml).toContain('Windows 判定本次开机偏慢异常');
    expect(degradedZhHtml).toContain('滚动基线');

    // Legacy degraded record (without degradation struct) still renders the rolling-baseline InfoBar
    const legacyEnHtml = renderToStaticMarkup(
      <WaterfallComparePage
        {...makeWaterfallProps({
          mode: 'single',
          boots,
          baselines,
          lang: 'en-US',
          single: {
            selectedBootId: degradedBoot.boot_id,
            bootDetail: {
              ...degradedDetail,
              boot: { ...degradedDetail.boot, degradation: null },
              slowdowns: [],
            },
          },
        })}
      />,
    );
    expect(legacyEnHtml).toContain('data-degradation-banner="true"');
    expect(legacyEnHtml).toContain('Flagged as Degraded by Windows');
    expect(legacyEnHtml).toContain('Event 101–110');

    // Healthy boot must NOT render the degradation InfoBar
    const healthyHtml = renderToStaticMarkup(
      <WaterfallComparePage
        {...makeWaterfallProps({
          mode: 'single',
          boots,
          baselines,
          lang: 'en-US',
          single: { selectedBootId: healthyBoot.boot_id, bootDetail: healthyDetail },
        })}
      />,
    );
    expect(healthyHtml).not.toContain('data-degradation-banner');
  });

  it('renders balanced full-width appearance card with visual effects controls (#21)', async () => {
    const client = createMockClient();
    const [overview, mcpConfig, baselines, bg, updateSettings, sys] = await Promise.all([
      client.getBootOverview(),
      client.getMcpConfig(),
      client.listChangeHistory(),
      client.getBackgroundSettings(),
      client.getUpdateSettings(),
      client.getSystemAppearance(),
    ]);

    const html = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: bg,
          updates: { settings: updateSettings },
          appearance: {
            lang: 'zh-CN',
            theme: 'dark',
            motion: 'system',
            transparency: 'on',
            scrollbars: 'off',
            systemAppearance: sys,
          },
        })}
      />,
    );

    expect(html).toContain('data-settings-card="appearance"');
    expect(html).toContain('data-settings-card="acl"');
    expect(html).toContain('视觉效果');
    expect(html).toContain('透明效果');
    expect(html).toContain('始终显示滚动条');
    expect(html).toContain('打开视觉效果');
  });

  it('renders live update progress bar inside AboutPage Software Updates card (#22)', async () => {
    const client = createMockClient();
    const [updateSettings, updateCheck] = await Promise.all([
      client.getUpdateSettings(),
      client.checkForUpdates(),
    ]);

    const html = renderToStaticMarkup(
      <AboutPage
        lang="en-US"
        updateSettings={updateSettings}
        updateCheck={updateCheck}
        applyingUpdate={true}
        updateProgress={{
          stage: 'downloading_asset',
          percent: 64,
          downloaded_bytes: 5 * 1024 * 1024,
          total_bytes: 10 * 1024 * 1024,
          asset_name: 'BootTime_4.0.0_x64-setup.exe',
        }}
        onCheckForUpdates={noop}
        onApplyUpdate={noop}
      />,
    );

    expect(html).toContain('data-update-progress="true"');
    expect(html).toContain('role="progressbar"');
    expect(html).toContain('aria-valuenow="64"');
    expect(html).toContain('64%');
    expect(html).toContain('5.0 MB / 10.0 MB');
  });

  it('folds What\'s New tabs to one row, pins outdated current version at tail, and renders staggered feature cards (#23)', async () => {
    const client = createMockClient();
    const [updateSettings, updateCheck] = await Promise.all([
      client.getUpdateSettings(),
      client.checkForUpdates(),
    ]);

    const html = renderToStaticMarkup(
      <AboutPage
        lang="en-US"
        updateSettings={{ ...updateSettings, current_version: '3.0.0' }}
        updateCheck={updateCheck}
        onCheckForUpdates={noop}
      />,
    );

    expect(html).toContain('data-whats-new-tabs="single-row"');
    expect(html).toContain('data-whats-new-more="true"');
    expect(html).toContain('data-version-tab="3.0.0"');
    expect(html).toContain('Current · v3.0.0');
    expect(html).toContain('data-release-card="true"');
    expect(html).toContain('win-release-card');
    expect(html).toContain('data-release-tone="feature"');
    expect(html).toContain('data-release-card-bar="true"');
    expect(html).toContain('win-motion-card-rise');
    expect(html).toContain('animation-delay:0ms');

    // Verify titled built-in release cards (no incoming update selected) highlight only on hover (#25)
    const builtInHtml = renderToStaticMarkup(
      <AboutPage
        lang="en-US"
        updateSettings={updateSettings}
        updateCheck={null}
        onCheckForUpdates={noop}
      />,
    );
    expect(builtInHtml).toContain('win-release-card-title');
    const firstCardMatch = /<article[^>]*data-release-card="true"[^>]*>[\s\S]*?<\/article>/.exec(
      builtInHtml,
    );
    expect(firstCardMatch).not.toBeNull();
    expect(firstCardMatch![0]).not.toContain('border-[var(--win-success-stroke)]');
    expect(firstCardMatch![0]).not.toContain('text-[var(--win-success)]');
  });

  it('renders Boot Time Trend multi-select boot type filter bar and empty-state reset action (#24)', async () => {
    const client = createMockClient();
    const [overview, boots, baselines, ranking] = await Promise.all([
      client.getBootOverview(),
      client.listBoots(),
      client.listChangeHistory(),
      client.getSlowdownRanking(),
    ]);

    const overviewHtml = renderToStaticMarkup(
      <OverviewPage
        overview={overview}
        boots={boots}
        baselines={baselines}
        ranking={ranking}
        lang="zh-CN"
        grantingAcl={false}
        onGrantAcl={noop}
        onJumpToBaselineCompare={noop}
        onJumpToBootDetail={noop}
        onJumpToStartupItem={noop}
      />,
    );

    expect(overviewHtml).toContain('data-trend-filter-bar="true"');
    expect(overviewHtml).toContain('data-trend-filter-type="all"');
    expect(overviewHtml).toContain('data-trend-filter-type="cold"');
    expect(overviewHtml).toContain('data-trend-filter-type="fast_startup"');
    expect(overviewHtml).toContain('data-trend-filter-type="hibernate"');

    const emptyFilteredHtml = renderToStaticMarkup(
      <BootTrendChart
        boots={[]}
        baselines={[]}
        lang="zh-CN"
        hideBootTypeLegend={true}
        emptyMessage="当前筛选的开机类型暂无记录。"
        emptyActionLabel="显示全部类型"
        onEmptyAction={noop}
        onSelectBaseline={noop}
      />,
    );
    expect(emptyFilteredHtml).toContain('当前筛选的开机类型暂无记录。');
    expect(emptyFilteredHtml).toContain('显示全部类型');
  });

  it('shows system-off notice under Transparency Effects and renders beta update toggle and badges (#29)', async () => {
    const client = createMockClient();
    const [overview, mcpConfig, baselines, bg, updateSettings, sys] = await Promise.all([
      client.getBootOverview(),
      client.getMcpConfig(),
      client.listChangeHistory(),
      client.getBackgroundSettings(),
      client.getUpdateSettings(),
      client.getSystemAppearance(),
    ]);

    const sysOffOn = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: bg,
          updates: {
            settings: { ...updateSettings, include_prereleases: true },
            onToggleAutoCheck: noop,
            onToggleIncludePrereleases: noop,
          },
          appearance: {
            lang: 'zh-CN',
            theme: 'dark',
            transparency: 'on',
            systemAppearance: { ...sys, transparency_enabled: false },
          },
        })}
      />,
    );
    expect(sysOffOn).toContain('data-transparency-system-off="true"');
    expect(sysOffOn).toContain('Windows 系统的「透明效果」当前已关闭');
    expect(sysOffOn).toContain('data-settings-row="include-prereleases"');
    expect(sysOffOn).toContain('接收测试版（Beta / Pre-release）更新');

    const sysOffSystem = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: bg,
          updates: { settings: updateSettings },
          appearance: {
            lang: 'en-US',
            theme: 'dark',
            transparency: 'system',
            systemAppearance: { ...sys, transparency_enabled: false },
          },
        })}
      />,
    );
    expect(sysOffSystem).not.toContain('data-transparency-system-off="true"');

    const sysOffPrefOff = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: bg,
          updates: { settings: updateSettings },
          appearance: {
            lang: 'en-US',
            theme: 'dark',
            transparency: 'off',
            systemAppearance: { ...sys, transparency_enabled: false },
          },
        })}
      />,
    );
    expect(sysOffPrefOff).not.toContain('data-transparency-system-off="true"');

    const sysOn = renderToStaticMarkup(
      <SettingsAiPage
        {...makeSettingsProps({
          overview,
          mcpConfig,
          baselines,
          backgroundSettings: bg,
          updates: { settings: updateSettings },
          appearance: {
            lang: 'en-US',
            theme: 'dark',
            transparency: 'on',
            systemAppearance: { ...sys, transparency_enabled: true },
          },
        })}
      />,
    );
    expect(sysOn).not.toContain('data-transparency-system-off="true"');

    await client.setIncludePrereleases(true);
    const [betaSettings, betaCheck] = await Promise.all([
      client.getUpdateSettings(),
      client.checkForUpdates(),
    ]);
    const aboutBeta = renderToStaticMarkup(
      <AboutPage
        lang="zh-CN"
        updateSettings={betaSettings}
        updateCheck={betaCheck}
        onCheckForUpdates={noop}
      />,
    );
    expect(aboutBeta).toContain('data-update-channel-badge="beta"');
    expect(aboutBeta).toContain('测试版通道');
    expect(aboutBeta).toContain('data-release-prerelease-badge="true"');

    const modalBeta = renderToStaticMarkup(
      <UpdateModal
        open={true}
        currentVersion="4.0.0-beta3"
        edition={betaCheck.edition}
        assetName={betaCheck.asset_name}
        release={betaCheck.latest!}
        applying={false}
        lang="en-US"
        onUpdateNow={noop}
        onOpenGitHub={noop}
        onRemindLater={noop}
        onSkipVersion={noop}
        onOpenSettings={noop}
      />,
    );
    expect(modalBeta).toContain('data-release-prerelease-badge="true"');
    expect(modalBeta).toContain('Beta / Pre-release');
  });
});
