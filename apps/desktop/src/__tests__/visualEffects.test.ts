import { describe, expect, it } from 'vitest';
import type { SystemAppearance } from '../types/boottime';
import {
  resolveAlwaysShowScrollbars,
  resolveTransparencyEnabled,
} from '../utils/visualEffects';

const WIN11_BASE: SystemAppearance = {
  supports_system_accent: true,
  supports_mica: true,
  windows_build: 22631,
  accent_hex: '#0078d4',
  accent_light_hex: null,
  accent_dark_hex: null,
  transparency_enabled: true,
  always_show_scrollbars: false,
};

describe('visualEffects preference resolvers (#21)', () => {
  it('resolves transparency effects against explicit overrides and OS settings', () => {
    expect(resolveTransparencyEnabled('on', null)).toBe(true);
    expect(resolveTransparencyEnabled('off', WIN11_BASE)).toBe(false);
    expect(resolveTransparencyEnabled('system', null)).toBe(true);
    expect(resolveTransparencyEnabled('system', WIN11_BASE)).toBe(true);
    expect(
      resolveTransparencyEnabled('system', { ...WIN11_BASE, transparency_enabled: false }),
    ).toBe(false);
  });

  it('resolves always-show scrollbars against explicit overrides and OS settings', () => {
    expect(resolveAlwaysShowScrollbars('on', null)).toBe(true);
    expect(resolveAlwaysShowScrollbars('off', { ...WIN11_BASE, always_show_scrollbars: true })).toBe(
      false,
    );
    expect(resolveAlwaysShowScrollbars('system', null)).toBe(false);
    expect(resolveAlwaysShowScrollbars('system', WIN11_BASE)).toBe(false);
    expect(
      resolveAlwaysShowScrollbars('system', { ...WIN11_BASE, always_show_scrollbars: true }),
    ).toBe(true);
  });
});
