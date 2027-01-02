import type { SystemAppearance } from '../types/boottime';

export type VisualEffectPreference = 'system' | 'on' | 'off';

const TRANSPARENCY_STORAGE_KEY = 'boottime.transparency';
const SCROLLBARS_STORAGE_KEY = 'boottime.scrollbars';

function readStoredPreference(key: string): VisualEffectPreference {
  if (typeof window === 'undefined') return 'system';
  try {
    const saved = window.localStorage.getItem(key);
    if (saved === 'system' || saved === 'on' || saved === 'off') {
      return saved;
    }
  } catch {
    // ignore storage errors
  }
  return 'system';
}

function writeStoredPreference(key: string, pref: VisualEffectPreference): void {
  if (typeof window === 'undefined') return;
  try {
    window.localStorage.setItem(key, pref);
  } catch {
    // ignore storage errors
  }
}

export function getInitialTransparency(): VisualEffectPreference {
  return readStoredPreference(TRANSPARENCY_STORAGE_KEY);
}

export function getInitialScrollbars(): VisualEffectPreference {
  return readStoredPreference(SCROLLBARS_STORAGE_KEY);
}

export function resolveTransparencyEnabled(
  pref: VisualEffectPreference,
  systemAppearance: SystemAppearance | null,
): boolean {
  if (pref === 'on') return true;
  if (pref === 'off') return false;
  if (systemAppearance?.transparency_enabled === false) return false;
  return true;
}

export function resolveAlwaysShowScrollbars(
  pref: VisualEffectPreference,
  systemAppearance: SystemAppearance | null,
): boolean {
  if (pref === 'on') return true;
  if (pref === 'off') return false;
  if (systemAppearance?.always_show_scrollbars === true) return true;
  return false;
}

export function applyTransparency(
  pref: VisualEffectPreference,
  systemAppearance: SystemAppearance | null,
  micaApplied: boolean,
  persist = true,
): boolean {
  const enabled = resolveTransparencyEnabled(pref, systemAppearance);
  if (typeof document !== 'undefined') {
    const root = document.documentElement;
    root.setAttribute('data-transparency', enabled ? 'on' : 'off');
    root.setAttribute('data-mica', enabled && micaApplied ? 'true' : 'false');
  }
  if (persist) {
    writeStoredPreference(TRANSPARENCY_STORAGE_KEY, pref);
  }
  return enabled;
}

export const SCROLLBAR_EDGE_HOT_ZONE_PX = 18;

export function isPointerNearScrollbarEdge(
  clientX: number,
  clientY: number,
  rect: { left: number; right: number; top: number; bottom: number },
  isRtl = false,
  hotZonePx = SCROLLBAR_EDGE_HOT_ZONE_PX,
): boolean {
  if (clientY < rect.top || clientY > rect.bottom) return false;
  if (isRtl) {
    return clientX >= rect.left - 2 && clientX <= rect.left + hotZonePx;
  }
  return clientX >= rect.right - hotZonePx && clientX <= rect.right + 2;
}

export function applyScrollbars(
  pref: VisualEffectPreference,
  systemAppearance: SystemAppearance | null,
  persist = true,
): boolean {
  const always = resolveAlwaysShowScrollbars(pref, systemAppearance);
  if (typeof document !== 'undefined') {
    document.documentElement.setAttribute('data-scrollbars', always ? 'always' : 'auto');
  }
  if (persist) {
    writeStoredPreference(SCROLLBARS_STORAGE_KEY, pref);
  }
  return always;
}
