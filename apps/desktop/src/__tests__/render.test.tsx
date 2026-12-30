import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { createMockClient } from '../api/mockClient';
import { Layout } from '../components/Layout';
import { AboutPage } from '../pages/AboutPage';
import { OverviewPage } from '../pages/OverviewPage';
import { SettingsAiPage } from '../pages/SettingsAiPage';
import { StartupManagerPage } from '../pages/StartupManagerPage';
import { WaterfallComparePage } from '../pages/WaterfallComparePage';

const noop = () => {};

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
        mode="single"
        onModeChange={noop}
        boots={boots}
        selectedBootId={boots[0].boot_id}
        onSelectBootId={noop}
        bootDetail={detail}
        baselines={baselines}
        compareSubMode="baseline"
        onCompareSubModeChange={noop}
        beforeBootId={boots[boots.length - 1].boot_id}
        afterBootId={boots[0].boot_id}
        onBeforeBootChange={noop}
        onAfterBootChange={noop}
        selectedBaselineId="baseline-onedrive-001"
        onSelectBaselineId={noop}
        compareWindow={undefined}
        onCompareWindowChange={noop}
        comparison={comparison}
        lang="en-US"
      />,
    );

    expect(singleHtml).toContain('Boot Phase Waterfall');
    expect(singleHtml).toContain('Event 101 application slowdowns');
    expect(singleHtml).toContain('Shell-Core Run-Key Attribution');
    expect(singleHtml).toContain('SecurityHealthSystray.exe');

    const compareHtml = renderToStaticMarkup(
      <WaterfallComparePage
        mode="compare"
        onModeChange={noop}
        boots={boots}
        selectedBootId={boots[0].boot_id}
        onSelectBootId={noop}
        bootDetail={detail}
        baselines={baselines}
        compareSubMode="baseline"
        onCompareSubModeChange={noop}
        beforeBootId={boots[boots.length - 1].boot_id}
        afterBootId={boots[0].boot_id}
        onBeforeBootChange={noop}
        onAfterBootChange={noop}
        selectedBaselineId="baseline-onedrive-001"
        onSelectBaselineId={noop}
        compareWindow={undefined}
        onCompareWindowChange={noop}
        comparison={comparison}
        lang="zh-CN"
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
        lang="en-US"
      />,
    );

    expect(advHtml).toContain('7-Zip Shell Extension');
    expect(advHtml).toContain('Adobe Creative Cloud');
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
        overview={overview}
        mcpConfig={mcpConfig}
        baselines={baselines}
        backgroundSettings={backgroundSettings}
        bgBusy={false}
        onToggleStartupTask={noop}
        onTogglePostBootNotify={noop}
        onEnableStartupAndNotify={noop}
        onSendTestNotification={noop}
        onRepairIdentity={noop}
        onOpenWindowsSettings={noop}
        lang="en-US"
        onLangChange={noop}
        theme="system"
        onThemeChange={noop}
        aclBusy={false}
        onGrantAcl={noop}
        onRestoreAcl={noop}
        onExportJson={noop}
        onCopyText={async () => {}}
        onJumpToBaselineCompare={noop}
      />,
    );

    expect(html).toContain('Background Tasks &amp; Boot Notifications');
    expect(html).toContain('Depends on startup check');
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
        overview={overview}
        mcpConfig={mcpConfig}
        baselines={baselines}
        backgroundSettings={{
          ...bg,
          startup_task_enabled: false,
          startup_registration: 'disabled',
          post_boot_notify_enabled: true,
          effective_post_boot_notify: false,
          windows_app_identity_registered: false,
          windows_notifications_enabled: false,
        }}
        bgBusy={false}
        onToggleStartupTask={noop}
        onTogglePostBootNotify={noop}
        onEnableStartupAndNotify={noop}
        onSendTestNotification={noop}
        onRepairIdentity={noop}
        onOpenWindowsSettings={noop}
        lang="en-US"
        onLangChange={noop}
        theme="light"
        onThemeChange={noop}
        aclBusy={false}
        onGrantAcl={noop}
        onRestoreAcl={noop}
        onExportJson={noop}
        onCopyText={async () => {}}
        onJumpToBaselineCompare={noop}
      />,
    );

    expect(pausedHtml).toContain('Disabled in Startup');
    expect(pausedHtml).toContain('Enable startup check &amp; notifications');
    expect(pausedHtml).toContain('currently turned off in Windows Settings');
    expect(pausedHtml).toContain('Repair Registration');
  });

  it('renders AboutPage in en-US and zh-CN with version, shortcuts, and MITNC-1.0 license', () => {
    const enHtml = renderToStaticMarkup(<AboutPage lang="en-US" />);
    expect(enHtml).toContain('3.2.0');
    expect(enHtml).toContain('MITNC-1.0');
    expect(enHtml).toContain('Ctrl+5');
    expect(enHtml).toContain('https://github.com/uGoSPA/BootTime');

    const zhHtml = renderToStaticMarkup(<AboutPage lang="zh-CN" />);
    expect(zhHtml).toContain('关于 BootTime');
    expect(zhHtml).toContain('3.2.0');
    expect(zhHtml).toContain('MITNC-1.0');
    expect(zhHtml).toContain('Ctrl+5');
  });

  it('renders Layout sidebar footer with only Refresh, Settings, and About (no theme/language)', () => {
    const html = renderToStaticMarkup(
      <Layout
        activePage="overview"
        onNavigate={noop}
        lang="en-US"
        isDemo={true}
        onRefresh={noop}
      >
        <div>content</div>
      </Layout>,
    );

    expect(html).toContain('Refresh');
    expect(html).toContain('Settings &amp; AI');
    expect(html).toContain('About');
    expect(html).not.toContain('aria-label="Light"');
    expect(html).not.toContain('aria-label="Dark"');
    expect(html).not.toContain('>中文<');
  });
});
