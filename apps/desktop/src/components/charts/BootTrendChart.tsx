import { useEffect, useLayoutEffect, useMemo, useRef, useState, type MouseEvent } from 'react';
import { AlertTriangle } from 'lucide-react';
import { t, type Lang } from '../../i18n';
import type { BootRecord, ChangeBaseline } from '../../types/boottime';
import {
  computeFloatingTooltipPosition,
  computeStackedBarGeometry,
  resolveHoveredBootIndex,
} from '../../utils/chartTooltip';

const useIsomorphicLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;
import { computeTrendAxisTicks } from '../../utils/chartTicks';
import { describeBootDegradation } from '../../utils/degradation';
import { formatDateTime, formatDayLabel, formatDuration, formatSeconds } from '../../utils/format';
import { bootTypeLabel } from '../ui/Badges';

interface BootTrendChartProps {
  boots: BootRecord[];
  baselines: ChangeBaseline[];
  lang: Lang;
  onSelectBaseline: (baselineId: string) => void;
  onSelectBoot?: (bootId: string) => void;
  hideBootTypeLegend?: boolean;
  emptyMessage?: string;
  emptyActionLabel?: string;
  onEmptyAction?: () => void;
}

const POST_BOOT_SWATCH_STYLE = {
  backgroundColor: 'var(--win-chart-post)',
  backgroundImage:
    'repeating-linear-gradient(-45deg, transparent 0 2px, var(--win-chart-post-stripe) 2px 3.5px)',
};

