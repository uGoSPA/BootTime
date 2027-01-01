import { describe, expect, it } from 'vitest';
import {
  computeFloatingTooltipPosition,
  computeStackedBarGeometry,
  resolveHoveredBootIndex,
  type TrendPlotLayout,
} from '../utils/chartTooltip';

const LAYOUT: TrendPlotLayout = {
  padLeft: 48,
  padTop: 34,
  plotW: 688,
  plotH: 186,
  dotBandH: 22,
};

describe('BootTrendChart full-column hover hit-testing (#16)', () => {
  it('covers the entire vertical column including empty space above short bars with zero horizontal gaps', () => {
    const count = 12;
    const slotW = LAYOUT.plotW / count;

    // Sweeping near the very top of the plot (above a tiny bar next to a tall outlier)
    // should continuously hit every column 0..11 without ever dropping to null.
    for (let i = 0; i < count; i++) {
      const startX = LAYOUT.padLeft + i * slotW + 0.01;
      const midX = LAYOUT.padLeft + i * slotW + slotW / 2;
      const endX = LAYOUT.padLeft + (i + 1) * slotW - 0.01;

      expect(resolveHoveredBootIndex(startX, LAYOUT.padTop + 2, LAYOUT, count)).toBe(i);
      expect(resolveHoveredBootIndex(midX, LAYOUT.padTop + 10, LAYOUT, count)).toBe(i);
      expect(resolveHoveredBootIndex(endX, LAYOUT.padTop + LAYOUT.plotH - 1, LAYOUT, count)).toBe(i);
      // Boot-type dot band below 0s line is also hoverable
      expect(resolveHoveredBootIndex(midX, LAYOUT.padTop + LAYOUT.plotH + 14, LAYOUT, count)).toBe(
        i,
      );
    }

    // Exact right boundary clamps to last boot cleanly
    expect(resolveHoveredBootIndex(LAYOUT.padLeft + LAYOUT.plotW, LAYOUT.padTop + 50, LAYOUT, count)).toBe(
      count - 1,
    );
  });

  it('returns null outside the plot bounds or for degenerate inputs', () => {
    expect(resolveHoveredBootIndex(LAYOUT.padLeft - 1, LAYOUT.padTop + 50, LAYOUT, 10)).toBeNull();
    expect(
      resolveHoveredBootIndex(LAYOUT.padLeft + LAYOUT.plotW + 1, LAYOUT.padTop + 50, LAYOUT, 10),
    ).toBeNull();
    expect(resolveHoveredBootIndex(LAYOUT.padLeft + 100, LAYOUT.padTop - 1, LAYOUT, 10)).toBeNull();
    expect(
      resolveHoveredBootIndex(
        LAYOUT.padLeft + 100,
        LAYOUT.padTop + LAYOUT.plotH + 23,
        LAYOUT,
        10,
      ),
    ).toBeNull();

    expect(resolveHoveredBootIndex(100, 100, LAYOUT, 0)).toBeNull();
    expect(resolveHoveredBootIndex(Number.NaN, 100, LAYOUT, 5)).toBeNull();
    expect(resolveHoveredBootIndex(100, Number.POSITIVE_INFINITY, LAYOUT, 5)).toBeNull();
    expect(resolveHoveredBootIndex(100, 100, { ...LAYOUT, plotW: 0 }, 5)).toBeNull();
  });

  it('handles single-boot and dense 120-boot histories accurately', () => {
    expect(resolveHoveredBootIndex(LAYOUT.padLeft + 1, LAYOUT.padTop + 5, LAYOUT, 1)).toBe(0);
    expect(resolveHoveredBootIndex(LAYOUT.padLeft + LAYOUT.plotW - 1, LAYOUT.padTop + 5, LAYOUT, 1)).toBe(0);

    const denseCount = 120;
    const seen = new Set<number>();
    for (let px = 0; px <= LAYOUT.plotW; px += 2) {
      const idx = resolveHoveredBootIndex(LAYOUT.padLeft + px, LAYOUT.padTop + 20, LAYOUT, denseCount);
      expect(idx).not.toBeNull();
      seen.add(idx!);
    }
    expect(seen.size).toBe(denseCount);
  });

  it('covers degraded indicator dots above full-height bars when topBandH is configured', () => {
    const withTopBand: TrendPlotLayout = { ...LAYOUT, topBandH: 10 };
    const midX = LAYOUT.padLeft + LAYOUT.plotW / 2;

    // Degraded dot sits at padTop - 6; must stay hovered without flicker.
    expect(resolveHoveredBootIndex(midX, LAYOUT.padTop - 6, withTopBand, 10)).toBe(5);
    expect(resolveHoveredBootIndex(midX, LAYOUT.padTop - 10, withTopBand, 10)).toBe(5);
    // Baseline pill area above padTop - 10 stays outside bar hit testing.
    expect(resolveHoveredBootIndex(midX, LAYOUT.padTop - 11, withTopBand, 10)).toBeNull();
  });
});

