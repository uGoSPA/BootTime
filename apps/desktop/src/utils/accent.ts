import type { SystemAppearance } from '../types/boottime';

export type AccentPresetId =
  | 'red'
  | 'orange'
  | 'yellow'
  | 'green'
  | 'cyan'
  | 'blue'
  | 'purple'
  | 'magenta';

export type AccentPreference = AccentPresetId | 'system';

export const ACCENT_PRESET_ORDER: readonly AccentPresetId[] = [
  'red',
  'orange',
  'yellow',
  'green',
  'cyan',
  'blue',
  'purple',
  'magenta',
] as const;

export const DEFAULT_ACCENT: AccentPreference = 'blue';
const STORAGE_KEY = 'boottime.accent';

export type AccentLabelKey =
  | 'accentRed'
  | 'accentOrange'
  | 'accentYellow'
  | 'accentGreen'
  | 'accentCyan'
  | 'accentBlue'
  | 'accentPurple'
  | 'accentMagenta';

export interface AccentCssTokens {
  accent: string;
  accentHover: string;
  accentPress: string;
  accentSubtle: string;
  accentStroke: string;
  onAccent: string;
  info: string;
  infoBg: string;
  infoStroke: string;
  chartMain: string;
  chartMainHover: string;
  chartPost: string;
  chartPostHover: string;
}

export interface AccentPresetDefinition {
  id: AccentPresetId;
  labelKey: AccentLabelKey;
  swatchHex: string;
  light: AccentCssTokens;
  dark: AccentCssTokens;
}

interface Rgb {
  r: number;
  g: number;
  b: number;
}

