import { useMemo, useState } from 'react';
import { t, type Lang } from '../../i18n';
import type { BootRecord, ChangeBaseline } from '../../types/boottime';
import { formatDateTime, formatDayLabel, formatDuration, formatSeconds } from '../../utils/format';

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

  if (ordered.length === 0) {
    return (
      <div className="flex h-56 items-center justify-center rounded-xl border border-dashed border-slate-200 text-sm text-slate-500 dark:border-slate-700 dark:text-slate-400">
        {t(lang, 'trendNoData')}
      </div>
    );
  }

  const width = 760;
  const height = 270;
  const padLeft = 48;
  const padRight = 24;
  const padTop = 34;
  const padBottom = 50;
  const plotW = width - padLeft - padRight;
  const plotH = height - padTop - padBottom;

  const maxTotal = Math.max(
    10_000,
    ...ordered.map((b) => b.phases.main_path_ms + b.phases.post_boot_ms),
  );
  const yMax = Math.ceil(maxTotal / 10_000) * 10_000;
  const yTicks = [0, 0.25, 0.5, 0.75, 1].map((r) => Math.round(yMax * r));

  const slotW = plotW / ordered.length;
  const barW = Math.min(36, Math.max(14, slotW * 0.58));

  const baselineMarkers = useMemo(() => {
    const firstMs = new Date(ordered[0].boot_start_utc).getTime();
    const lastMs = new Date(ordered[ordered.length - 1].boot_start_utc).getTime();
    const markers: Array<{ baseline: ChangeBaseline; x: number }> = [];

    for (const bl of baselines) {
      const blMs = new Date(bl.changed_at_utc).getTime();
      if (blMs < firstMs || blMs > lastMs + 86_400_000) continue;
      // Place vertical divider right before the first boot after changed_at_utc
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

  const hoveredBoot = hoveredIdx !== null ? ordered[hoveredIdx] : null;

  return (
    <div className="relative w-full">
      <div className="mb-3 flex flex-wrap items-center gap-4 text-xs text-slate-600 dark:text-slate-400">
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-sm bg-teal-500" />
          {t(lang, 'trendMainPath')}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-sm bg-sky-400 dark:bg-sky-500/80" />
          {t(lang, 'trendPostBoot')}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-full bg-sky-600" />
          {t(lang, 'bootCold')}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-full bg-teal-500" />
          {t(lang, 'bootFastStartup')}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-full bg-rose-500" />
          {t(lang, 'trendDegraded')}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="inline-block h-3 w-0.5 border-l-2 border-dashed border-amber-500" />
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
                className="stroke-slate-200 dark:stroke-slate-800"
                strokeDasharray={val === 0 ? undefined : '3 3'}
                strokeWidth="1"
              />
              <text
                x={padLeft - 8}
                y={y + 4}
                textAnchor="end"
                className="fill-slate-400 text-[10px] tabular-nums dark:fill-slate-500"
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
              ? '#0284c7'
              : boot.boot_type === 'fast_startup'
                ? '#14b8a6'
                : '#94a3b8';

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
              {/* Hover highlight column */}
              {isHovered && (
                <rect
                  x={padLeft + idx * slotW + 2}
                  y={padTop}
                  width={Math.max(0, slotW - 4)}
                  height={plotH}
                  rx="6"
                  className="fill-slate-200/45 dark:fill-slate-800/60"
                />
              )}

              {/* MainPath bottom segment */}
              <rect
                x={x}
                y={mainY}
                width={barW}
                height={Math.max(1, mainH)}
                rx="2"
                className={`transition-opacity ${
                  isHovered ? 'fill-teal-600 dark:fill-teal-400' : 'fill-teal-500'
                }`}
              />

              {/* PostBoot top segment */}
              <rect
                x={x}
                y={postY}
                width={barW}
                height={Math.max(1, postH)}
                rx="3"
                className={`transition-opacity ${
                  isHovered ? 'fill-sky-500 dark:fill-sky-400' : 'fill-sky-400/90 dark:fill-sky-500/80'
                }`}
              />

              {/* Degraded outline dot */}
              {boot.is_degraded && (
                <circle
                  cx={cx}
                  cy={postY - 6}
                  r="3"
                  className="fill-rose-500"
                />
              )}

              {/* X-axis Boot Type indicator dot + date label */}
              <circle cx={cx} cy={padTop + plotH + 14} r="3.5" fill={typeColor} />
              <text
                x={cx}
                y={padTop + plotH + 30}
                textAnchor="middle"
                className="fill-slate-500 text-[10px] tabular-nums dark:fill-slate-400"
              >
                {formatDayLabel(boot.boot_start_utc)}
              </text>
            </g>
          );
        })}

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
              {/* Wider invisible hit target */}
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
                stroke="#f59e0b"
                strokeWidth="2"
                strokeDasharray="4 3"
              />
              <g transform={`translate(${x}, ${padTop - 18})`}>
                <rect
                  x={-pillW / 2}
                  y="-11"
                  width={pillW}
                  height="18"
                  rx="9"
                  className="fill-amber-500 transition hover:fill-amber-600"
                />
                <text
                  x="0"
                  y="1.5"
                  textAnchor="middle"
                  className="fill-white text-[9.5px] font-semibold"
                >
                  {label}
                </text>
              </g>
            </g>
          );
        })}
      </svg>

      {/* Interactive Tooltip */}
      {hoveredBoot && (
        <div className="pointer-events-none absolute top-2 right-2 z-10 w-60 rounded-xl border border-slate-200 bg-white/95 p-3 text-xs shadow-lg backdrop-blur dark:border-slate-700 dark:bg-slate-900/95">
          <div className="mb-1.5 flex items-center justify-between gap-2">
            <span className="font-semibold text-slate-900 dark:text-white">
              {formatDateTime(hoveredBoot.boot_start_utc, lang)}
            </span>
            <span className="rounded bg-slate-100 px-1.5 py-0.5 text-[10px] font-medium text-slate-600 dark:bg-slate-800 dark:text-slate-300">
              {hoveredBoot.boot_type === 'cold'
                ? t(lang, 'bootCold')
                : hoveredBoot.boot_type === 'fast_startup'
                  ? t(lang, 'bootFastStartup')
                  : t(lang, 'bootUnknown')}
            </span>
          </div>
          <div className="space-y-1 tabular-nums text-slate-600 dark:text-slate-300">
            <div className="flex justify-between">
              <span>{t(lang, 'trendTooltipTotal')}</span>
              <span className="font-semibold text-slate-900 dark:text-white">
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
        <div className="pointer-events-none absolute top-2 right-2 z-10 w-64 rounded-xl border border-amber-200 bg-amber-50/95 p-3 text-xs shadow-lg backdrop-blur dark:border-amber-800 dark:bg-amber-950/95">
          <div className="mb-1 flex items-center justify-between">
            <span className="font-semibold text-amber-900 dark:text-amber-100">
              {t(lang, 'trendBaselineMarker')}
            </span>
            <span className="text-[10px] text-amber-700 dark:text-amber-300">
              {formatDayLabel(hoveredBaseline.changed_at_utc)}
            </span>
          </div>
          <div className="font-medium text-slate-900 dark:text-white">
            {hoveredBaseline.startup_item_name}
          </div>
          <div className="mt-0.5 text-slate-600 dark:text-slate-300">
            {hoveredBaseline.previous_state} → {hoveredBaseline.new_state}
          </div>
          <div className="mt-1.5 text-[11px] font-medium text-amber-700 dark:text-amber-300">
            {t(lang, 'trendBaselineClickHint')}
          </div>
        </div>
      )}
    </div>
  );
}
