import { describe, expect, it } from 'vitest';
import {
  ACCENT_PRESET_ORDER,
  ACCENT_PRESETS,
  DEFAULT_ACCENT,
  normalizeHexColor,
  resolveAccentTokens,
  resolveEffectiveAccent,
} from '../utils/accent';
import type { SystemAppearance } from '../types/boottime';

const HEX_RE = /^#[0-9a-f]{6}$/;

describe('accent palette engine', () => {
  it('defines the exact 8 presets in order with blue as default', () => {
    expect(DEFAULT_ACCENT).toBe('blue');
    expect(ACCENT_PRESET_ORDER).toEqual([
      'red',
      'orange',
      'yellow',
      'green',
      'cyan',
      'blue',
      'purple',
      'magenta',
    ]);
    for (const id of ACCENT_PRESET_ORDER) {
      expect(ACCENT_PRESETS[id].swatchHex).toMatch(HEX_RE);
      expect(ACCENT_PRESETS[id].light.accent).toMatch(HEX_RE);
      expect(ACCENT_PRESETS[id].dark.accent).toMatch(HEX_RE);
      expect(ACCENT_PRESETS[id].light.chartPost).toMatch(HEX_RE);
      expect(ACCENT_PRESETS[id].dark.chartPost).toMatch(HEX_RE);
    }
  });

  it('matches existing Fluent blue defaults verbatim', () => {
    expect(ACCENT_PRESETS.blue.light.accent).toBe('#0067c0');
    expect(ACCENT_PRESETS.blue.light.chartPost).toBe('#0a8bbd');
    expect(ACCENT_PRESETS.blue.dark.accent).toBe('#4cc2ff');
    expect(ACCENT_PRESETS.blue.dark.chartPost).toBe('#46cff4');
  });

  it('falls back to blue when system sync is unsupported (Windows 10)', () => {
    expect(resolveEffectiveAccent('system', false)).toBe('blue');
    expect(resolveEffectiveAccent('system', true)).toBe('system');
    expect(resolveEffectiveAccent('purple', false)).toBe('purple');

    const win10: SystemAppearance = {
      supports_system_accent: false,
      windows_build: 19045,
      accent_hex: '#c30052',
      accent_light_hex: '#9c0042',
      accent_dark_hex: '#ff7ab8',
    };
    const tokens = resolveAccentTokens('system', false, win10);
    expect(tokens.accent).toBe('#0067c0');
  });

  it('derives readable tokens from Windows 11 system accent colors including extreme bright hues', () => {
    const win11Iris: SystemAppearance = {
      supports_system_accent: true,
      windows_build: 22631,
      accent_hex: '#6b69d6',
      accent_light_hex: '#5452b8',
      accent_dark_hex: '#9c9aff',
    };
    const light = resolveAccentTokens('system', false, win11Iris);
    const dark = resolveAccentTokens('system', true, win11Iris);
    expect(light.accent).toMatch(HEX_RE);
    expect(dark.accent).toMatch(HEX_RE);
    expect(light.accentSubtle).toMatch(/^rgba\(/);
    expect(dark.infoStroke).toMatch(/^rgba\(/);
    expect(light.chartPost).not.toBe(light.chartMain);
    expect(dark.chartPost).not.toBe(dark.chartMain);

    // Extreme bright yellow should clamp luminance and keep readable text contrast.
    const win11Bright: SystemAppearance = {
      supports_system_accent: true,
      windows_build: 26100,
      accent_hex: '#fff200',
      accent_light_hex: null,
      accent_dark_hex: null,
    };
    const brightDark = resolveAccentTokens('system', true, win11Bright);
    expect(brightDark.accent).toMatch(HEX_RE);
    expect(brightDark.onAccent).toMatch(HEX_RE);
    expect(brightDark.onAccent).not.toBe('#ffffff');
  });

  it('normalizes valid hex strings and rejects invalid inputs', () => {
    expect(normalizeHexColor(' #6B69D6 ')).toBe('#6b69d6');
    expect(normalizeHexColor('0067C0')).toBe('#0067c0');
    expect(normalizeHexColor('invalid')).toBeNull();
    expect(normalizeHexColor('#123')).toBeNull();
  });
});
