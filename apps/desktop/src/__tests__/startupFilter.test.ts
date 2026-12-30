import { describe, expect, it } from 'vitest';
import { createMockClient } from '../api/mockClient';
import { filterStartupInventory } from '../utils/startupFilter';

describe('filterStartupInventory', () => {
  it('returns null when inventory is null', () => {
    expect(filterStartupInventory(null, false)).toBeNull();
    expect(filterStartupInventory(null, true)).toBeNull();
  });

  it('filters out advanced sources and items instantaneously when includeAdvanced is false', async () => {
    const client = createMockClient();
    const full = await client.listStartupItems({ includeAdvanced: true });
    const defaultFromApi = await client.listStartupItems({ includeAdvanced: false });

    const filteredDefault = filterStartupInventory(full, false);
    expect(filteredDefault).not.toBeNull();
    expect(filteredDefault!.include_advanced).toBe(false);
    expect(filteredDefault!.sources.every((s) => s.tier !== 'advanced')).toBe(true);
    expect(filteredDefault!.items.every((i) => i.tier !== 'advanced')).toBe(true);
    expect(filteredDefault!.items.map((i) => i.id)).toEqual(
      defaultFromApi.items.map((i) => i.id),
    );
    expect(filteredDefault!.sources.map((s) => s.source_id)).toEqual(
      defaultFromApi.sources.map((s) => s.source_id),
    );

    const passthrough = filterStartupInventory(full, true);
    expect(passthrough).toBe(full);
    expect(passthrough!.items.some((i) => i.tier === 'advanced')).toBe(true);
  });
});
