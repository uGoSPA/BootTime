import { describe, expect, it } from 'vitest';
import type { BootRecord, SlowdownItem } from '../types/boottime';
import { describeBootDegradation } from '../utils/degradation';

function makeBoot(overrides: Partial<BootRecord> = {}): BootRecord {
  return {
    boot_id: 'boot-test-19',
    boot_start_utc: '2026-12-24T00:47:32.713Z',
    recorded_at_utc: '2026-12-24T00:50:19.000Z',
    start_known: true,
    boot_start_raw: '2026-12-24T00:47:32.7138439Z',
    boot_type: 'cold',
    is_degraded: true,
    degradation: {
      delta_ms: 20_051,
      is_step: true,
      is_gradual: false,
      root_cause_identified: true,
    },
    firmware_ms: 15_200,
    phases: {
      firmware_ms: 15_200,
      kernel_init_ms: 2_600,
      driver_init_ms: 4_100,
      devices_init_ms: 2_100,
      prefetch_init_ms: 400,
      smss_init_ms: 5_100,
      winlogon_init_ms: 11_200,
      explorer_init_ms: 3_000,
      shell_startup_ms: 1_500,
      hiber_read_ms: null,
      main_path_ms: 29_987,
      post_boot_ms: 42_800,
      total_ms: 72_787,
      user_logon_wait_ms: 0,
    },
    startup_apps_count: 8,
    ...overrides,
  };
}

const SAMPLE_SLOWDOWNS: SlowdownItem[] = [
  {
    boot_start_raw: '2026-12-24T00:47:32.7138439Z',
    event_id: 101,
    kind: 'app',
    name: 'wallpaper64.exe',
    friendly_name: 'Wallpaper Engine',
    display_name: 'Wallpaper Engine',
    total_ms: 2_100,
    degradation_ms: 1_038,
    placement: 'unknown',
  },
  {
    boot_start_raw: '2026-12-24T00:47:32.7138439Z',
    event_id: 101,
    kind: 'app',
    name: 'StartMenuExperienceHost.exe',
    friendly_name: 'Windows Start Experience Host',
    display_name: 'Windows Start Experience Host',
    total_ms: 980,
    degradation_ms: 517,
    placement: 'unknown',
  },
  {
    boot_start_raw: '2026-12-24T00:47:32.7138439Z',
    event_id: 103,
    kind: 'service',
    name: 'WSearch',
    friendly_name: 'Windows Search',
    display_name: 'Windows Search',
    total_ms: 400,
    degradation_ms: 120,
    placement: 'before_desktop',
  },
];

describe('describeBootDegradation (#19)', () => {
  it('returns null when boot is not degraded', () => {
    expect(describeBootDegradation(makeBoot({ is_degraded: false }), 'en-US')).toBeNull();
    expect(describeBootDegradation(makeBoot({ is_degraded: false }), 'zh-CN')).toBeNull();
  });

  it('formats step degradation with rolling-baseline delta and top companion slowdowns in EN and ZH', () => {
    const boot = makeBoot();
    const en = describeBootDegradation(boot, 'en-US', SAMPLE_SLOWDOWNS)!;
    expect(en.kindLabel).toBe('Step increase');
    expect(en.deltaLabel).toBe('+20.1 s vs baseline');
    expect(en.rootCauseLabel).toBe('Root cause flagged');
    expect(en.tooltipReason).toContain('+20.1 s');
    expect(en.tooltipReason).toContain('rolling baseline');
    expect(en.slowdownNote).toContain('Wallpaper Engine (+1.04 s)');
    expect(en.slowdownNote).toContain('Windows Start Experience Host (+517 ms)');
    // Limits to top 2 slowdowns
    expect(en.slowdownNote).not.toContain('Windows Search');

    const zh = describeBootDegradation(boot, 'zh-CN', SAMPLE_SLOWDOWNS)!;
    expect(zh.kindLabel).toBe('突发变慢');
    expect(zh.deltaLabel).toBe('较基线 +20.1 秒');
    expect(zh.rootCauseLabel).toBe('系统已识别根因');
    expect(zh.tooltipReason).toContain('滚动基线');
    expect(zh.tooltipReason).toContain('+20.1 秒');
    expect(zh.slowdownNote).toContain('Wallpaper Engine (+1.04 s)、Windows Start Experience Host (+517 ms)');
  });

  it('handles gradual, step+gradual, delta-only, flag-only, and legacy null degradation records cleanly', () => {
    const gradual = describeBootDegradation(
      makeBoot({
        degradation: { delta_ms: 8_400, is_step: false, is_gradual: true, root_cause_identified: false },
      }),
      'en-US',
    )!;
    expect(gradual.kindLabel).toBe('Gradual slowdown');
    expect(gradual.deltaLabel).toBe('+8.4 s vs baseline');
    expect(gradual.rootCauseLabel).toBeNull();
    expect(gradual.tooltipReason).toContain('gradual +8.4 s');

    const bothWithDelta = describeBootDegradation(
      makeBoot({
        degradation: { delta_ms: 12_300, is_step: true, is_gradual: true, root_cause_identified: true },
      }),
      'zh-CN',
    )!;
    expect(bothWithDelta.kindLabel).toBe('突发 + 渐进变慢');
    expect(bothWithDelta.tooltipReason).toContain('突发且渐进变慢 +12.3 秒');

    const bothNoDelta = describeBootDegradation(
      makeBoot({
        degradation: { delta_ms: 0, is_step: true, is_gradual: true, root_cause_identified: false },
      }),
      'en-US',
    )!;
    expect(bothNoDelta.deltaLabel).toBeNull();
    expect(bothNoDelta.tooltipReason).toContain('sudden & gradual');

    const deltaOnly = describeBootDegradation(
      makeBoot({
        degradation: { delta_ms: 5_200, is_step: false, is_gradual: false, root_cause_identified: false },
      }),
      'en-US',
    )!;
    expect(deltaOnly.kindLabel).toBeNull();
    expect(deltaOnly.deltaLabel).toBe('+5.2 s vs baseline');
    expect(deltaOnly.tooltipReason).toContain('+5.2 s slower');

    const legacy = describeBootDegradation(makeBoot({ degradation: null }), 'zh-CN', [])!;
    expect(legacy.kindLabel).toBeNull();
    expect(legacy.deltaLabel).toBeNull();
    expect(legacy.rootCauseLabel).toBeNull();
    expect(legacy.tooltipReason).toContain('滚动基线');
    expect(legacy.slowdownNote).toContain('Event 101–110');

    // Non-finite delta_ms and root_cause_identified with empty slowdowns do not contradict each other
    const nanDelta = describeBootDegradation(
      makeBoot({
        degradation: {
          delta_ms: Number.NaN,
          is_step: true,
          is_gradual: false,
          root_cause_identified: true,
        },
      }),
      'zh-CN',
      [],
    )!;
    expect(nanDelta.deltaLabel).toBeNull();
    expect(nanDelta.rootCauseLabel).toBe('系统已识别根因');
    expect(nanDelta.slowdownNote).toContain('Event 101–110');
  });
});