interface Hsl {
  h: number;
  s: number;
  l: number;
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

export function normalizeHexColor(raw: string | null | undefined): string | null {
  if (!raw) return null;
  const trimmed = raw.trim();
  if (/^#[0-9a-fA-F]{6}$/.test(trimmed)) {
    return trimmed.toLowerCase();
  }
  if (/^[0-9a-fA-F]{6}$/.test(trimmed)) {
    return `#${trimmed.toLowerCase()}`;
  }
  return null;
}

function hexToRgb(hex: string): Rgb {
  const norm = normalizeHexColor(hex) ?? '#0067c0';
  return {
    r: parseInt(norm.slice(1, 3), 16),
    g: parseInt(norm.slice(3, 5), 16),
    b: parseInt(norm.slice(5, 7), 16),
  };
}

function rgbToHex({ r, g, b }: Rgb): string {
  const toHex = (n: number) => clamp(Math.round(n), 0, 255).toString(16).padStart(2, '0');
  return `#${toHex(r)}${toHex(g)}${toHex(b)}`;
}

function rgba(hex: string, alpha: number): string {
  const { r, g, b } = hexToRgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

function rgbToHsl({ r, g, b }: Rgb): Hsl {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const l = (max + min) / 2;

  if (max === min) {
    return { h: 0, s: 0, l };
  }

  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h = 0;
  if (max === rn) {
    h = ((gn - bn) / d + (gn < bn ? 6 : 0)) / 6;
  } else if (max === gn) {
    h = ((bn - rn) / d + 2) / 6;
  } else {
    h = ((rn - gn) / d + 4) / 6;
  }
  return { h: h * 360, s, l };
}

function hslToRgb({ h, s, l }: Hsl): Rgb {
  const hue = ((h % 360) + 360) % 360;
  if (s === 0) {
    const v = Math.round(clamp(l, 0, 1) * 255);
    return { r: v, g: v, b: v };
  }
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs(((hue / 60) % 2) - 1));
  const m = l - c / 2;
  let rn = 0;
  let gn = 0;
  let bn = 0;

  if (hue < 60) {
    rn = c;
    gn = x;
  } else if (hue < 120) {
    rn = x;
    gn = c;
  } else if (hue < 180) {
    gn = c;
    bn = x;
  } else if (hue < 240) {
    gn = x;
    bn = c;
  } else if (hue < 300) {
    rn = x;
    bn = c;
  } else {
    rn = c;
    bn = x;
  }

  return {
    r: Math.round((rn + m) * 255),
    g: Math.round((gn + m) * 255),
    b: Math.round((bn + m) * 255),
  };
}

function relativeLuminance(hex: string): number {
  const { r, g, b } = hexToRgb(hex);
  const linear = (channel: number) => {
    const v = channel / 255;
    return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
}

function contrastRatio(hexA: string, hexB: string): number {
  const l1 = relativeLuminance(hexA);
  const l2 = relativeLuminance(hexB);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

function pickAccessibleOnAccent(accentHex: string): string {
  const whiteContrast = contrastRatio(accentHex, '#ffffff');
  if (whiteContrast >= 4.2) return '#ffffff';
  const hsl = rgbToHsl(hexToRgb(accentHex));
  const darkInk = rgbToHex(hslToRgb({ h: hsl.h, s: clamp(hsl.s, 0.2, 0.8), l: 0.1 }));
  return contrastRatio(accentHex, darkInk) >= whiteContrast ? darkInk : '#ffffff';
}

function shiftHsl(hex: string, dh: number, dl: number, ds = 0): string {
  const hsl = rgbToHsl(hexToRgb(hex));
  return rgbToHex(
    hslToRgb({
      h: hsl.h + dh,
      s: clamp(hsl.s + ds, 0, 1),
      l: clamp(hsl.l + dl, 0.04, 0.96),
    }),
  );
}

function buildPresetTokens(
  accent: string,
  accentHover: string,
  accentPress: string,
  onAccent: string,
  chartMain: string,
  chartMainHover: string,
  chartPost: string,
  chartPostHover: string,
  isDark: boolean,
): AccentCssTokens {
  return {
    accent,
    accentHover,
    accentPress,
    accentSubtle: rgba(accent, isDark ? 0.13 : 0.085),
    accentStroke: rgba(accent, isDark ? 0.34 : 0.25),
    onAccent,
    info: accent,
    infoBg: rgba(accent, isDark ? 0.1 : 0.07),
    infoStroke: rgba(accent, isDark ? 0.24 : 0.2),
    chartMain,
    chartMainHover,
    chartPost,
    chartPostHover,
  };
}

export const ACCENT_PRESETS: Record<AccentPresetId, AccentPresetDefinition> = {
  red: {
    id: 'red',
    labelKey: 'accentRed',
    swatchHex: '#d13438',
    light: buildPresetTokens(
      '#c42b1c',
      '#a82417',
      '#8f1e13',
      '#ffffff',
      '#c42b1c',
      '#a82417',
      '#e36455',
      '#d15142',
      false,
    ),
    dark: buildPresetTokens(
      '#ff7870',
      '#ff918a',
      '#f0625a',
      '#330805',
      '#ff7870',
      '#ff918a',
      '#ff9f87',
      '#ffb4a1',
      true,
    ),
  },
  orange: {
    id: 'orange',
    labelKey: 'accentOrange',
    swatchHex: '#e76f1c',
    light: buildPresetTokens(
      '#c2520a',
      '#a64407',
      '#8c3805',
      '#ffffff',
      '#c8560d',
      '#ae4808',
      '#eb8b38',
      '#d67826',
      false,
    ),
    dark: buildPresetTokens(
      '#ff9d57',
      '#ffb075',
      '#ee8a42',
      '#331500',
      '#ff9d57',
      '#ffb075',
      '#ffbe73',
      '#ffce94',
      true,
    ),
  },
  yellow: {
    id: 'yellow',
    labelKey: 'accentYellow',
    swatchHex: '#e5b000',
    light: buildPresetTokens(
      '#996f00',
      '#805c00',
      '#694b00',
      '#ffffff',
      '#b88600',
      '#9c7100',
      '#e0b422',
      '#cc9f14',
      false,
    ),
    dark: buildPresetTokens(
      '#f5c842',
      '#ffd666',
      '#e0b42d',
      '#2b1f00',
      '#f5c842',
      '#ffd666',
      '#ffe07a',
      '#ffea9e',
      true,
    ),
  },
  green: {
    id: 'green',
    labelKey: 'accentGreen',
    swatchHex: '#10893e',
    light: buildPresetTokens(
      '#0f7b37',
      '#0c662d',
      '#095224',
      '#ffffff',
      '#0f7b37',
      '#0c662d',
      '#2ba66c',
      '#218e5b',
      false,
    ),
    dark: buildPresetTokens(
      '#4fd18b',
      '#6ade9f',
      '#39bc76',
      '#032613',
      '#4fd18b',
      '#6ade9f',
      '#70e0b2',
      '#8feac5',
      true,
    ),
  },
  cyan: {
    id: 'cyan',
    labelKey: 'accentCyan',
    swatchHex: '#0099a8',
    light: buildPresetTokens(
      '#007c89',
      '#006873',
      '#00545e',
      '#ffffff',
      '#007c89',
      '#006873',
      '#24aeb8',
      '#1996a0',
      false,
    ),
    dark: buildPresetTokens(
      '#3dd5e0',
      '#5ee0e9',
      '#28c1cc',
      '#002629',
      '#3dd5e0',
      '#5ee0e9',
      '#6ee3f2',
      '#91ecf7',
      true,
    ),
  },
  blue: {
    id: 'blue',
    labelKey: 'accentBlue',
    swatchHex: '#0078d4',
    light: buildPresetTokens(
      '#0067c0',
      '#005a9e',
      '#004c87',
      '#ffffff',
      '#0067c0',
      '#005a9e',
      '#0a8bbd',
      '#097aa6',
      false,
    ),
    dark: buildPresetTokens(
      '#4cc2ff',
      '#60cdff',
      '#3bb0ec',
      '#00213b',
      '#4cc2ff',
      '#6ad0ff',
      '#46cff4',
      '#70dbf7',
      true,
    ),
  },
  purple: {
    id: 'purple',
    labelKey: 'accentPurple',
    swatchHex: '#744da9',
    light: buildPresetTokens(
      '#6b47c6',
      '#5a39ad',
      '#4b2f94',
      '#ffffff',
      '#6b47c6',
      '#5a39ad',
      '#9671e8',
      '#835bd9',
      false,
    ),
    dark: buildPresetTokens(
      '#b194ff',
      '#c3acff',
      '#9b7bf2',
      '#1e0d42',
      '#b194ff',
      '#c3acff',
      '#caabff',
      '#dac4ff',
      true,
    ),
  },
  magenta: {
    id: 'magenta',
    labelKey: 'accentMagenta',
    swatchHex: '#c30052',
    light: buildPresetTokens(
      '#b81d66',
      '#9c1655',
      '#821146',
      '#ffffff',
      '#b81d66',
      '#9c1655',
      '#e35496',
      '#cf4082',
      false,
    ),
    dark: buildPresetTokens(
      '#ff7ab8',
      '#ff94c6',
      '#f062a5',
      '#38051c',
      '#ff7ab8',
      '#ff94c6',
      '#ffa1d4',
      '#ffb8e0',
      true,
    ),
  },
};

export function isAccentPresetId(value: string | null | undefined): value is AccentPresetId {
  return Boolean(value && (ACCENT_PRESET_ORDER as readonly string[]).includes(value));
}

export function getInitialAccent(): AccentPreference {
  if (typeof window === 'undefined') return DEFAULT_ACCENT;
  try {
    const saved = window.localStorage.getItem(STORAGE_KEY);
    if (saved === 'system' || isAccentPresetId(saved)) {
      return saved;
    }
  } catch {
    // ignore storage errors
  }
  return DEFAULT_ACCENT;
}

export function resolveEffectiveAccent(
  pref: AccentPreference,
  supportsSystemAccent: boolean,
): AccentPreference {
  if (pref === 'system') {
    return supportsSystemAccent ? 'system' : DEFAULT_ACCENT;
  }
  return isAccentPresetId(pref) ? pref : DEFAULT_ACCENT;
}

function deriveSystemTokens(
  systemAppearance: SystemAppearance,
  isDark: boolean,
): AccentCssTokens | null {
  const baseHex = normalizeHexColor(systemAppearance.accent_hex);
  const candidate = isDark
    ? normalizeHexColor(systemAppearance.accent_dark_hex) ?? baseHex
    : normalizeHexColor(systemAppearance.accent_light_hex) ?? baseHex;
  if (!candidate) return null;

  const hsl = rgbToHsl(hexToRgb(candidate));
  const clampedL = isDark ? clamp(hsl.l, 0.6, 0.8) : clamp(hsl.l, 0.24, 0.44);
  const clampedS = hsl.s < 0.08 ? hsl.s : clamp(hsl.s, 0.35, 0.9);
  const accent = rgbToHex(hslToRgb({ h: hsl.h, s: clampedS, l: clampedL }));
  const accentHover = shiftHsl(accent, 0, isDark ? 0.06 : -0.055);
  const accentPress = shiftHsl(accent, 0, isDark ? -0.055 : -0.105);
  const onAccent = pickAccessibleOnAccent(accent);

  const chartPost = shiftHsl(accent, 22, isDark ? 0.06 : 0.14);
  const chartPostHover = shiftHsl(chartPost, 0, isDark ? 0.06 : -0.06);

  return buildPresetTokens(
    accent,
    accentHover,
    accentPress,
    onAccent,
    accent,
    accentHover,
    chartPost,
    chartPostHover,
    isDark,
  );
}

export function resolveAccentTokens(
  pref: AccentPreference,
  isDark: boolean,
  systemAppearance: SystemAppearance | null,
): AccentCssTokens {
  const effective = resolveEffectiveAccent(pref, Boolean(systemAppearance?.supports_system_accent));
  if (effective === 'system' && systemAppearance) {
    const derived = deriveSystemTokens(systemAppearance, isDark);
    if (derived) return derived;
  }
  const presetId: AccentPresetId = effective === 'system' ? 'blue' : effective;
  return isDark ? ACCENT_PRESETS[presetId].dark : ACCENT_PRESETS[presetId].light;
}

export function applyAccent(
  pref: AccentPreference,
  isDark: boolean,
  systemAppearance: SystemAppearance | null,
  persist = true,
): void {
  if (typeof document !== 'undefined') {
    const tokens = resolveAccentTokens(pref, isDark, systemAppearance);
    const style = document.documentElement.style;
    style.setProperty('--win-accent', tokens.accent);
    style.setProperty('--win-accent-hover', tokens.accentHover);
    style.setProperty('--win-accent-press', tokens.accentPress);
    style.setProperty('--win-accent-subtle', tokens.accentSubtle);
    style.setProperty('--win-accent-stroke', tokens.accentStroke);
    style.setProperty('--win-on-accent', tokens.onAccent);
    style.setProperty('--win-info', tokens.info);
    style.setProperty('--win-info-bg', tokens.infoBg);
    style.setProperty('--win-info-stroke', tokens.infoStroke);
    style.setProperty('--win-chart-main', tokens.chartMain);
    style.setProperty('--win-chart-main-hover', tokens.chartMainHover);
    style.setProperty('--win-chart-post', tokens.chartPost);
    style.setProperty('--win-chart-post-hover', tokens.chartPostHover);
  }
  if (persist && typeof window !== 'undefined') {
    try {
      window.localStorage.setItem(STORAGE_KEY, pref);
    } catch {
      // ignore storage errors
    }
  }
}
