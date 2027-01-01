export interface TrendPlotLayout {
  padLeft: number;
  padTop: number;
  plotW: number;
  plotH: number;
  /** Extra height above `padTop` covering degraded indicator dots on full-height bars. */
  topBandH?: number;
  /** Extra height below the 0s baseline covering the boot-type indicator dots. */
  dotBandH?: number;
}

export interface StackedBarGeometryParams {
  mainPathMs: number;
  postBootMs: number;
  yMax: number;
  padTop: number;
  plotH: number;
}

export interface StackedBarGeometry {
  hasMainPath: boolean;
  mainY: number;
  mainH: number;
  hasPostBoot: boolean;
  postY: number;
  postH: number;
  degradedDotY: number;
}

export interface FloatingTooltipParams {
  pointerX: number;
  pointerY: number;
  containerWidth: number;
  containerHeight: number;
  tooltipWidth: number;
  tooltipHeight: number;
  offsetX?: number;
  offsetY?: number;
  edgePad?: number;
}

export interface FloatingTooltipPosition {
  left: number;
  top: number;
}

/**
 * Computes non-overlapping SVG stacked-bar geometry for MainPath (bottom) and PostBoot (top).
 *
 * Guarantees that:
 * - MainPath never bleeds below the 0s baseline (`mainY + mainH <= padTop + plotH`),
 * - PostBoot stacks strictly above MainPath without overlapping even on extreme outlier scales,
 * - A 1px seam separates segments when both are >= 2px tall (#17), and
 * - The degraded indicator dot sits above the highest rendered segment without clipping.
 */
export function computeStackedBarGeometry({
  mainPathMs,
  postBootMs,
  yMax,
  padTop,
  plotH,
}: StackedBarGeometryParams): StackedBarGeometry {
  const baselineY = padTop + plotH;
  const safeYMax = Math.max(1, yMax);
  const hasMainPath = mainPathMs > 0;
  const hasPostBoot = postBootMs > 0;

  const rawMainH = hasMainPath ? (mainPathMs / safeYMax) * plotH : 0;
  const rawPostH = hasPostBoot ? (postBootMs / safeYMax) * plotH : 0;

  const mainH = hasMainPath ? Math.min(plotH, Math.max(1, rawMainH)) : 0;
  const mainY = baselineY - mainH;

  let postH = 0;
  let postY = mainY;
  if (hasPostBoot) {
    const useSeam = hasMainPath && mainH >= 2 && rawPostH >= 2;
    const seam = useSeam ? 1 : 0;
    const availableAboveMain = Math.max(0, mainY - padTop - seam);
    if (availableAboveMain > 0) {
      const desiredPostH = useSeam ? Math.max(1, rawPostH - 1) : Math.max(1, rawPostH);
      postH = Math.min(availableAboveMain, desiredPostH);
      postY = mainY - seam - postH;
    }
  }

  const topSegmentY = hasPostBoot && postH > 0 ? postY : hasMainPath ? mainY : baselineY;
  const degradedDotY = Math.max(padTop - 6, topSegmentY - 6);

  return {
    hasMainPath,
    mainY,
    mainH,
    hasPostBoot: hasPostBoot && postH > 0,
    postY,
    postH,
    degradedDotY,
  };
}

/**
 * Resolves the hovered boot column index from SVG-space pointer coordinates.
 *
 * Covers the full contiguous vertical plot slice for each boot with zero horizontal
 * gaps between adjacent columns, so short bars next to tall outliers remain effortless
 * to hover and moving horizontally across bars never flickers (#16).
 */
export function resolveHoveredBootIndex(
  svgX: number,
  svgY: number,
  layout: TrendPlotLayout,
  count: number,
): number | null {
  if (count <= 0 || layout.plotW <= 0 || layout.plotH <= 0) return null;
  if (!Number.isFinite(svgX) || !Number.isFinite(svgY)) return null;

  const topBandH = Math.max(0, layout.topBandH ?? 0);
  const dotBandH = Math.max(0, layout.dotBandH ?? 22);
  const minX = layout.padLeft;
  const maxX = layout.padLeft + layout.plotW;
  const minY = layout.padTop - topBandH;
  const maxY = layout.padTop + layout.plotH + dotBandH;

  if (svgX < minX || svgX > maxX || svgY < minY || svgY > maxY) {
    return null;
  }

  const slotW = layout.plotW / count;
  const rawIdx = Math.floor((svgX - minX) / slotW);
  return Math.min(count - 1, Math.max(0, rawIdx));
}

/**
 * Computes clamped `(left, top)` coordinates for a cursor-following tooltip inside a
 * chart container. Places the popover to the right of the cursor by default, flips to
 * the left when nearing the right edge, and clamps strictly inside the container bounds.
 */
export function computeFloatingTooltipPosition({
  pointerX,
  pointerY,
  containerWidth,
  containerHeight,
  tooltipWidth,
  tooltipHeight,
  offsetX = 14,
  offsetY = 16,
  edgePad = 8,
}: FloatingTooltipParams): FloatingTooltipPosition {
  const safeW = Math.max(0, containerWidth);
  const safeH = Math.max(0, containerHeight);

  const maxLeft = Math.max(edgePad, safeW - tooltipWidth - edgePad);
  const preferredRight = pointerX + offsetX;
  let left: number;
  if (preferredRight + tooltipWidth <= safeW - edgePad) {
    left = preferredRight;
  } else {
    left = pointerX - offsetX - tooltipWidth;
  }
  left = Math.min(maxLeft, Math.max(edgePad, left));

  const maxTop = Math.max(edgePad, safeH - tooltipHeight - edgePad);
  const preferredTop = pointerY - offsetY;
  const top = Math.min(maxTop, Math.max(edgePad, preferredTop));

  return {
    left: Math.round(left),
    top: Math.round(top),
  };
}
