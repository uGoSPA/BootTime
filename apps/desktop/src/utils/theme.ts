export type ThemePreference = 'system' | 'light' | 'dark';

const STORAGE_KEY = 'boottime.theme';

export function getInitialTheme(): ThemePreference {
  if (typeof window === 'undefined') return 'system';
  try {
    const saved = window.localStorage.getItem(STORAGE_KEY);
    if (saved === 'light' || saved === 'dark' || saved === 'system') {
      return saved;
    }
  } catch {
    // ignore storage errors
  }
  return 'system';
}

export function resolveDarkMode(pref: ThemePreference): boolean {
  if (pref === 'dark') return true;
  if (pref === 'light') return false;
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
    return false;
  }
  return window.matchMedia('(prefers-color-scheme: dark)').matches;
}

export function applyTheme(pref: ThemePreference): void {
  if (typeof document === 'undefined') return;
  const isDark = resolveDarkMode(pref);
  document.documentElement.classList.toggle('dark', isDark);
  document.documentElement.style.colorScheme = isDark ? 'dark' : 'light';
  try {
    window.localStorage.setItem(STORAGE_KEY, pref);
  } catch {
    // ignore storage errors
  }
}
