import { t, type Lang, type TranslationKeys } from '../../i18n';
import type { PhaseDelta } from '../../types/boottime';
import { formatDuration, formatSignedDuration, formatSignedPct } from '../../utils/format';

interface PhaseDeltaChartProps {
  deltas: PhaseDelta[];
  lang: Lang;
}

export function PhaseDeltaChart({ deltas, lang }: PhaseDeltaChartProps) {
  const maxAbs = Math.max(500, ...deltas.map((d) => Math.abs(d.delta_ms)));

  return (
    <div className="space-y-1.5">
      <div className="mb-2 flex items-center justify-between text-[11.5px] text-[var(--win-ink-2)]">
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-[2px] bg-[var(--win-success)]" />
          {t(lang, 'compareFaster')} (−ms)
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-[2px] bg-[var(--win-danger)]" />
          {t(lang, 'compareSlower')} (+ms)
        </span>
      </div>

      <div className="divide-y divide-[var(--win-stroke)] overflow-hidden rounded-md border border-[var(--win-stroke)] bg-[var(--win-card)]">
        {deltas.map((d) => {
          const isSummary =
            d.phase === 'main_path_ms' || d.phase === 'post_boot_ms' || d.phase === 'total_ms';
          const label = t(lang, `phase_${d.phase}` as TranslationKeys);
          const barPct = Math.min(48, (Math.abs(d.delta_ms) / maxAbs) * 48);
          const isFaster = d.delta_ms < 0;
          const isSlower = d.delta_ms > 0;

          return (
            <div
              key={d.phase}
              className={`win-row-hover grid grid-cols-[170px_1fr_140px] items-center gap-3 px-3 py-2 text-[12px] sm:grid-cols-[195px_1fr_240px] ${
                isSummary ? 'bg-[var(--win-layer-subtle)] font-medium' : ''
              }`}
            >
              <div className="min-w-0 truncate text-[var(--win-ink)]">{label}</div>

              {/* Diverging bar around 50% */}
              <div className="relative h-[18px] rounded-[3px] bg-[var(--win-layer-subtle)]">
                <div className="absolute inset-y-0 left-1/2 w-px bg-[var(--win-stroke-strong)]" />
                {isFaster && (
                  <div
                    style={{
                      right: '50%',
                      width: `${Math.max(1, barPct)}%`,
                    }}
                    className="win-chart-bar absolute top-[3px] bottom-[3px] rounded-l-[2px] bg-[var(--win-success)]"
                    title={`${label}: ${formatSignedDuration(d.delta_ms)} (${formatSignedPct(d.delta_pct)})`}
                  />
                )}
                {isSlower && (
                  <div
                    style={{
                      left: '50%',
                      width: `${Math.max(1, barPct)}%`,
                    }}
                    className="win-chart-bar absolute top-[3px] bottom-[3px] rounded-r-[2px] bg-[var(--win-danger)]"
                    title={`${label}: ${formatSignedDuration(d.delta_ms)} (${formatSignedPct(d.delta_pct)})`}
                  />
                )}
              </div>

              <div className="flex items-center justify-end gap-2 tabular-nums">
                <span className="hidden whitespace-nowrap text-[var(--win-ink-3)] sm:inline">
                  {formatDuration(d.before_ms)} → {formatDuration(d.after_ms)}
                </span>
                <span
                  className={`min-w-[60px] whitespace-nowrap text-right font-semibold ${
                    isFaster
                      ? 'text-[var(--win-success)]'
                      : isSlower
                        ? 'text-[var(--win-danger)]'
                        : 'text-[var(--win-ink-2)]'
                  }`}
                >
                  {formatSignedDuration(d.delta_ms)}
                </span>
                <span className="hidden min-w-[46px] text-right text-[11px] text-[var(--win-ink-2)] sm:inline">
                  {formatSignedPct(d.delta_pct)}
                </span>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
