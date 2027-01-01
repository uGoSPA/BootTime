import { describe, expect, it } from 'vitest';
import { computeTrendAxisTicks } from '../utils/chartTicks';

function makeBoots(timestamps: string[]) {
  return timestamps.map((boot_start_utc) => ({ boot_start_utc }));
}

function generateSeries(count: number, startIso: string, stepHours: number) {
  const startMs = new Date(startIso).getTime();
  return makeBoots(
    Array.from({ length: count }, (_, idx) =>
      new Date(startMs + idx * stepHours * 3_600_000).toISOString(),
    ),
  );
}

function assertMinSpacing(ticks: Array<{ x: number }>, minGapPx: number) {
  for (let i = 1; i < ticks.length; i++) {
    expect(ticks[i].x - ticks[i - 1].x).toBeGreaterThanOrEqual(minGapPx);
  }
}

describe('computeTrendAxisTicks (#13)', () => {
  const plotW = 688;
  const padLeft = 48;

  it('keeps per-boot MM/DD ticks when bar count fits comfortably (7 and 12 boots)', () => {
    const boots12 = generateSeries(12, '2026-12-01T12:00:00Z', 24);
    const plan = computeTrendAxisTicks(boots12, plotW, padLeft);

    expect(plan.unit).toBe('boot');
    expect(plan.ticks).toHaveLength(12);
    expect(plan.ticks[0].label).toMatch(/^\d{2}\/\d{2}$/);
    expect(plan.ticks[0].anchor).toBe('middle');
  });

  it('switches to thinned daily ticks with guaranteed spacing for 50 boots over 18 days', () => {
    const boots = generateSeries(50, '2026-12-01T08:00:00Z', 8.5);
    const plan = computeTrendAxisTicks(boots, plotW, padLeft);

    expect(plan.unit).toBe('day');
    expect(plan.ticks.length).toBeGreaterThanOrEqual(2);
    expect(plan.ticks.length).toBeLessThan(20);
    assertMinSpacing(plan.ticks, 46);
    for (const tick of plan.ticks) {
      expect(tick.label).toMatch(/^\d{2}\/\d{2}$/);
    }
  });

  it('switches to weekly ticks when All spans ~45 days with dense records', () => {
    const boots = generateSeries(60, '2026-11-01T12:00:00Z', 18);
    const plan = computeTrendAxisTicks(boots, plotW, padLeft);

    expect(plan.unit).toBe('week');
    expect(plan.ticks.length).toBeGreaterThanOrEqual(4);
    expect(plan.ticks.length).toBeLessThanOrEqual(10);
    assertMinSpacing(plan.ticks, 48);
  });

  it('switches to monthly YYYY/MM ticks when All spans several months', () => {
    const boots = generateSeries(90, '2026-07-05T12:00:00Z', 42);
    const plan = computeTrendAxisTicks(boots, plotW, padLeft);

    expect(plan.unit).toBe('month');
    expect(plan.ticks.length).toBeGreaterThanOrEqual(4);
    expect(plan.ticks.length).toBeLessThanOrEqual(10);
    assertMinSpacing(plan.ticks, 58);
    for (const tick of plan.ticks) {
      expect(tick.label).toMatch(/^\d{4}\/\d{2}$/);
    }
  });

  it('switches to yearly YYYY ticks when All spans multiple years', () => {
    const boots = generateSeries(120, '2024-02-01T12:00:00Z', 180);
    const plan = computeTrendAxisTicks(boots, plotW, padLeft);

    expect(plan.unit).toBe('year');
    expect(plan.ticks.length).toBeGreaterThanOrEqual(2);
    assertMinSpacing(plan.ticks, 48);
    for (const tick of plan.ticks) {
      expect(tick.label).toMatch(/^\d{4}$/);
    }
  });

  it('falls back to non-overlapping time ticks when many boots happen on the same day', () => {
    const boots = generateSeries(30, '2026-12-31T08:00:00Z', 0.4);
    const plan = computeTrendAxisTicks(boots, plotW, padLeft);

    expect(plan.unit).toBe('time');
    expect(plan.ticks.length).toBeGreaterThanOrEqual(2);
    expect(plan.ticks.length).toBeLessThanOrEqual(15);
    assertMinSpacing(plan.ticks, 48);
  });

  it('returns empty plan for empty input', () => {
    expect(computeTrendAxisTicks([], plotW, padLeft)).toEqual({ unit: 'boot', ticks: [] });
  });
});
