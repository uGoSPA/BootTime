import type { BootRecord, BootType } from '../types/boottime';

export const BOOT_TYPE_FILTER_ORDER: readonly BootType[] = [
  'cold',
  'fast_startup',
  'hibernate',
  'unknown',
];

export type TrendWindow = '7' | '12' | 'all';

/**
 * Returns the boot types displayed as filter chips. `cold`, `fast_startup`, and `hibernate`
 * are always visible; `unknown` appears only when present in `boots`.
 */
export function getAvailableBootTypes(boots: readonly BootRecord[]): BootType[] {
  const hasUnknown = boots.some((boot) => boot.boot_type === 'unknown');
  return hasUnknown
    ? [...BOOT_TYPE_FILTER_ORDER]
    : ['cold', 'fast_startup', 'hibernate'];
}

export function countBootsByType(boots: readonly BootRecord[]): Record<BootType, number> {
  const counts: Record<BootType, number> = {
    cold: 0,
    fast_startup: 0,
    hibernate: 0,
    unknown: 0,
  };
  for (const boot of boots) {
    counts[boot.boot_type] += 1;
  }
  return counts;
}

/**
 * Smart multi-select toggle (#24):
 * - Empty `active` array means `All`.
 * - From `All`, clicking one type solos it (1-click focus).
 * - Clicking a second type adds it (2-click multi-select).
 * - Clicking an already-selected type removes it; removing the last resets to `All`.
 * - Selecting every type in `available` normalizes back to `All` (`[]`).
 */
export function toggleBootTypeFilter(
  active: readonly BootType[],
  target: BootType,
  available: readonly BootType[],
): BootType[] {
  if (active.length === 0) {
    return [target];
  }

  let next: BootType[];
  if (active.includes(target)) {
    next = active.filter((item) => item !== target);
  } else {
    next = BOOT_TYPE_FILTER_ORDER.filter(
      (item) => item === target || active.includes(item),
    );
  }

  if (next.length === 0) {
    return [];
  }

  const allAvailableSelected = available.every((item) => next.includes(item));
  return allAvailableSelected ? [] : next;
}

/**
 * Filters by selected boot types FIRST, then slices to the requested trend window so selecting
 * e.g. `Cold Boot` + `Last 12` shows the 12 most recent cold boots.
 */
export function filterAndSliceTrendBoots(
  boots: readonly BootRecord[],
  activeTypes: readonly BootType[],
  window: TrendWindow,
): BootRecord[] {
  const desc = [...boots].sort(
    (a, b) => new Date(b.boot_start_utc).getTime() - new Date(a.boot_start_utc).getTime(),
  );
  const filtered =
    activeTypes.length > 0 ? desc.filter((boot) => activeTypes.includes(boot.boot_type)) : desc;

  if (window === '7') return filtered.slice(0, 7);
  if (window === '12') return filtered.slice(0, 12);
  return filtered;
}
