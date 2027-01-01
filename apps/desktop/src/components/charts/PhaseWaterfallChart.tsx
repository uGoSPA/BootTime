import { useMemo, useState } from 'react';
import { t, type Lang, type TranslationKeys } from '../../i18n';
import type { BootRecord } from '../../types/boottime';
import { buildPhaseWaterfall, formatDuration } from '../../utils/format';

interface PhaseWaterfallChartProps {
  boot: BootRecord;
  lang: Lang;
}

const PHASE_COLORS: Record<string, string> = {
  firmware_ms: '#8e92a0',
  hiber_read_ms: '#0ea5e9',
  kernel_init_ms: '#3a6fd6',
  driver_init_ms: '#6a52ec',
  devices_init_ms: 'var(--win-chart-main)',
  prefetch_init_ms: 'var(--win-chart-post)',
  smss_init_ms: '#0f7b0f',
  winlogon_init_ms: '#1f9d55',
  explorer_init_ms: '#c27a00',
  shell_startup_ms: '#d97706',
  main_path_ms: 'var(--win-chart-main)',
  user_logon_wait_ms: '#7c8090',
  post_boot_ms: 'var(--win-chart-post)',
  total_ms: 'var(--win-ink)',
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
      <div className="grid grid-cols-[180px_1fr_110px] items-center gap-3 pb-1 text-[10.5px] font-medium text-[var(--win-ink-2)] sm:grid-cols-[210px_1fr_120px]">
        <span>{t(lang, 'colItem')}</span>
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
        <span className="whitespace-nowrap text-right">
          {t(lang, 'phaseDuration')} / %
        </span>
      </div>

      {/* Rows */}
      <div className="divide-y divide-[var(--win-stroke)] overflow-hidden rounded-md border border-[var(--win-stroke)] bg-[var(--win-card)]">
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
              className={`grid grid-cols-[180px_1fr_110px] items-center gap-3 px-3 py-2 text-[12px] transition sm:grid-cols-[210px_1fr_120px] ${
                entry.is_summary ? 'bg-[var(--win-layer-subtle)] font-medium' : ''
              } ${isHovered ? 'bg-[var(--win-accent-subtle)]' : ''}`}
            >
              <div className="min-w-0">
                <div className="truncate text-[var(--win-ink)]">{localizedLabel}</div>
                {entry.is_firmware && (
                  <div className="text-[10.5px] text-[var(--win-ink-3)]">
                    {t(lang, 'phaseFirmwareNote')}
                  </div>
                )}
              </div>

              <div className="relative h-[18px] rounded-[3px] bg-[var(--win-layer-subtle)]">
                {axisTicks.slice(1, 4).map((ratio) => (
                  <div
                    key={ratio}
                    style={{ left: `${ratio * 100}%` }}
                    className="absolute inset-y-0 w-px bg-[var(--win-stroke)]"
                  />
                ))}

                {duration !== null ? (
                  <div
                    style={{
                      left: `${Math.min(99, leftPct)}%`,
                      width: `${Math.min(100 - leftPct, widthPct)}%`,
                      backgroundColor: PHASE_COLORS[entry.phase] ?? 'var(--win-accent)',
                    }}
                    className={`absolute top-[3px] bottom-[3px] rounded-[2px] transition-all ${
                      entry.is_firmware ? 'opacity-75' : ''
                    }`}
                    title={`${localizedLabel}: ${formatDuration(duration)}${
                      entry.start_offset_ms !== null
                        ? ` (${t(lang, 'phaseOffset')}: ${formatDuration(entry.start_offset_ms)})`
                        : ''
                    }`}
                  />
                ) : (
                  <span className="absolute inset-y-0 left-2 flex items-center text-[10.5px] text-[var(--win-ink-3)] italic">
                    {t(lang, 'phaseMissing')}
                  </span>
                )}
              </div>

              <div className="text-right tabular-nums">
                <div className="font-medium text-[var(--win-ink)]">{formatDuration(duration)}</div>
                <div className="text-[10.5px] text-[var(--win-ink-3)]">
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
