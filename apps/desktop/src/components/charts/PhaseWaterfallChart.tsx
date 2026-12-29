import { useMemo, useState } from 'react';
import { t, type Lang, type TranslationKeys } from '../../i18n';
import type { BootRecord } from '../../types/boottime';
import { buildPhaseWaterfall, formatDuration } from '../../utils/format';

interface PhaseWaterfallChartProps {
  boot: BootRecord;
  lang: Lang;
}

const PHASE_COLORS: Record<string, string> = {
  firmware_ms: 'bg-slate-400 dark:bg-slate-500',
  kernel_init_ms: 'bg-indigo-500',
  driver_init_ms: 'bg-violet-500',
  devices_init_ms: 'bg-blue-500',
  prefetch_init_ms: 'bg-cyan-500',
  smss_init_ms: 'bg-teal-500',
  winlogon_init_ms: 'bg-emerald-500',
  explorer_init_ms: 'bg-amber-500',
  shell_startup_ms: 'bg-orange-500',
  main_path_ms: 'bg-teal-600 dark:bg-teal-500',
  user_logon_wait_ms: 'bg-slate-300 dark:bg-slate-600',
  post_boot_ms: 'bg-sky-500',
  total_ms: 'bg-slate-800 dark:bg-slate-200',
};

export function PhaseWaterfallChart({ boot, lang }: PhaseWaterfallChartProps) {
  const [hoveredPhase, setHoveredPhase] = useState<string | null>(null);
  const entries = useMemo(() => buildPhaseWaterfall(boot), [boot]);

  const maxSpan = Math.max(
    boot.phases.total_ms,
    boot.firmware_ms ?? 0,
    boot.phases.main_path_ms + boot.phases.post_boot_ms,
    1,
  );

  const axisTicks = [0, 0.25, 0.5, 0.75, 1];

  return (
    <div className="space-y-1.5">
      {/* Header Scale */}
      <div className="grid grid-cols-[180px_1fr_84px] items-center gap-3 pb-1 text-[10px] font-medium text-slate-400 sm:grid-cols-[210px_1fr_92px] dark:text-slate-500">
        <span className="uppercase tracking-wide">{t(lang, 'phaseDuration')}</span>
        <div className="relative h-4">
          {axisTicks.map((ratio) => (
            <span
              key={ratio}
              style={{ left: `${ratio * 100}%` }}
              className={`absolute top-0 tabular-nums ${
                ratio === 0 ? '' : ratio === 1 ? '-translate-x-full' : '-translate-x-1/2'
              }`}
            >
              {`${((maxSpan * ratio) / 1000).toFixed(1)}s`}
            </span>
          ))}
        </div>
        <span className="text-right uppercase tracking-wide">{t(lang, 'phaseShare')}</span>
      </div>

      {/* Rows */}
      <div className="divide-y divide-slate-100 rounded-xl border border-slate-200/80 bg-white dark:divide-slate-800/80 dark:border-slate-800 dark:bg-slate-900/60">
        {entries.map((entry) => {
          const labelKey = `phase_${entry.phase}` as TranslationKeys;
          const localizedLabel = t(lang, labelKey) ?? entry.label;
          const duration = entry.duration_ms;
          const offset = entry.start_offset_ms ?? 0;
          const leftPct = entry.start_offset_ms !== null ? (offset / maxSpan) * 100 : 0;
          const widthPct = duration !== null ? Math.max(0.8, (duration / maxSpan) * 100) : 0;
          const sharePct =
            duration !== null && boot.phases.total_ms > 0
              ? (duration / boot.phases.total_ms) * 100
              : null;
          const isHovered = hoveredPhase === entry.phase;

          return (
            <div
              key={entry.phase}
              onMouseEnter={() => setHoveredPhase(entry.phase)}
              onMouseLeave={() => setHoveredPhase(null)}
              className={`grid grid-cols-[180px_1fr_84px] items-center gap-3 px-3 py-2 text-xs transition sm:grid-cols-[210px_1fr_92px] ${
                entry.is_summary ? 'bg-slate-50/70 font-medium dark:bg-slate-800/40' : ''
              } ${isHovered ? 'bg-teal-50/50 dark:bg-teal-950/25' : ''}`}
            >
              <div className="min-w-0">
                <div className="truncate text-slate-800 dark:text-slate-100">
                  {localizedLabel}
                </div>
                {entry.is_firmware && (
                  <div className="text-[10px] text-slate-400 dark:text-slate-500">
                    {t(lang, 'phaseFirmwareNote')}
                  </div>
                )}
              </div>

              <div className="relative h-5 rounded bg-slate-100/80 dark:bg-slate-800/80">
                {/* Faint grid ticks */}
                {axisTicks.slice(1, 4).map((ratio) => (
                  <div
                    key={ratio}
                    style={{ left: `${ratio * 100}%` }}
                    className="absolute inset-y-0 w-px bg-slate-200/70 dark:bg-slate-700/60"
                  />
                ))}

                {duration !== null ? (
                  <div
                    style={{
                      left: `${Math.min(99, leftPct)}%`,
                      width: `${Math.min(100 - leftPct, widthPct)}%`,
                    }}
                    className={`absolute top-1 bottom-1 rounded ${
                      PHASE_COLORS[entry.phase] ?? 'bg-teal-500'
                    } ${entry.is_firmware ? 'opacity-80 ring-1 ring-inset ring-white/40' : ''} transition-all`}
                    title={`${localizedLabel}: ${formatDuration(duration)}${
                      entry.start_offset_ms !== null
                        ? ` (${t(lang, 'phaseOffset')}: ${formatDuration(entry.start_offset_ms)})`
                        : ''
                    }`}
                  />
                ) : (
                  <span className="absolute inset-y-0 left-2 flex items-center text-[10px] text-slate-400 italic">
                    {t(lang, 'phaseMissing')}
                  </span>
                )}
              </div>

              <div className="text-right tabular-nums">
                <div className="font-medium text-slate-900 dark:text-slate-100">
                  {formatDuration(duration)}
                </div>
                <div className="text-[10px] text-slate-400 dark:text-slate-500">
                  {entry.is_firmware
                    ? '—'
                    : sharePct !== null
                      ? `${sharePct.toFixed(1)}%`
                      : '—'}
                </div>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
