import { describe, expect, it } from 'vitest';
import type { BootRecord, BootType } from '../types/boottime';
import {
  countBootsByType,
  filterAndSliceTrendBoots,
  getAvailableBootTypes,
  toggleBootTypeFilter,
} from '../utils/bootTrendFilter';

function makeBoot(id: string, iso: string, type: BootType): BootRecord {
  return {
    boot_id: id,
    boot_start_utc: iso,
    recorded_at_utc: iso,
    start_known: true,
    boot_start_raw: iso,
    boot_type: type,
    is_degraded: false,
    firmware_ms: 3000,
    phases: {
      firmware_ms: 3000,
      kernel_init_ms: 1000,
      driver_init_ms: 1000,
      devices_init_ms: 1000,
      prefetch_init_ms: 500,
      smss_init_ms: 500,
      winlogon_init_ms: 1000,
      explorer_init_ms: 1000,
      shell_startup_ms: null,
      main_path_ms: 6000,
      post_boot_ms: 4000,
      total_ms: 10000,
      user_logon_wait_ms: 0,
    },
    startup_apps_count: 4,
  };
}

describe('bootTrendFilter (#24)', () => {
  it('supports All -> single -> multi-select -> remove-last-resets-to-All and all-selected normalization', () => {
    const available: BootType[] = ['cold', 'fast_startup', 'hibernate'];

    // From All, clicking one type solos it
    expect(toggleBootTypeFilter([], 'cold', available)).toEqual(['cold']);
    // Adding a second type keeps canonical order
    expect(toggleBootTypeFilter(['hibernate'], 'cold', available)).toEqual([
      'cold',
      'hibernate',
    ]);
    // Adding the last remaining type normalizes back to All ([])
    expect(toggleBootTypeFilter(['cold', 'hibernate'], 'fast_startup', available)).toEqual([]);
    // Removing one from two leaves the other
    expect(toggleBootTypeFilter(['cold', 'fast_startup'], 'cold', available)).toEqual([
      'fast_startup',
    ]);
    // Removing the last resets to All ([])
    expect(toggleBootTypeFilter(['fast_startup'], 'fast_startup', available)).toEqual([]);
  });

  it('includes unknown only when present and counts each boot type accurately', () => {
    const base = [
      makeBoot('1', '2026-12-01T00:00:00Z', 'cold'),
      makeBoot('2', '2026-12-02T00:00:00Z', 'cold'),
      makeBoot('3', '2026-12-03T00:00:00Z', 'hibernate'),
    ];
    expect(getAvailableBootTypes(base)).toEqual(['cold', 'fast_startup', 'hibernate']);
    expect(countBootsByType(base)).toEqual({
      cold: 2,
      fast_startup: 0,
      hibernate: 1,
      unknown: 0,
    });

    const withUnknown = [...base, makeBoot('4', '2026-12-04T00:00:00Z', 'unknown')];
    expect(getAvailableBootTypes(withUnknown)).toEqual([
      'cold',
      'fast_startup',
      'hibernate',
      'unknown',
    ]);
  });

  it('filters by boot type FIRST and then slices the requested trend window', () => {
    const boots: BootRecord[] = [];
    // 8 older cold boots + 7 newer fast_startup boots
    for (let i = 1; i <= 8; i++) {
      boots.push(makeBoot(`c-${i}`, `2026-12-0${i}T00:00:00Z`, 'cold'));
    }
    for (let i = 1; i <= 7; i++) {
      boots.push(makeBoot(`f-${i}`, `2026-12-${10 + i}T00:00:00Z`, 'fast_startup'));
    }

    // All + Last 7 => only the 7 newest fast_startup boots
    expect(filterAndSliceTrendBoots(boots, [], '7').map((b) => b.boot_id)).toEqual([
      'f-7',
      'f-6',
      'f-5',
      'f-4',
      'f-3',
      'f-2',
      'f-1',
    ]);
    // Cold + Last 7 => 7 most recent cold boots (not 0!)
    expect(filterAndSliceTrendBoots(boots, ['cold'], '7').map((b) => b.boot_id)).toEqual([
      'c-8',
      'c-7',
      'c-6',
      'c-5',
      'c-4',
      'c-3',
      'c-2',
    ]);
    // Cold + Hibernate + All => all 8 cold boots
    expect(filterAndSliceTrendBoots(boots, ['cold', 'hibernate'], 'all')).toHaveLength(8);
  });
});