describe('BootTrendChart stacked bar geometry (#16, #17, #19)', () => {
  const padTop = 34;
  const plotH = 186;
  const baselineY = padTop + plotH;

  it('stacks normal bars with a 1px seam and places degraded dot above PostBoot', () => {
    const g = computeStackedBarGeometry({
      mainPathMs: 30_000,
      postBootMs: 42_000,
      yMax: 80_000,
      padTop,
      plotH,
    });
    expect(g.hasMainPath).toBe(true);
    expect(g.hasPostBoot).toBe(true);
    expect(g.mainY + g.mainH).toBeCloseTo(baselineY, 5);
    expect(g.postY + g.postH).toBeCloseTo(g.mainY - 1, 5);
    expect(g.degradedDotY).toBeCloseTo(g.postY - 6, 5);
  });

  it('prevents baseline bleed and segment overlap for tiny bars next to a 570s outlier', () => {
    const g = computeStackedBarGeometry({
      mainPathMs: 1_500,
      postBootMs: 1_000,
      yMax: 570_000,
      padTop,
      plotH,
    });
    expect(g.hasMainPath).toBe(true);
    expect(g.hasPostBoot).toBe(true);
    // MainPath sits strictly on the 0s baseline (never bleeds below baselineY)
    expect(g.mainY + g.mainH).toBe(baselineY);
    expect(g.mainH).toBe(1);
    // PostBoot stacks cleanly above MainPath with zero overlap
    expect(g.postY + g.postH).toBeLessThanOrEqual(g.mainY);
    expect(g.postH).toBe(1);
  });

  it('handles Hibernate Resume (post_boot_ms === 0), zero main_path_ms, and full-height yMax bars without clipping', () => {
    const hiber = computeStackedBarGeometry({
      mainPathMs: 28_000,
      postBootMs: 0,
      yMax: 60_000,
      padTop,
      plotH,
    });
    expect(hiber.hasMainPath).toBe(true);
    expect(hiber.hasPostBoot).toBe(false);
    expect(hiber.degradedDotY).toBeCloseTo(hiber.mainY - 6, 5);

    const noMain = computeStackedBarGeometry({
      mainPathMs: 0,
      postBootMs: 12_000,
      yMax: 60_000,
      padTop,
      plotH,
    });
    expect(noMain.hasMainPath).toBe(false);
    expect(noMain.hasPostBoot).toBe(true);
    expect(noMain.postY + noMain.postH).toBeCloseTo(baselineY, 5);

    const maxBar = computeStackedBarGeometry({
      mainPathMs: 30_000,
      postBootMs: 30_000,
      yMax: 60_000,
      padTop,
      plotH,
    });
    expect(maxBar.postY).toBeGreaterThanOrEqual(padTop);
    expect(maxBar.degradedDotY).toBe(padTop - 6);
    expect(maxBar.degradedDotY).toBeGreaterThan(0);
  });
});

describe('BootTrendChart cursor-following tooltip positioning (#16)', () => {
  it('places the popover to the right of the cursor by default', () => {
    const pos = computeFloatingTooltipPosition({
      pointerX: 160,
      pointerY: 110,
      containerWidth: 900,
      containerHeight: 340,
      tooltipWidth: 272,
      tooltipHeight: 190,
    });
    expect(pos).toEqual({ left: 174, top: 94 });
  });

  it('flips to the left of the cursor when nearing the right container edge', () => {
    const pos = computeFloatingTooltipPosition({
      pointerX: 740,
      pointerY: 120,
      containerWidth: 900,
      containerHeight: 340,
      tooltipWidth: 272,
      tooltipHeight: 190,
    });
    expect(pos.left).toBe(740 - 14 - 272);
    expect(pos.left + 272).toBeLessThanOrEqual(900 - 8);
    expect(pos.top).toBe(104);
  });

  it('clamps strictly within container bounds on top, bottom, and narrow viewports', () => {
    const nearBottom = computeFloatingTooltipPosition({
      pointerX: 200,
      pointerY: 310,
      containerWidth: 900,
      containerHeight: 320,
      tooltipWidth: 272,
      tooltipHeight: 240,
    });
    expect(nearBottom.top).toBe(320 - 240 - 8);
    expect(nearBottom.top).toBeGreaterThanOrEqual(8);

    const nearTop = computeFloatingTooltipPosition({
      pointerX: 20,
      pointerY: 4,
      containerWidth: 900,
      containerHeight: 320,
      tooltipWidth: 272,
      tooltipHeight: 180,
    });
    expect(nearTop.top).toBe(8);
    expect(nearTop.left).toBe(34);

    // Extremely narrow container still clamps to edgePad rather than going negative
    const narrow = computeFloatingTooltipPosition({
      pointerX: 150,
      pointerY: 100,
      containerWidth: 250,
      containerHeight: 200,
      tooltipWidth: 272,
      tooltipHeight: 240,
    });
    expect(narrow.left).toBe(8);
    expect(narrow.top).toBe(8);
  });
});
