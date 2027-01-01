import { setIconMotionEnabled } from './iconMotion';

export type MotionPreference = 'system' | 'on' | 'off';

const STORAGE_KEY = 'boottime.motion';

export function getInitialMotion(): MotionPreference {
  if (typeof window === 'undefined') return 'system';
  try {
    const saved = window.localStorage.getItem(STORAGE_KEY);
    if (saved === 'system' || saved === 'on' || saved === 'off') {
      return saved;
    }
  } catch {
    // ignore storage errors
  }
  return 'system';
}

export function resolveReducedMotion(pref: MotionPreference): boolean {
  if (pref === 'off') return true;
  if (pref === 'on') return false;
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
    return false;
  }
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

export function applyMotion(pref: MotionPreference, persist = true): void {
  const reduced = resolveReducedMotion(pref);
  setIconMotionEnabled(!reduced);

  if (typeof document !== 'undefined') {
    const root = document.documentElement;
    if (reduced) {
      root.setAttribute('data-motion', 'reduced');
    } else if (pref === 'on') {
      root.setAttribute('data-motion', 'active');
    } else {
      root.removeAttribute('data-motion');
    }
  }

  if (persist && typeof window !== 'undefined') {
    try {
      window.localStorage.setItem(STORAGE_KEY, pref);
    } catch {
      // ignore storage errors
    }
  }
}
