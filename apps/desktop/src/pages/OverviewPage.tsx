import React, { useMemo, useState } from 'react';
import {
  AlertTriangle,
  ArrowRight,
  Clock,
  Cpu,
  Database,
  GitCompareArrows,
  Layers,
  ShieldAlert,
  Timer,
} from 'lucide-react';
import { BootTrendChart } from '../components/charts/BootTrendChart';
import { BootTypeBadge, SlowdownKindBadge } from '../components/ui/Badges';
import { t, type Lang } from '../i18n';
import type {
  BootOverviewDto,
  BootRecord,
  ChangeBaseline,
  SlowdownRankingEntry,
} from '../types/boottime';
import { formatDateTime, formatDuration, formatSeconds } from '../utils/format';

interface OverviewPageProps {
  overview: BootOverviewDto;
  boots: BootRecord[];
  baselines: ChangeBaseline[];
  ranking: SlowdownRankingEntry[];
  lang: Lang;
  grantingAcl: boolean;
  onGrantAcl: () => void;
  onJumpToBaselineCompare: (baselineId: string) => void;
  onJumpToBootDetail: (bootId: string) => void;
  onJumpToStartupItem: (itemId: string) => void;
}

export function OverviewPage({
  overview,
  boots,
  baselines,
  ranking,
  lang,
  grantingAcl,
  onGrantAcl,
  onJumpToBaselineCompare,
  onJumpToBootDetail,
  onJumpToStartupItem,
}: OverviewPageProps) {
  const [trendWindow, setTrendWindow] = useState<'7' | '12' | 'all'>('12');

  const visibleBoots = useMemo(() => {
    const desc = [...boots].sort(
      (a, b) => new Date(b.boot_start_utc).getTime() - new Date(a.boot_start_utc).getTime(),
    );
    if (trendWindow === '7') return desc.slice(0, 7);
    if (trendWindow === '12') return desc.slice(0, 12);
    return desc;
  }, [boots, trendWindow]);

  const latestBoot = overview.latest_boot;

  return (
    <div className="space-y-6">
      {/* Header */}
      <header className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight text-slate-900 dark:text-white">
            {t(lang, 'overviewTitle')}
          </h1>
          <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
            {t(lang, 'overviewSubtitle')}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {overview.pending_current_boot ? (
            <span className="inline-flex items-center gap-1.5 rounded-full border border-amber-200 bg-amber-50 px-3 py-1 text-xs font-medium text-amber-800 dark:border-amber-800/70 dark:bg-amber-950/60 dark:text-amber-300">
              <Clock className="h-3.5 w-3.5" />
              {t(lang, 'pendingBadge')}
            </span>
          ) : (
            <span className="inline-flex items-center gap-1.5 rounded-full border border-emerald-200 bg-emerald-50 px-3 py-1 text-xs font-medium text-emerald-700 dark:border-emerald-800/70 dark:bg-emerald-950/60 dark:text-emerald-300">
              {t(lang, 'recordedBadge')}
            </span>
          )}
          {latestBoot && <BootTypeBadge type={latestBoot.boot_type} lang={lang} />}
        </div>
      </header>

      {/* Missing Event Log ACL Banner */}
      {overview.acl.state === 'not_granted' && (
        <section
          role="alert"
          className="flex flex-col gap-3 rounded-2xl border border-amber-300/80 bg-amber-50/90 p-4 shadow-xs sm:flex-row sm:items-center sm:justify-between dark:border-amber-700/70 dark:bg-amber-950/40"
        >
          <div className="flex items-start gap-3">
            <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-amber-100 text-amber-700 dark:bg-amber-900/60 dark:text-amber-300">
              <ShieldAlert className="h-5 w-5" />
            </div>
            <div>
              <h2 className="text-sm font-semibold text-amber-950 dark:text-amber-100">
                {t(lang, 'aclBannerTitle')}
              </h2>
              <p className="mt-0.5 text-xs leading-relaxed text-amber-800/90 dark:text-amber-200/85">
                {t(lang, 'aclBannerBody')}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onGrantAcl}
            disabled={grantingAcl}
            className="inline-flex shrink-0 items-center justify-center gap-1.5 rounded-xl bg-amber-600 px-4 py-2 text-xs font-semibold text-white shadow-xs transition hover:bg-amber-700 disabled:opacity-60"
          >
            {grantingAcl ? t(lang, 'aclGranting') : t(lang, 'aclGrantBtn')}
          </button>
        </section>
      )}

      {/* Pending current boot note */}
      {overview.pending_current_boot && (
        <div className="flex items-center gap-2.5 rounded-xl border border-slate-200/80 bg-white/80 px-4 py-2.5 text-xs text-slate-600 dark:border-slate-800 dark:bg-slate-900/60 dark:text-slate-300">
          <AlertTriangle className="h-4 w-4 shrink-0 text-amber-500" />
          <span>{t(lang, 'pendingBanner')}</span>
        </div>
      )}

      {/* Summary KPI Cards */}
      <section className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-5">
        <KpiCard
          icon={Clock}
          label={t(lang, 'kpiCurrentBoot')}
          value={
            overview.current_boot
              ? formatDateTime(overview.current_boot.last_boot_utc, lang)
              : '—'
          }
          hint={t(lang, 'kpiCurrentBootHint')}
          compactValue
        />
        <KpiCard
          icon={Cpu}
          label={t(lang, 'kpiFirmware')}
          value={formatSeconds(overview.firmware_ms ?? latestBoot?.firmware_ms, lang)}
          hint={t(lang, 'kpiFirmwareHint')}
          accent="indigo"
        />
        <KpiCard
          icon={Timer}
          label={t(lang, 'kpiTotalLatest')}
          value={formatSeconds(latestBoot?.phases.total_ms, lang)}
          hint={
            latestBoot
              ? `${formatDuration(latestBoot.phases.main_path_ms)} + ${formatDuration(latestBoot.phases.post_boot_ms)}`
              : t(lang, 'kpiTotalLatestHint')
          }
          accent="teal"
        />
        <KpiCard
          icon={Layers}
          label={t(lang, 'kpiStartupApps')}
          value={latestBoot ? String(latestBoot.startup_apps_count) : '—'}
          hint={t(lang, 'kpiStartupAppsHint')}
          accent="sky"
        />
        <KpiCard
          icon={Database}
          label={t(lang, 'kpiHistoryCoverage')}
          value={String(overview.stats.boot_count)}
          hint={`${t(lang, 'kpiHistoryBoots')} · ${overview.stats.baseline_count} ${t(lang, 'kpiHistoryBaselines')}`}
          accent="amber"
        />
      </section>

      {/* Boot Trend Stacked Bar Chart */}
      <section className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
        <div className="mb-4 flex flex-wrap items-start justify-between gap-3">
          <div>
            <h2 className="text-base font-semibold text-slate-900 dark:text-white">
              {t(lang, 'trendTitle')}
            </h2>
            <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
              {t(lang, 'trendSubtitle')}
            </p>
          </div>
          <div className="inline-flex rounded-lg border border-slate-200 bg-slate-50 p-0.5 text-xs dark:border-slate-700 dark:bg-slate-800">
            {(
              [
                ['7', t(lang, 'trendWindow7')],
                ['12', t(lang, 'trendWindow12')],
                ['all', t(lang, 'trendWindowAll')],
              ] as const
            ).map(([key, label]) => (
              <button
                key={key}
                type="button"
                onClick={() => setTrendWindow(key)}
                className={`rounded-md px-2.5 py-1 font-medium transition ${
                  trendWindow === key
                    ? 'bg-white text-slate-900 shadow-xs dark:bg-slate-700 dark:text-white'
                    : 'text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-100'
                }`}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        <BootTrendChart
          boots={visibleBoots}
          baselines={baselines}
          lang={lang}
          onSelectBaseline={onJumpToBaselineCompare}
          onSelectBoot={onJumpToBootDetail}
        />

        {/* Quick Baseline Chips */}
        <div className="mt-5 border-t border-slate-100 pt-4 dark:border-slate-800">
          <div className="mb-2 flex items-center gap-1.5 text-xs font-semibold text-slate-700 dark:text-slate-300">
            <GitCompareArrows className="h-3.5 w-3.5 text-amber-500" />
            {t(lang, 'baselinesTitle')}
          </div>
          {baselines.length === 0 ? (
            <p className="text-xs text-slate-500 dark:text-slate-400">
              {t(lang, 'baselinesEmpty')}
            </p>
          ) : (
            <div className="flex flex-wrap gap-2">
              {baselines.slice(0, 6).map((bl) => (
                <button
                  key={bl.id}
                  type="button"
                  onClick={() => onJumpToBaselineCompare(bl.id)}
                  className="group inline-flex items-center gap-2 rounded-lg border border-amber-200/80 bg-amber-50/70 px-3 py-1.5 text-xs text-amber-900 transition hover:border-amber-300 hover:bg-amber-100/80 dark:border-amber-800/60 dark:bg-amber-950/35 dark:text-amber-200 dark:hover:bg-amber-900/40"
                >
                  <span className="font-semibold">{bl.startup_item_name}</span>
                  <span className="text-amber-700/80 dark:text-amber-300/80">
                    {bl.new_state === 'disabled'
                      ? t(lang, 'baselineActionDisabled')
                      : t(lang, 'baselineActionEnabled')}
                  </span>
                  <span className="inline-flex items-center gap-0.5 font-medium text-amber-800 group-hover:underline dark:text-amber-300">
                    {t(lang, 'baselineCompareBtn')}
                    <ArrowRight className="h-3 w-3" />
                  </span>
                </button>
              ))}
            </div>
          )}
        </div>
      </section>

      {/* Top Slowdown Ranking Table */}
      <section className="rounded-2xl border border-slate-200/80 bg-white shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
        <div className="border-b border-slate-100 px-5 py-4 dark:border-slate-800">
          <h2 className="text-base font-semibold text-slate-900 dark:text-white">
            {t(lang, 'rankingTitle')}
          </h2>
          <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
            {t(lang, 'rankingSubtitle')}
          </p>
        </div>

        {ranking.length === 0 ? (
          <div className="px-5 py-8 text-center text-sm text-slate-500 dark:text-slate-400">
            {t(lang, 'noRankingData')}
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead className="bg-slate-50/80 text-xs font-medium text-slate-500 dark:bg-slate-800/50 dark:text-slate-400">
                <tr>
                  <th className="px-5 py-2.5">{t(lang, 'colItem')}</th>
                  <th className="px-4 py-2.5">{t(lang, 'colKind')}</th>
                  <th className="px-4 py-2.5 text-right">{t(lang, 'colOccurrences')}</th>
                  <th className="px-4 py-2.5 text-right">{t(lang, 'colAvgDelay')}</th>
                  <th className="px-4 py-2.5 text-right">{t(lang, 'colMaxDelay')}</th>
                  <th className="px-4 py-2.5 text-right">{t(lang, 'colAvgTotal')}</th>
                  <th className="px-5 py-2.5 text-right">{t(lang, 'colLinked')}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100 dark:divide-slate-800/80">
                {ranking.map((entry) => (
                  <tr
                    key={entry.key}
                    className="transition hover:bg-slate-50/70 dark:hover:bg-slate-800/40"
                  >
                    <td className="px-5 py-3 font-medium text-slate-900 dark:text-slate-100">
                      {entry.display_name}
                    </td>
                    <td className="px-4 py-3">
                      <SlowdownKindBadge kind={entry.kind} lang={lang} />
                    </td>
                    <td className="px-4 py-3 text-right tabular-nums text-slate-600 dark:text-slate-300">
                      {entry.occurrences}/{entry.total_boots_sampled}
                    </td>
                    <td className="px-4 py-3 text-right font-semibold tabular-nums text-rose-600 dark:text-rose-400">
                      {formatDuration(entry.avg_degradation_ms)}
                    </td>
                    <td className="px-4 py-3 text-right tabular-nums text-slate-600 dark:text-slate-300">
                      {formatDuration(entry.max_degradation_ms)}
                    </td>
                    <td className="px-4 py-3 text-right tabular-nums text-slate-600 dark:text-slate-300">
                      {formatDuration(entry.avg_total_ms)}
                    </td>
                    <td className="px-5 py-3 text-right">
                      {entry.linked_startup_item_id ? (
                        <button
                          type="button"
                          onClick={() => onJumpToStartupItem(entry.linked_startup_item_id!)}
                          className="inline-flex items-center gap-1 rounded-full border border-teal-200 bg-teal-50 px-2.5 py-0.5 text-xs font-medium text-teal-700 transition hover:bg-teal-100 dark:border-teal-800/60 dark:bg-teal-950/50 dark:text-teal-300 dark:hover:bg-teal-900/60"
                        >
                          {t(lang, 'linkedBadge')}
                          <ArrowRight className="h-3 w-3" />
                        </button>
                      ) : (
                        <span className="text-xs text-slate-400">—</span>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}

function KpiCard({
  icon: Icon,
  label,
  value,
  hint,
  accent = 'slate',
  compactValue,
}: {
  icon: React.ComponentType<{ className?: string }>;
  label: string;
  value: string;
  hint: string;
  accent?: 'slate' | 'teal' | 'indigo' | 'sky' | 'amber';
  compactValue?: boolean;
}) {
  const iconColors: Record<string, string> = {
    slate: 'bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300',
    teal: 'bg-teal-50 text-teal-600 dark:bg-teal-950/60 dark:text-teal-400',
    indigo: 'bg-indigo-50 text-indigo-600 dark:bg-indigo-950/60 dark:text-indigo-400',
    sky: 'bg-sky-50 text-sky-600 dark:bg-sky-950/60 dark:text-sky-400',
    amber: 'bg-amber-50 text-amber-600 dark:bg-amber-950/60 dark:text-amber-400',
  };

  return (
    <div className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
      <div className="flex items-center justify-between gap-2">
        <span
          title={label}
          className="truncate text-xs font-medium text-slate-500 dark:text-slate-400"
        >
          {label}
        </span>
        <span
          className={`flex h-7 w-7 shrink-0 items-center justify-center rounded-lg ${iconColors[accent]}`}
        >
          <Icon className="h-3.5 w-3.5" />
        </span>
      </div>
      <div
        className={`mt-2.5 font-semibold tracking-tight tabular-nums text-slate-900 dark:text-white ${
          compactValue ? 'text-base leading-snug' : 'text-2xl'
        }`}
      >
        {value}
      </div>
      <p title={hint} className="mt-1 truncate text-[11px] text-slate-400 dark:text-slate-500">
        {hint}
      </p>
    </div>
  );
}
