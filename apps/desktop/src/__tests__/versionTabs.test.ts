import { describe, expect, it } from 'vitest';
import {
  computeVisibleVersionTabs,
  estimateVisibleVersionTabCount,
} from '../utils/versionTabs';

const SAMPLE_VERSIONS = [
  '3.9.0',
  '3.8.0',
  '3.7.2',
  '3.7.1',
  '3.7.0',
  '3.6.3',
  '3.6.2',
  '3.6.1',
  '3.6.0',
  '3.5.0',
  '3.0.0',
].map((version) => ({ version, date: '2027-01-01' }));

describe('versionTabs single-row folding (#23)', () => {
  it('returns all versions inline when they fit within maxVisibleCount', () => {
    const res = computeVisibleVersionTabs({
      builtInVersions: SAMPLE_VERSIONS.slice(0, 4),
      currentVersion: '3.9.0',
      selectedTab: '3.9.0',
      maxVisibleCount: 6,
    });
    expect(res.visibleTabs.map((t) => t.version)).toEqual(['3.9.0', '3.8.0', '3.7.2', '3.7.1']);
    expect(res.overflowTabs).toHaveLength(0);
    expect(res.selectedOverflowTab).toBeNull();
  });

  it('folds older versions into overflow while keeping the current latest version visible', () => {
    const res = computeVisibleVersionTabs({
      incomingVersion: '3.10.0',
      builtInVersions: SAMPLE_VERSIONS,
      currentVersion: '3.9.0',
      selectedTab: '3.6.0',
      maxVisibleCount: 5,
    });
    expect(res.visibleTabs.map((t) => t.id)).toEqual([
      'incoming:3.10.0',
      '3.9.0',
      '3.8.0',
      '3.7.2',
      '3.7.1',
    ]);
    expect(res.overflowTabs.map((t) => t.version)).toContain('3.6.0');
    expect(res.selectedOverflowTab?.version).toBe('3.6.0');
  });

  it('pins an outdated current version to the tail of row 1 when it would otherwise overflow', () => {
    const res = computeVisibleVersionTabs({
      incomingVersion: '3.10.0',
      builtInVersions: SAMPLE_VERSIONS,
      currentVersion: '3.0.0',
      selectedTab: '3.0.0',
      maxVisibleCount: 5,
    });
    expect(res.visibleTabs).toHaveLength(5);
    expect(res.visibleTabs[0].id).toBe('incoming:3.10.0');
    expect(res.visibleTabs[4].version).toBe('3.0.0');
    expect(res.visibleTabs[4].isCurrent).toBe(true);
    // The displaced version (3.7.1) moves cleanly into overflow instead of disappearing
    expect(res.overflowTabs.map((t) => t.version)).toContain('3.7.1');
    expect(res.overflowTabs.map((t) => t.version)).not.toContain('3.0.0');
  });

  it('estimates sensible visible slot counts for narrow and wide layouts', () => {
    expect(estimateVisibleVersionTabCount(360, false)).toBeGreaterThanOrEqual(2);
    expect(estimateVisibleVersionTabCount(980, false)).toBeGreaterThan(
      estimateVisibleVersionTabCount(480, false),
    );
  });
});
