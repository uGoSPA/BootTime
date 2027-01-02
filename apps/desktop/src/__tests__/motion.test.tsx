import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createMockClient } from '../api/mockClient';
import { Layout } from '../components/Layout';
import { PhaseDeltaChart } from '../components/charts/PhaseDeltaChart';
import { CollapsibleSection } from '../components/ui/CollapsibleSection';
import { SegmentedControl } from '../components/ui/SegmentedControl';
import { SettingsAiPage } from '../pages/SettingsAiPage';
import { StartupManagerPage } from '../pages/StartupManagerPage';
import {
  computeIconKeyframes,
  handleIconPointerOver,
  isIconMotionEnabled,
  motionDurationMs,
  playIconMotion,
  resolveIconMotion,
  setIconMotionEnabled,
} from '../utils/iconMotion';
import { applyMotion, getInitialMotion, resolveReducedMotion } from '../utils/motion';

const noop = () => {};

describe('Argus-style GUI motion system (#10)', () => {
  afterEach(() => {
    setIconMotionEnabled(true);
    vi.unstubAllGlobals();
  });

  it('resolves motion preference across system, on, and off modes and syncs DOM + icon engine', () => {
    const store = new Map<string, string>();
    const attrs = new Map<string, string>();
    let osReduced = false;

    vi.stubGlobal('window', {
      localStorage: {
        getItem: (key: string) => store.get(key) ?? null,
        setItem: (key: string, val: string) => {
          store.set(key, val);
        },
      },
      matchMedia: () => ({ matches: osReduced }),
    });
    vi.stubGlobal('document', {
      documentElement: {
        setAttribute: (k: string, v: string) => attrs.set(k, v),
        removeAttribute: (k: string) => attrs.delete(k),
        getAttribute: (k: string) => attrs.get(k) ?? null,
      },
    });

    expect(getInitialMotion()).toBe('system');
    expect(resolveReducedMotion('system')).toBe(false);
    expect(resolveReducedMotion('on')).toBe(false);
    expect(resolveReducedMotion('off')).toBe(true);

    applyMotion('off');
    expect(attrs.get('data-motion')).toBe('reduced');
    expect(isIconMotionEnabled()).toBe(false);
    expect(getInitialMotion()).toBe('off');

    // Explicit "on" overrides OS reduced-motion preference
    osReduced = true;
    expect(resolveReducedMotion('system')).toBe(true);
    expect(resolveReducedMotion('on')).toBe(false);
    applyMotion('on');
    expect(attrs.get('data-motion')).toBe('active');
    expect(isIconMotionEnabled()).toBe(true);

    // "system" follows OS reduced-motion flag
    applyMotion('system');
    expect(attrs.get('data-motion')).toBe('reduced');
    expect(isIconMotionEnabled()).toBe(false);

    osReduced = false;
    applyMotion('system', false);
    expect(attrs.has('data-motion')).toBe(false);
    expect(isIconMotionEnabled()).toBe(true);
  });

  it('maps semantic icons to Argus motions (including RTL mirroring) and settles cleanly at rest', () => {
    expect(resolveIconMotion('settings')).toEqual({ kind: 'spin', degrees: -60 });
    expect(resolveIconMotion('refresh')).toEqual({ kind: 'spin', degrees: -360 });
    expect(resolveIconMotion('download')).toEqual({ kind: 'nudge', x: 0, y: 2 });
    expect(resolveIconMotion('upload')).toEqual({ kind: 'nudge', x: 0, y: -2 });
    expect(resolveIconMotion('external', false)).toEqual({ kind: 'nudge', x: 1.5, y: -1.5 });
    expect(resolveIconMotion('external', true)).toEqual({ kind: 'nudge', x: -1.5, y: -1.5 });
    expect(resolveIconMotion('arrow-right', false)).toEqual({ kind: 'nudge', x: 2, y: 0 });
    expect(resolveIconMotion('arrow-right', true)).toEqual({ kind: 'nudge', x: -2, y: 0 });
    expect(resolveIconMotion('shield-off')).toEqual({ kind: 'swing', degrees: 12 });
    expect(resolveIconMotion('none')).toBeNull();
    expect(resolveIconMotion(null)).toEqual({ kind: 'pop' });

    for (const spec of [
      { kind: 'spin', degrees: -60 } as const,
      { kind: 'spin', degrees: -360 } as const,
      { kind: 'swing', degrees: 16 } as const,
      { kind: 'nudge', x: 2, y: 0 } as const,
      { kind: 'pop' } as const,
      { kind: 'enter' } as const,
    ]) {
      expect(motionDurationMs(spec)).toBeLessThanOrEqual(620);
      const frames = computeIconKeyframes(spec);
      expect(frames.length).toBeGreaterThanOrEqual(9);
      const last = frames[frames.length - 1];
      expect(last.offset).toBe(1);
      expect(last.transform).toBe('none');
    }

    // Plays Web Animation when enabled, skips when disabled or already spinning
    const animate = vi.fn(() => ({ cancel: vi.fn() }));
    const fakeSvg = {
      classList: { contains: (cls: string) => cls === 'animate-spin' ? false : false },
      getAttribute: (name: string) => (name === 'data-icon-motion' ? 'settings' : null),
      animate,
    } as unknown as Element;

    setIconMotionEnabled(true);
    playIconMotion(fakeSvg);
    expect(animate).toHaveBeenCalledTimes(1);

    setIconMotionEnabled(false);
    playIconMotion(fakeSvg);
    expect(animate).toHaveBeenCalledTimes(1);

    const spinningSvg = {
      classList: { contains: (cls: string) => cls === 'animate-spin' },
      getAttribute: () => 'refresh',
      animate,
    } as unknown as Element;
    setIconMotionEnabled(true);
    playIconMotion(spinningSvg);
    expect(animate).toHaveBeenCalledTimes(1);
  });

  it('renders SegmentedControl, CollapsibleSection, Layout, PhaseDeltaChart, and Settings motion UI', async () => {
    const segHtml = renderToStaticMarkup(
      <SegmentedControl
        ariaLabel="Mode"
        value="compare"
        onChange={noop}
        options={[
          { value: 'single', label: 'Single' },
          { value: 'compare', label: 'Compare' },
        ]}
      />,
    );
    expect(segHtml).toContain('role="radiogroup"');
    expect(segHtml).toContain('role="radio"');
    expect(segHtml).toContain('aria-checked="true"');
    expect(segHtml).toContain('win-segmented-option');

    expect(
      renderToStaticMarkup(
        <CollapsibleSection open={false}>
          <span>Hidden child</span>
        </CollapsibleSection>,
      ),
    ).toBe('');

    const openCollapse = renderToStaticMarkup(
      <CollapsibleSection open={true}>
        <span>Visible child</span>
      </CollapsibleSection>,
    );
    expect(openCollapse).toContain('win-collapse is-open');
    expect(openCollapse).toContain('Visible child');

    const layoutHtml = renderToStaticMarkup(
      <Layout activePage="settings" onNavigate={noop} lang="en-US" isDemo={false} onRefresh={noop}>
        <div>Body</div>
      </Layout>,
    );
    expect(layoutHtml).toContain('win-nav-indicator-fallback');
    expect(layoutHtml).toContain('data-icon-motion="settings"');
    expect(layoutHtml).toContain('data-icon-motion="refresh"');
    expect(layoutHtml).toContain('win-motion-page');

    const deltaHtml = renderToStaticMarkup(
      <PhaseDeltaChart
        lang="en-US"
        deltas={[
          {
            phase: 'total_ms',
            before_ms: 20_000,
            after_ms: 16_000,
            delta_ms: -4_000,
            delta_pct: -20,
          },
        ]}
      />,
    );
    expect(deltaHtml).toContain('win-chart-bar');

    const client = createMockClient();
    const [overview, mcpConfig, baselines, bg] = await Promise.all([
      client.getBootOverview(),
      client.getMcpConfig(),
      client.listChangeHistory(),
      client.getBackgroundSettings(),
    ]);

    const settingsZh = renderToStaticMarkup(
      <SettingsAiPage
        overview={overview}
        mcpConfig={mcpConfig}
        baselines={baselines}
        background={{
          settings: bg,
          busy: false,
          onToggleStartupTask: noop,
          onTogglePostBootNotify: noop,
          onSendTestNotification: noop,
          onRepairIdentity: noop,
          onOpenWindowsSettings: noop,
        }}
        appearance={{
          lang: 'zh-CN',
          onLangChange: noop,
          theme: 'system',
          onThemeChange: noop,
          motion: 'on',
          onMotionChange: noop,
        }}
        acl={{ busy: false, onGrant: noop, onRestore: noop }}
        storage={{ onExportJson: noop }}
        onCopyText={async () => {}}
        onJumpToBaselineCompare={noop}
      />,
    );
    expect(settingsZh).toContain('界面动画');
    expect(settingsZh).toContain('win-switch');
    expect(settingsZh).toContain('win-collapse is-open');
  });

  it('triggers hover icon micro-motion on [data-icon-host] buttons (#30) and renders Startup Manager transitions (#31)', async () => {
    const animate = vi.fn(() => ({ cancel: vi.fn() }));
    const shieldSvg = {
      classList: { contains: () => false },
      getAttribute: (name: string) => (name === 'data-icon-motion' ? 'shield-off' : null),
      animate,
    };

    class FakeNode {
      contains(_other: unknown) {
        return false;
      }
    }
    class FakeElement extends FakeNode {
      closest(selector: string) {
        return selector.includes('[data-icon-host]') ? this : null;
      }
      querySelector(selector: string) {
        return selector.includes('data-icon-motion') ? shieldSvg : null;
      }
    }
    vi.stubGlobal('Node', FakeNode);
    vi.stubGlobal('Element', FakeElement);

    const hostBtn = new FakeElement();
    handleIconPointerOver({
      target: hostBtn as unknown as EventTarget,
      relatedTarget: null,
    });
    expect(animate).toHaveBeenCalledTimes(1);

    const client = createMockClient();
    const inv = await client.listStartupItems({ includeAdvanced: true });
    const html = renderToStaticMarkup(
      <StartupManagerPage
        inventory={inv}
        scanning={true}
        includeAdvanced={true}
        onIncludeAdvancedChange={noop}
        togglingItemId={null}
        onToggleItem={noop}
        lang="en-US"
      />,
    );
    expect(html).toContain('data-startup-advanced-switch="true"');
    expect(html).toContain('data-startup-scanning-pill="true"');
    expect(html).toContain('win-motion-tooltip');
    expect(html).toContain('win-chip-enter');
    expect(html).toContain('win-list-transition');
    expect(html).toContain('win-row-enter');
    expect(html).toContain('opacity-65');
    expect(html).toContain('data-icon-host="true"');
  });
});
