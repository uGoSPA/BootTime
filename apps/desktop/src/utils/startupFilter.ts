import type { StartupInventory } from '../types/boottime';

/**
 * Pure client-side view filter over a full (`include_advanced = true`) StartupInventory so
 * toggling "Show system & advanced autoruns" updates instantaneously without rescanning Windows.
 */
export function filterStartupInventory(
  full: StartupInventory | null,
  includeAdvanced: boolean,
): StartupInventory | null {
  if (!full) return null;
  if (includeAdvanced || !full.include_advanced) {
    return full;
  }

  const sources = full.sources
    .filter((source) => source.tier !== 'advanced')
    .map((source) => ({
      ...source,
      items: source.items.filter((item) => item.tier !== 'advanced'),
    }));

  const items = full.items.filter((item) => item.tier !== 'advanced');

  return {
    ...full,
    include_advanced: false,
    sources,
    items,
  };
}
