import { useMemo, useState } from 'react';
import { t, type Lang } from '../../i18n';
import type { BootRecord, ChangeBaseline } from '../../types/boottime';
import { formatDateTime, formatDayLabel, formatDuration, formatSeconds } from '../../utils/format';
import { computeTrendAxisTicks } from '../../utils/chartTicks';
import { bootTypeLabel } from '../ui/Badges';

interface BootTrendChartProps {
  boots: BootRecord[];
  baselines: ChangeBaseline[];
  lang: Lang;
  onSelectBaseline: (baselineId: string) => void;
  onSelectBoot?: (bootId: string) => void;
}

export function BootTrendChart({
  boots,
  baselines,
  lang,
  onSelectBaseline,
  onSelectBoot,
}: BootTrendChartProps) {
  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);
  const [hoveredBaseline, setHoveredBaseline] = useState<ChangeBaseline | null>(null);

  const ordered = useMemo(
    () =>
      [...boots].sort(
        (a, b) => new Date(a.boot_start_utc).getTime() - new Date(b.boot_start_utc).getTime(),
      ),
    [boots],
  );

  const width = 760;
  const height = 270;
  const padLeft = 48;
  const padRight = 24;
  const padTop = 34;
  const padBottom = 50;
  const plotW = width - padLeft - padRight;
  const plotH = height - padTop - padBottom;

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

  if (ordered.length === 0) {
    return (
      <div className="flex h-56 items-center justify-center rounded-md border border-dashed border-[var(--win-stroke-strong)] text-[13px] text-[var(--win-ink-2)]">
        {t(lang, 'trendNoData')}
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

  const hoveredBoot = hoveredIdx !== null ? ordered[hoveredIdx] : null;

  return (
    <div className="relative w-full">
      <div className="mb-3 flex flex-wrap items-center gap-x-4 gap-y-1.5 text-[11.5px] text-[var(--win-ink-2)]">
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-[2px] bg-[var(--win-chart-main)]" />
          {t(lang, 'trendMainPath')}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-[2px] bg-[var(--win-chart-post)] opacity-75" />
          {t(lang, 'trendPostBoot')}
        </span>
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
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2 w-2 rounded-full bg-[var(--win-chart-degraded)]" />
          {t(lang, 'trendDegraded')}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="inline-block h-3 w-0.5 border-l-2 border-dashed border-[var(--win-chart-baseline)]" />
          {t(lang, 'trendBaselineMarker')}
        </span>
      </div>

      <svg
        viewBox={`0 0 ${width} ${height}`}
        className="h-auto w-full overflow-visible select-none"
        role="img"
        aria-label={t(lang, 'trendTitle')}
      >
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

        {/* Stacked Bars */}
        {ordered.map((boot, idx) => {
          const cx = padLeft + idx * slotW + slotW / 2;
          const x = cx - barW / 2;
          const mainH = (boot.phases.main_path_ms / yMax) * plotH;
          const postH = (boot.phases.post_boot_ms / yMax) * plotH;
          const mainY = padTop + plotH - mainH;
          const postY = mainY - postH;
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
              className="cursor-pointer"
              onMouseEnter={() => {
                setHoveredIdx(idx);
                setHoveredBaseline(null);
              }}
              onMouseLeave={() => setHoveredIdx(null)}
              onClick={() => onSelectBoot?.(boot.boot_id)}
            >
              {isHovered && (
                <rect
                  x={padLeft + idx * slotW + (slotW >= 8 ? 2 : 0)}
                  y={padTop}
                  width={Math.max(2, slotW - (slotW >= 8 ? 4 : 0))}
                  height={plotH}
                  rx="4"
                  fill="var(--win-hover)"
                />
              )}

              {/* MainPath bottom segment */}
              <rect
                x={x}
                y={mainY}
                width={barW}
                height={Math.max(1, mainH)}
                rx={barRx}
                fill={isHovered ? 'var(--win-chart-main-hover)' : 'var(--win-chart-main)'}
              />

              {/* PostBoot top segment */}
              <rect
                x={x}
                y={postY}
                width={barW}
                height={Math.max(1, postH)}
                rx={barRx}
                fill={isHovered ? 'var(--win-chart-post-hover)' : 'var(--win-chart-post)'}
                fillOpacity={isHovered ? '0.88' : '0.68'}
              />

              {/* Degraded outline dot */}
              {boot.is_degraded && (
                <circle
                  cx={cx}
                  cy={postY - 6}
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
              onMouseEnter={() => {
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

      {/* WinUI 3 Flyout Tooltip */}
      {hoveredBoot && (
        <div className="pointer-events-none absolute top-2 right-2 z-10 w-60 rounded-lg border border-[var(--win-stroke-strong)] bg-[var(--win-flyout)] p-3 text-[12px] shadow-md backdrop-blur">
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
            <div className="flex justify-between">
              <span>{t(lang, 'trendMainPath')}</span>
              <span>{formatDuration(hoveredBoot.phases.main_path_ms)}</span>
            </div>
            <div className="flex justify-between">
              <span>{t(lang, 'trendPostBoot')}</span>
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
        </div>
      )}

      {hoveredBaseline && (
        <div className="pointer-events-none absolute top-2 right-2 z-10 w-64 rounded-lg border border-[var(--win-warning-stroke)] bg-[var(--win-flyout)] p-3 text-[12px] shadow-md backdrop-blur">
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
