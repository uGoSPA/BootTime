import { t, type Lang, type TranslationKeys } from '../../i18n';
import type { PhaseDelta } from '../../types/boottime';
import { formatDuration, formatSignedDuration, formatSignedPct } from '../../utils/format';

interface PhaseDeltaChartProps {
  deltas: PhaseDelta[];
  lang: Lang;
}

export function PhaseDeltaChart({ deltas, lang }: PhaseDeltaChartProps) {
  const maxAbs = Math.max(
    500,
    ...deltas.map((d) => Math.abs(d.delta_ms)),
  );

  return (
    <div className="space-y-1">
      <div className="mb-2 flex items-center justify-between text-xs text-slate-500 dark:text-slate-400">
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-sm bg-emerald-500" />
          {t(lang, 'compareFaster')} (−ms)
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-sm bg-rose-500" />
          {t(lang, 'compareSlower')} (+ms)
        </span>
      </div>

      <div className="divide-y divide-slate-100 rounded-xl border border-slate-200/80 bg-white dark:divide-slate-800/80 dark:border-slate-800 dark:bg-slate-900/60">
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
              className={`grid grid-cols-[170px_1fr_140px] items-center gap-3 px-3 py-2 text-xs sm:grid-cols-[200px_1fr_200px] ${
                isSummary ? 'bg-slate-50/70 font-medium dark:bg-slate-800/40' : ''
              }`}
            >
              <div className="min-w-0 truncate text-slate-800 dark:text-slate-100">{label}</div>

              {/* Diverging bar around 50% */}
              <div className="relative h-5 rounded bg-slate-100/80 dark:bg-slate-800/80">
                <div className="absolute inset-y-0 left-1/2 w-px bg-slate-300 dark:bg-slate-600" />
                {isFaster && (
                  <div
                    style={{
                      right: '50%',
                      width: `${Math.max(1, barPct)}%`,
                    }}
                    className="absolute top-1 bottom-1 rounded-l bg-emerald-500"
                    title={`${label}: ${formatSignedDuration(d.delta_ms)} (${formatSignedPct(d.delta_pct)})`}
                  />
                )}
                {isSlower && (
                  <div
                    style={{
                      left: '50%',
                      width: `${Math.max(1, barPct)}%`,
                    }}
                    className="absolute top-1 bottom-1 rounded-r bg-rose-500"
                    title={`${label}: ${formatSignedDuration(d.delta_ms)} (${formatSignedPct(d.delta_pct)})`}
                  />
                )}
              </div>

              <div className="flex items-center justify-end gap-2 tabular-nums">
                <span className="hidden text-slate-400 sm:inline dark:text-slate-500">
                  {formatDuration(d.before_ms)} → {formatDuration(d.after_ms)}
                </span>
                <span
                  className={`min-w-[64px] text-right font-semibold ${
                    isFaster
                      ? 'text-emerald-600 dark:text-emerald-400'
                      : isSlower
                        ? 'text-rose-600 dark:text-rose-400'
                        : 'text-slate-500 dark:text-slate-400'
                  }`}
                >
                  {formatSignedDuration(d.delta_ms)}
                </span>
                <span className="hidden min-w-[46px] text-right text-[11px] text-slate-500 sm:inline dark:text-slate-400">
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