export function BootTrendChart({
  boots,
  baselines,
  lang,
  onSelectBaseline,
  onSelectBoot,
  hideBootTypeLegend = false,
  emptyMessage,
  emptyActionLabel,
  onEmptyAction,
}: BootTrendChartProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const tooltipRef = useRef<HTMLDivElement>(null);

  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);
  const [hoveredBaseline, setHoveredBaseline] = useState<ChangeBaseline | null>(null);
  const [pointerPos, setPointerPos] = useState<{ x: number; y: number } | null>(null);
  const [containerSize, setContainerSize] = useState<{ width: number; height: number }>({
    width: 760,
    height: 310,
  });
  const [tooltipSize, setTooltipSize] = useState<{ width: number; height: number }>({
    width: 272,
    height: 210,
  });

  const ordered = useMemo(
    () =>
      [...boots].sort(
        (a, b) => new Date(a.boot_start_utc).getTime() - new Date(b.boot_start_utc).getTime(),
      ),
    [boots],
  );

  // Clear stale hover tooltip when filters or window change the displayed boots (#24)
  useEffect(() => {
    setHoveredIdx(null);
    setHoveredBaseline(null);
    setPointerPos(null);
  }, [ordered]);

  const width = 760;
  const height = 270;
  const padLeft = 48;
  const padRight = 24;
  const padTop = 34;
  const padBottom = 50;
  const plotW = width - padLeft - padRight;
  const plotH = height - padTop - padBottom;
  const topBandH = 10;
  const dotBandH = 22;

  const plotLayout = useMemo(
    () => ({ padLeft, padTop, plotW, plotH, topBandH, dotBandH }),
    [padLeft, padTop, plotW, plotH, topBandH, dotBandH],
  );

  const slotW = ordered.length > 0 ? plotW / ordered.length : plotW;

  const axisPlan = useMemo(
    () => computeTrendAxisTicks(ordered, plotW, padLeft),
    [ordered, plotW, padLeft],
  );

  const baselineMarkers = useMemo(() => {
    if (ordered.length === 0) return [];
    const firstMs = new Date(ordered[0].boot_start_utc).getTime();
    const lastMs = new Date(ordered[ordered.length - 1].boot_start_utc).getTime();
    const markers: Array<{ baseline: ChangeBaseline; x: number }> = [];

    for (const bl of baselines) {
      const blMs = new Date(bl.changed_at_utc).getTime();
      if (blMs < firstMs || blMs > lastMs + 86_400_000) continue;
      const afterIdx = ordered.findIndex((b) => new Date(b.boot_start_utc).getTime() >= blMs);
      let x: number;
      if (afterIdx === -1) {
        x = padLeft + plotW - 4;
      } else if (afterIdx === 0) {
        x = padLeft + 4;
      } else {
        x = padLeft + afterIdx * slotW;
      }
      markers.push({ baseline: bl, x });
    }
    return markers;
  }, [baselines, ordered, plotW, slotW]);

  const hoveredBoot =
    hoveredIdx !== null && hoveredIdx < ordered.length ? ordered[hoveredIdx] : null;
  const hoveredDegradation = hoveredBoot ? describeBootDegradation(hoveredBoot, lang) : null;

  useIsomorphicLayoutEffect(() => {
    const el = tooltipRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    setTooltipSize((prev) =>
      Math.abs(prev.width - rect.width) > 1 || Math.abs(prev.height - rect.height) > 1
        ? { width: rect.width, height: rect.height }
        : prev,
    );
  }, [hoveredBoot?.boot_id, hoveredDegradation?.tooltipReason, hoveredBaseline?.id, lang]);

  if (ordered.length === 0) {
    return (
      <div className="flex h-56 flex-col items-center justify-center gap-3 rounded-md border border-dashed border-[var(--win-stroke-strong)] px-4 text-center text-[13px] text-[var(--win-ink-2)]">
        <span>{emptyMessage ?? t(lang, 'trendNoData')}</span>
        {onEmptyAction && emptyActionLabel && (
          <button
            type="button"
            onClick={onEmptyAction}
            className="win-control px-3 py-1.5 text-[12px] font-medium text-[var(--win-ink)]"
          >
            {emptyActionLabel}
          </button>
        )}
      </div>
    );
  }

  const maxTotal = Math.max(
    10_000,
    ...ordered.map((b) => b.phases.main_path_ms + b.phases.post_boot_ms),
  );
  const yMax = Math.ceil(maxTotal / 10_000) * 10_000;
  const yTicks = [0, 0.25, 0.5, 0.75, 1].map((r) => Math.round(yMax * r));

  const barW =
    slotW >= 25
      ? Math.min(34, Math.max(14, slotW * 0.56))
      : Math.max(2, Math.min(slotW - 1.5, slotW * 0.68));
  const barRx = barW >= 6 ? 2 : 1;
  const dotR = slotW >= 12 ? 3 : slotW >= 7 ? 2.2 : 1.5;
  const showBootTypeDots = slotW >= 3.5;

  const syncPointerFromEvent = (e: MouseEvent<Element>) => {
    const containerEl = containerRef.current;
    if (!containerEl) return;
    const containerRect = containerEl.getBoundingClientRect();
    setPointerPos({
      x: e.clientX - containerRect.left,
      y: e.clientY - containerRect.top,
    });
    setContainerSize((prev) =>
      Math.abs(prev.width - containerRect.width) > 1 ||
      Math.abs(prev.height - containerRect.height) > 1
        ? { width: containerRect.width, height: containerRect.height }
        : prev,
    );
  };

  const handleSvgMouseMove = (e: MouseEvent<SVGSVGElement>) => {
    const svgEl = svgRef.current;
    if (!svgEl) return;

    const svgRect = svgEl.getBoundingClientRect();
    if (svgRect.width <= 0 || svgRect.height <= 0) return;

    syncPointerFromEvent(e);

    const targetEl = e.target instanceof Element ? e.target : null;
    if (targetEl?.closest('[data-baseline-marker]')) {
      return;
    }

    const svgX = ((e.clientX - svgRect.left) / svgRect.width) * width;
    const svgY = ((e.clientY - svgRect.top) / svgRect.height) * height;
    const idx = resolveHoveredBootIndex(svgX, svgY, plotLayout, ordered.length);
    setHoveredIdx(idx);
    if (idx !== null) {
      setHoveredBaseline(null);
    }
  };

  const handleSvgMouseLeave = () => {
    setHoveredIdx(null);
    setHoveredBaseline(null);
    setPointerPos(null);
  };

  const fallbackAnchor = (() => {
    if (hoveredBoot && hoveredIdx !== null) {
      const cx = padLeft + hoveredIdx * slotW + slotW / 2;
      return {
        x: (cx / width) * containerSize.width,
        y: Math.max(48, containerSize.height * 0.35),
      };
    }
    if (hoveredBaseline) {
      const marker = baselineMarkers.find((m) => m.baseline.id === hoveredBaseline.id);
      const x = marker ? (marker.x / width) * containerSize.width : containerSize.width * 0.5;
      return { x, y: 48 };
    }
    return { x: containerSize.width * 0.5, y: 48 };
  })();

  const activePointer = pointerPos ?? fallbackAnchor;
  const tooltipPos = computeFloatingTooltipPosition({
    pointerX: activePointer.x,
    pointerY: activePointer.y,
    containerWidth: containerSize.width,
    containerHeight: containerSize.height,
    tooltipWidth: tooltipSize.width,
    tooltipHeight: tooltipSize.height,
  });

  return (
    <div ref={containerRef} className="relative w-full">
      <div className="mb-3 flex flex-wrap items-center gap-x-4 gap-y-1.5 text-[11.5px] text-[var(--win-ink-2)]">
        <span className="inline-flex items-center gap-1.5" data-legend-segment="main_path">
          <span
            aria-hidden="true"
            className="inline-flex h-3 w-2.5 flex-col overflow-hidden rounded-[2px] border border-[var(--win-stroke-strong)]"
          >
            <span className="h-1/2 w-full bg-[var(--win-layer-subtle)]" />
            <span className="h-1/2 w-full bg-[var(--win-chart-main)]" />
          </span>
          {t(lang, 'trendMainPath')}
        </span>
        <span className="inline-flex items-center gap-1.5" data-legend-segment="post_boot">
          <span
            aria-hidden="true"
            className="inline-flex h-3 w-2.5 flex-col overflow-hidden rounded-[2px] border border-[var(--win-stroke-strong)]"
          >
            <span className="h-1/2 w-full" style={POST_BOOT_SWATCH_STYLE} />
            <span className="h-1/2 w-full bg-[var(--win-layer-subtle)]" />
          </span>
          {t(lang, 'trendPostBoot')}
        </span>
        {!hideBootTypeLegend && (
          <>
            <span className="inline-flex items-center gap-1.5">
              <span className="h-2 w-2 rounded-full bg-[var(--win-accent)]" />
              {t(lang, 'bootCold')}
            </span>
            <span className="inline-flex items-center gap-1.5">
              <span className="h-2 w-2 rounded-full bg-[var(--win-chart-post)]" />
              {t(lang, 'bootFastStartup')}
            </span>
            {ordered.some((b) => b.boot_type === 'hibernate') && (
              <span className="inline-flex items-center gap-1.5">
                <span className="h-2 w-2 rounded-full bg-[var(--win-warning)]" />
                {t(lang, 'bootHibernate')}
              </span>
            )}
          </>
        )}
        <span
          className="inline-flex cursor-help items-center gap-1.5"
          title={t(lang, 'degradedLegendTooltip')}
        >
          <span className="h-2 w-2 rounded-full bg-[var(--win-chart-degraded)]" />
          {t(lang, 'trendDegraded')}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="inline-block h-3 w-0.5 border-l-2 border-dashed border-[var(--win-chart-baseline)]" />
          {t(lang, 'trendBaselineMarker')}
        </span>
      </div>

      <svg
        ref={svgRef}
        viewBox={`0 0 ${width} ${height}`}
        className="h-auto w-full overflow-visible select-none"
        role="img"
        aria-label={t(lang, 'trendTitle')}
        onMouseMove={handleSvgMouseMove}
        onMouseLeave={handleSvgMouseLeave}
      >
        <defs>
          <pattern
            id="bt-post-boot-hatch"
            width="6"
            height="6"
            patternUnits="userSpaceOnUse"
            patternTransform="rotate(45)"
          >
            <line
              x1="3"
              y1="0"
              x2="3"
              y2="6"
              stroke="var(--win-chart-post-stripe)"
              strokeWidth="1.6"
            />
          </pattern>
        </defs>

        {/* Horizontal gridlines & Y-axis labels */}
        {yTicks.map((val) => {
          const y = padTop + plotH - (val / yMax) * plotH;
          return (
            <g key={val}>
              <line
                x1={padLeft}
                x2={width - padRight}
                y1={y}
                y2={y}
                stroke="var(--win-chart-grid)"
                strokeDasharray={val === 0 ? undefined : '3 3'}
                strokeWidth="1"
              />
              <text
                x={padLeft - 8}
                y={y + 4}
                textAnchor="end"
                fill="var(--win-ink-3)"
                className="text-[10px] tabular-nums"
              >
                {`${Math.round(val / 1000)}s`}
              </text>
            </g>
          );
        })}

        {/* Stacked Bars with full-column contiguous hit slots (#16, #17) */}
        {ordered.map((boot, idx) => {
          const slotX = padLeft + idx * slotW;
          const cx = slotX + slotW / 2;
          const x = cx - barW / 2;
          const bar = computeStackedBarGeometry({
            mainPathMs: boot.phases.main_path_ms,
            postBootMs: boot.phases.post_boot_ms,
            yMax,
            padTop,
            plotH,
          });
          const isHovered = hoveredIdx === idx;
          const typeColor =
            boot.boot_type === 'cold'
              ? 'var(--win-accent)'
              : boot.boot_type === 'fast_startup'
                ? 'var(--win-chart-post)'
                : boot.boot_type === 'hibernate'
                  ? 'var(--win-warning)'
                  : 'var(--win-ink-3)';

          return (
            <g
              key={boot.boot_id}
              data-boot-column={boot.boot_id}
              className="cursor-pointer"
              onMouseEnter={(e) => {
                syncPointerFromEvent(e);
                setHoveredIdx(idx);
                setHoveredBaseline(null);
              }}
              onClick={() => onSelectBoot?.(boot.boot_id)}
            >
              {/* Contiguous full-column hit target covering empty space above short bars & top degraded dots */}
              <rect
                data-boot-hit-slot={boot.boot_id}
                x={slotX}
                y={padTop - topBandH}
                width={slotW}
                height={plotH + dotBandH + topBandH}
                fill="transparent"
              />

              {isHovered && (
                <>
                  <rect
                    x={slotX + (slotW >= 8 ? 1 : 0)}
                    y={padTop}
                    width={Math.max(2, slotW - (slotW >= 8 ? 2 : 0))}
                    height={plotH}
                    rx="4"
                    fill="var(--win-hover-strong)"
                    className="win-chart-hover-highlight pointer-events-none"
                  />
                  <line
                    x1={cx}
                    x2={cx}
                    y1={padTop}
                    y2={padTop + plotH}
                    stroke="var(--win-stroke-strong)"
                    strokeWidth="1"
                    strokeDasharray="2 2"
                    className="win-chart-hover-highlight pointer-events-none"
                  />
                </>
              )}

              {/* MainPath bottom segment */}
              {bar.hasMainPath && (
                <rect
                  x={x}
                  y={bar.mainY}
                  width={barW}
                  height={bar.mainH}
                  rx={barRx}
                  fill={isHovered ? 'var(--win-chart-main-hover)' : 'var(--win-chart-main)'}
                  className="win-chart-svg-bar win-chart-svg-bar-enter"
                  style={{ animationDelay: `${Math.min(idx * 14, 180)}ms` }}
                />
              )}

              {/* PostBoot top segment (distinct hue + subtle diagonal hatch, #17) */}
              {bar.hasPostBoot && (
                <>
                  <rect
                    x={x}
                    y={bar.postY}
                    width={barW}
                    height={bar.postH}
                    rx={barRx}
                    fill={isHovered ? 'var(--win-chart-post-hover)' : 'var(--win-chart-post)'}
                    className="win-chart-svg-bar win-chart-svg-bar-enter"
                    style={{ animationDelay: `${Math.min(idx * 14 + 25, 205)}ms` }}
                  />
                  <rect
                    x={x}
                    y={bar.postY}
                    width={barW}
                    height={bar.postH}
                    rx={barRx}
                    fill="url(#bt-post-boot-hatch)"
                    className="win-chart-svg-bar win-chart-svg-bar-enter pointer-events-none"
                    style={{ animationDelay: `${Math.min(idx * 14 + 25, 205)}ms` }}
                  />
                </>
              )}

              {/* Degraded outline dot */}
              {boot.is_degraded && (
                <circle
                  cx={cx}
                  cy={bar.degradedDotY}
                  r={dotR}
                  fill="var(--win-chart-degraded)"
                />
              )}

              {/* X-axis Boot Type indicator dot */}
              {showBootTypeDots && (
                <circle cx={cx} cy={padTop + plotH + 14} r={dotR} fill={typeColor} />
              )}
            </g>
          );
        })}

        {/* Adaptive X-axis date ticks (prevents overlap when viewing All boots, #13) */}
        <g data-axis-ticks data-tick-unit={axisPlan.unit}>
          {axisPlan.ticks.map((tick) => (
            <g key={`${axisPlan.unit}-${tick.index}`}>
              {axisPlan.unit !== 'boot' && (
                <line
                  x1={tick.x}
                  x2={tick.x}
                  y1={padTop + plotH}
                  y2={padTop + plotH + 5}
                  stroke="var(--win-stroke-strong)"
                  strokeWidth="1"
                />
              )}
              <text
                x={tick.x}
                y={padTop + plotH + 30}
                textAnchor={tick.anchor}
                fill="var(--win-ink-2)"
                className="text-[10px] tabular-nums"
              >
                {tick.label}
              </text>
            </g>
          ))}
        </g>

        {/* Vertical Change Baseline Markers */}
        {baselineMarkers.map(({ baseline, x }) => {
          const label =
            baseline.startup_item_name.length > 12
              ? `${baseline.startup_item_name.slice(0, 11)}…`
              : baseline.startup_item_name;
          const pillW = Math.max(68, Math.min(108, Math.round(label.length * 6.8 + 16)));
          return (
            <g
              key={baseline.id}
              data-baseline-marker={baseline.id}
              className="cursor-pointer"
              onMouseEnter={(e) => {
                syncPointerFromEvent(e);
                setHoveredBaseline(baseline);
                setHoveredIdx(null);
              }}
              onMouseLeave={() => setHoveredBaseline(null)}
              onClick={() => onSelectBaseline(baseline.id)}
            >
              <line
                x1={x}
                x2={x}
                y1={padTop - 20}
                y2={padTop + plotH}
                stroke="transparent"
                strokeWidth="12"
              />
              <line
                x1={x}
                x2={x}
                y1={padTop - 10}
                y2={padTop + plotH}
                stroke="var(--win-chart-baseline)"
                strokeWidth="1.5"
                strokeDasharray="4 3"
              />
              <g transform={`translate(${x}, ${padTop - 18})`}>
                <rect
                  x={-pillW / 2}
                  y="-11"
                  width={pillW}
                  height="18"
                  rx="4"
                  fill="var(--win-chart-baseline)"
                />
                <text
                  x="0"
                  y="1.5"
                  textAnchor="middle"
                  fill="#ffffff"
                  className="text-[9.5px] font-semibold"
                >
                  {label}
                </text>
              </g>
            </g>
          );
        })}
      </svg>

      {/* Cursor-following WinUI 3 Flyout Tooltip (#16, #19) */}
      {hoveredBoot && (
        <div
          ref={tooltipRef}
          data-floating-tooltip="boot"
          style={{ left: tooltipPos.left, top: tooltipPos.top }}
          className="win-motion-tooltip pointer-events-none absolute z-20 w-[272px] rounded-lg border border-[var(--win-stroke-strong)] bg-[var(--win-flyout)] p-3 text-[12px] shadow-md backdrop-blur"
        >
          <div className="mb-1.5 flex items-center justify-between gap-2">
            <span className="font-semibold text-[var(--win-ink)]">
              {formatDateTime(hoveredBoot.boot_start_utc, lang)}
            </span>
            <span className="rounded-[4px] border border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--win-ink-2)]">
              {bootTypeLabel(hoveredBoot.boot_type, lang)}
            </span>
          </div>
          <div className="space-y-1 tabular-nums text-[var(--win-ink-2)]">
            <div className="flex justify-between">
              <span>{t(lang, 'trendTooltipTotal')}</span>
              <span className="font-semibold text-[var(--win-ink)]">
                {formatSeconds(hoveredBoot.phases.total_ms, lang)}
              </span>
            </div>
            <div className="flex items-center justify-between gap-2">
              <span className="inline-flex items-center gap-1.5">
                <span className="h-2 w-2 rounded-[2px] bg-[var(--win-chart-main)]" />
                {t(lang, 'trendMainPath')}
              </span>
              <span>{formatDuration(hoveredBoot.phases.main_path_ms)}</span>
            </div>
            <div className="flex items-center justify-between gap-2">
              <span className="inline-flex items-center gap-1.5">
                <span className="h-2 w-2 rounded-[2px]" style={POST_BOOT_SWATCH_STYLE} />
                {t(lang, 'trendPostBoot')}
              </span>
              <span>{formatDuration(hoveredBoot.phases.post_boot_ms)}</span>
            </div>
            <div className="flex justify-between">
              <span>{t(lang, 'trendTooltipFirmware')}</span>
              <span>{formatSeconds(hoveredBoot.firmware_ms, lang)}</span>
            </div>
            <div className="flex justify-between">
              <span>{t(lang, 'trendTooltipStartupApps')}</span>
              <span>{hoveredBoot.startup_apps_count}</span>
            </div>
          </div>

          {hoveredDegradation && (
            <div className="mt-2 rounded-md border border-[var(--win-danger-stroke)] bg-[var(--win-danger-bg)] px-2.5 py-2">
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="inline-flex items-center gap-1 text-[11px] font-semibold text-[var(--win-danger)]">
                  <AlertTriangle className="h-3 w-3 shrink-0" />
                  {t(lang, 'degraded')}
                </span>
                {hoveredDegradation.kindLabel && (
                  <span className="rounded-[4px] border border-[var(--win-danger-stroke)] bg-[var(--win-card)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--win-danger)]">
                    {hoveredDegradation.kindLabel}
                  </span>
                )}
                {hoveredDegradation.deltaLabel && (
                  <span className="rounded-[4px] border border-[var(--win-danger-stroke)] bg-[var(--win-card)] px-1.5 py-0.5 text-[10px] font-medium tabular-nums text-[var(--win-danger)]">
                    {hoveredDegradation.deltaLabel}
                  </span>
                )}
              </div>
              <p className="mt-1 text-[11px] leading-snug text-[var(--win-ink)]">
                {hoveredDegradation.tooltipReason}
              </p>
            </div>
          )}

          {onSelectBoot && (
            <div className="mt-2 text-[10.5px] font-medium text-[var(--win-accent)]">
              {t(lang, 'trendTooltipClickHint')}
            </div>
          )}
        </div>
      )}

      {hoveredBaseline && (
        <div
          ref={tooltipRef}
          data-floating-tooltip="baseline"
          style={{ left: tooltipPos.left, top: tooltipPos.top }}
          className="win-motion-tooltip pointer-events-none absolute z-20 w-64 rounded-lg border border-[var(--win-warning-stroke)] bg-[var(--win-flyout)] p-3 text-[12px] shadow-md backdrop-blur"
        >
          <div className="mb-1 flex items-center justify-between">
            <span className="font-semibold text-[var(--win-warning)]">
              {t(lang, 'trendBaselineMarker')}
            </span>
            <span className="text-[10.5px] text-[var(--win-ink-2)]">
              {formatDayLabel(hoveredBaseline.changed_at_utc)}
            </span>
          </div>
          <div className="font-medium text-[var(--win-ink)]">
            {hoveredBaseline.startup_item_name}
          </div>
          <div className="mt-0.5 text-[var(--win-ink-2)]">
            {hoveredBaseline.previous_state} → {hoveredBaseline.new_state}
          </div>
          <div className="mt-1.5 text-[11px] font-medium text-[var(--win-accent)]">
            {t(lang, 'trendBaselineClickHint')}
          </div>
        </div>
      )}
    </div>
  );
}
