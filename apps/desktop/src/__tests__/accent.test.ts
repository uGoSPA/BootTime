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

function parseHexRgb(hex: string): [number, number, number] {
  return [
    parseInt(hex.slice(1, 3), 16),
    parseInt(hex.slice(3, 5), 16),
    parseInt(hex.slice(5, 7), 16),
  ];
}

/** Redmean perceptual RGB distance (~0..765). >= 95 ensures unmistakable stacked bar separation. */
function perceptualDistance(hexA: string, hexB: string): number {
  const [r1, g1, b1] = parseHexRgb(hexA);
  const [r2, g2, b2] = parseHexRgb(hexB);
  const rMean = (r1 + r2) / 2;
  const dr = r1 - r2;
  const dg = g1 - g2;
  const db = b1 - b2;
  return Math.sqrt(
    (2 + rMean / 256) * dr * dr + 4 * dg * dg + (2 + (255 - rMean) / 256) * db * db,
  );
}

function relativeLuminance(hex: string): number {
  const [r, g, b] = parseHexRgb(hex).map((c) => {
    const v = c / 255;
    return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrastRatio(hexA: string, hexB: string): number {
  const l1 = relativeLuminance(hexA);
  const l2 = relativeLuminance(hexB);
  return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
}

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

  it('matches Fluent blue accent defaults and uses distinct high-contrast PostBoot pairing (#17)', () => {
    expect(ACCENT_PRESETS.blue.light.accent).toBe('#0067c0');
    expect(ACCENT_PRESETS.blue.light.chartPost).toBe('#7b5cd6');
    expect(ACCENT_PRESETS.blue.dark.accent).toBe('#4cc2ff');
    expect(ACCENT_PRESETS.blue.dark.chartPost).toBe('#a98bff');
  });

  it('guarantees clear perceptual separation between MainPath and PostBoot across all 8 presets (#17)', () => {
    for (const id of ACCENT_PRESET_ORDER) {
      const light = ACCENT_PRESETS[id].light;
      const dark = ACCENT_PRESETS[id].dark;

      expect(perceptualDistance(light.chartMain, light.chartPost)).toBeGreaterThanOrEqual(110);
      expect(perceptualDistance(dark.chartMain, dark.chartPost)).toBeGreaterThanOrEqual(110);

      // PostBoot color must stay clearly readable on light (#ffffff) and dark (#2c2c2c) cards
      expect(contrastRatio(light.chartPost, '#ffffff')).toBeGreaterThanOrEqual(3.5);
      expect(contrastRatio(dark.chartPost, '#2c2c2c')).toBeGreaterThanOrEqual(4.5);
    }
  });

  it('derives distinct MainPath vs PostBoot colors across Windows 11 swatches and the full HSL spectrum (#17)', () => {
    const samples: Array<{ name: string; hex: string }> = [
      { name: 'slate-gray', hex: '#7a7574' },
      { name: 'pure-gray', hex: '#808080' },
      { name: 'metal-blue-gray', hex: '#68768a' },
      { name: 'mist-cyan-gray', hex: '#69797e' },
      { name: 'royal-blue', hex: '#224bc3' },
      { name: 'slate-blue', hex: '#8294c9' },
      { name: 'cyan', hex: '#0099a8' },
      { name: 'blue', hex: '#0078d4' },
      { name: 'green', hex: '#10893e' },
      { name: 'purple', hex: '#744da9' },
      { name: 'red', hex: '#d13438' },
      { name: 'yellow', hex: '#e5b000' },
    ];

    for (const sample of samples) {
      const appearance: SystemAppearance = {
        supports_system_accent: true,
        windows_build: 26100,
        accent_hex: sample.hex,
        accent_light_hex: null,
        accent_dark_hex: null,
      };
      for (const isDark of [false, true]) {
        const tokens = resolveAccentTokens('system', isDark, appearance);
        expect(
          perceptualDistance(tokens.chartMain, tokens.chartPost),
          `${sample.name} (${isDark ? 'dark' : 'light'})`,
        ).toBeGreaterThanOrEqual(110);
        expect(
          contrastRatio(tokens.chartPost, isDark ? '#2c2c2c' : '#ffffff'),
          `${sample.name} surface contrast (${isDark ? 'dark' : 'light'})`,
        ).toBeGreaterThanOrEqual(isDark ? 4.5 : 3.5);
        expect(tokens.chartPostSubtle).toMatch(/^rgba\(/);
        expect(tokens.chartPostStroke).toMatch(/^rgba\(/);
      }
    }

    // Exhaustive sweep across 60 hues x neutral/low/mid/high saturations in light & dark modes.
    const hslToHex = (h: number, s: number, l: number): string => {
      const c = (1 - Math.abs(2 * l - 1)) * s;
      const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
      const m = l - c / 2;
      let r = 0;
      let g = 0;
      let b = 0;
      if (h < 60) [r, g] = [c, x];
      else if (h < 120) [r, g] = [x, c];
      else if (h < 180) [g, b] = [c, x];
      else if (h < 240) [g, b] = [x, c];
      else if (h < 300) [r, b] = [x, c];
      else [r, b] = [c, x];
      const toHex = (v: number) => Math.round((v + m) * 255).toString(16).padStart(2, '0');
      return `#${toHex(r)}${toHex(g)}${toHex(b)}`;
    };

    for (let h = 0; h < 360; h += 6) {
      for (const s of [0, 0.05, 0.12, 0.4, 0.75]) {
        const hex = hslToHex(h, s, 0.5);
        const appearance: SystemAppearance = {
          supports_system_accent: true,
          windows_build: 26100,
          accent_hex: hex,
          accent_light_hex: null,
          accent_dark_hex: null,
        };
        for (const isDark of [false, true]) {
          const tokens = resolveAccentTokens('system', isDark, appearance);
          expect(
            perceptualDistance(tokens.chartMain, tokens.chartPost),
            `hsl(${h}, ${s}) ${isDark ? 'dark' : 'light'}`,
          ).toBeGreaterThanOrEqual(110);
          expect(
            contrastRatio(tokens.chartPost, isDark ? '#2c2c2c' : '#ffffff'),
            `hsl(${h}, ${s}) contrast ${isDark ? 'dark' : 'light'}`,
          ).toBeGreaterThanOrEqual(isDark ? 4.5 : 3.5);
        }
      }
    }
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
