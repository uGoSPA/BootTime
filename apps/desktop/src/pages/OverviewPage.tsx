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
import { BootTypeBadge, bootTypeLabel, SlowdownKindBadge } from '../components/ui/Badges';
import { SegmentedControl } from '../components/ui/SegmentedControl';
import { t, type Lang } from '../i18n';
import type {
  BootOverviewDto,
  BootRecord,
  BootType,
  ChangeBaseline,
  SlowdownRankingEntry,
} from '../types/boottime';
import {
  countBootsByType,
  filterAndSliceTrendBoots,
  getAvailableBootTypes,
  toggleBootTypeFilter,
  type TrendWindow,
} from '../utils/bootTrendFilter';
import { formatDateTime, formatDuration, formatSeconds } from '../utils/format';

const BOOT_TYPE_DOT_COLOR: Record<BootType, string> = {
  cold: 'var(--win-accent)',
  fast_startup: 'var(--win-chart-post)',
  hibernate: 'var(--win-warning)',
  unknown: 'var(--win-ink-3)',
};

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
  const [trendWindow, setTrendWindow] = useState<TrendWindow>('12');
  const [selectedBootTypes, setSelectedBootTypes] = useState<BootType[]>([]);

  const availableBootTypes = useMemo(() => getAvailableBootTypes(boots), [boots]);
  const bootTypeCounts = useMemo(() => countBootsByType(boots), [boots]);
  const visibleBoots = useMemo(
    () => filterAndSliceTrendBoots(boots, selectedBootTypes, trendWindow),
    [boots, selectedBootTypes, trendWindow],
  );
  const isBootTypeFiltered = selectedBootTypes.length > 0;

  const latestBoot = overview.latest_boot;

  return (
    <div className="space-y-5">
      {/* Page Header */}
      <header className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-[24px] leading-tight font-semibold tracking-tight text-[var(--win-ink)]">
            {t(lang, 'overviewTitle')}
          </h1>
          <p className="mt-1 text-[13px] text-[var(--win-ink-2)]">
            {t(lang, 'overviewSubtitle')}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2 pt-0.5">
          {overview.pending_current_boot ? (
            <span className="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] px-2.5 py-1 text-[11.5px] font-medium text-[var(--win-warning)]">
              <Clock className="h-3.5 w-3.5" />
              {t(lang, 'pendingBadge')}
            </span>
          ) : (
            <span className="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] px-2.5 py-1 text-[11.5px] font-medium text-[var(--win-success)]">
              {t(lang, 'recordedBadge')}
            </span>
          )}
          {latestBoot && <BootTypeBadge type={latestBoot.boot_type} lang={lang} />}
        </div>
      </header>

      {/* WinUI 3 InfoBar: Missing Event Log ACL */}
      {overview.acl.state === 'not_granted' && (
        <section
          role="alert"
          className="flex flex-col gap-3 rounded-lg border border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] px-4 py-3 sm:flex-row sm:items-center sm:justify-between"
        >
          <div className="flex items-start gap-3">
            <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0 text-[var(--win-warning)]" />
            <div className="min-w-0">
              <h2 className="text-[13px] font-semibold text-[var(--win-ink)]">
                {t(lang, 'aclBannerTitle')}
              </h2>
              <p className="mt-0.5 text-[12px] leading-relaxed text-[var(--win-ink-2)]">
                {t(lang, 'aclBannerBody')}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onGrantAcl}
            disabled={grantingAcl}
            className="win-btn-accent inline-flex shrink-0 items-center justify-center gap-1.5 px-3.5 py-1.5 text-[12px] font-medium disabled:opacity-60"
          >
            {grantingAcl ? t(lang, 'aclGranting') : t(lang, 'aclGrantBtn')}
          </button>
        </section>
      )}

      {/* Pending current boot InfoBar */}
      {overview.pending_current_boot && (
        <div className="flex items-center gap-2.5 rounded-lg border border-[var(--win-stroke)] bg-[var(--win-card)] px-3.5 py-2.5 text-[12px] text-[var(--win-ink-2)]">
          <AlertTriangle className="h-4 w-4 shrink-0 text-[var(--win-warning)]" />
          <span>{t(lang, 'pendingBanner')}</span>
        </div>
      )}

      {/* Summary KPI Cards */}
      <section className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-5">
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
          accentValue
        />
        <KpiCard
          icon={Layers}
          label={t(lang, 'kpiStartupApps')}
          value={latestBoot ? String(latestBoot.startup_apps_count) : '—'}
          hint={t(lang, 'kpiStartupAppsHint')}
        />
        <KpiCard
          icon={Database}
          label={t(lang, 'kpiHistoryCoverage')}
          value={String(overview.stats.boot_count)}
          hint={`${t(lang, 'kpiHistoryBoots')} · ${overview.stats.baseline_count} ${t(lang, 'kpiHistoryBaselines')}`}
        />
      </section>

      {/* Boot Trend Stacked Bar Chart */}
      <section className="win-card p-5">
        <div className="mb-3 flex flex-wrap items-start justify-between gap-3">
          <div>
            <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
              {t(lang, 'trendTitle')}
            </h2>
            <p className="mt-0.5 text-[12px] text-[var(--win-ink-2)]">
              {t(lang, 'trendSubtitle')}
            </p>
          </div>
          <SegmentedControl
            ariaLabel={t(lang, 'trendTitle')}
            size="sm"
            value={trendWindow}
            onChange={setTrendWindow}
            options={[
              { value: '7', label: t(lang, 'trendWindow7') },
              { value: '12', label: t(lang, 'trendWindow12') },
              { value: 'all', label: t(lang, 'trendWindowAll') },
            ]}
          />
        </div>

        {/* Multi-select Boot Type Filter (#24) */}
        <div
          role="group"
          aria-label={t(lang, 'trendFilterLabel')}
          data-trend-filter-bar="true"
          className="mb-3.5 flex flex-wrap items-center gap-1.5"
        >
          <span className="mr-1 text-[11px] font-medium text-[var(--win-ink-3)]">
            {t(lang, 'trendFilterLabel')}
          </span>
          <button
            type="button"
            data-trend-filter-type="all"
            aria-pressed={!isBootTypeFiltered}
            onClick={() => setSelectedBootTypes([])}
            className={`inline-flex cursor-pointer items-center gap-1.5 rounded-full border px-2.5 py-1 text-[11.5px] font-medium transition ${
              !isBootTypeFiltered
                ? 'border-[var(--win-accent-stroke)] bg-[var(--win-accent-subtle)] text-[var(--win-accent)]'
                : 'border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] text-[var(--win-ink-2)] hover:text-[var(--win-ink)]'
            }`}
          >
            <span>{t(lang, 'trendFilterAll')}</span>
            <span className="font-mono text-[10.5px] tabular-nums opacity-75">{boots.length}</span>
          </button>

          {availableBootTypes.map((type) => {
            const active = selectedBootTypes.includes(type);
            const count = bootTypeCounts[type];
            return (
              <button
                key={type}
                type="button"
                data-trend-filter-type={type}
                aria-pressed={active}
                onClick={() =>
                  setSelectedBootTypes((prev) =>
                    toggleBootTypeFilter(prev, type, availableBootTypes),
                  )
                }
                className={`inline-flex cursor-pointer items-center gap-1.5 rounded-full border px-2.5 py-1 text-[11.5px] font-medium transition ${
                  active
                    ? 'border-[var(--win-accent-stroke)] bg-[var(--win-accent-subtle)] text-[var(--win-accent)]'
                    : 'border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] text-[var(--win-ink-2)] hover:text-[var(--win-ink)]'
                } ${count === 0 && !active ? 'opacity-60' : ''}`}
              >
                <span
                  aria-hidden="true"
                  className="h-2 w-2 rounded-full"
                  style={{ backgroundColor: BOOT_TYPE_DOT_COLOR[type] }}
                />
                <span>{bootTypeLabel(type, lang)}</span>
                <span className="font-mono text-[10.5px] tabular-nums opacity-75">{count}</span>
              </button>
            );
          })}
        </div>

        <BootTrendChart
          boots={visibleBoots}
          baselines={baselines}
          lang={lang}
          onSelectBaseline={onJumpToBaselineCompare}
          onSelectBoot={onJumpToBootDetail}
          hideBootTypeLegend={true}
          emptyMessage={isBootTypeFiltered ? t(lang, 'trendFilterEmpty') : undefined}
          emptyActionLabel={isBootTypeFiltered ? t(lang, 'trendFilterResetBtn') : undefined}
          onEmptyAction={isBootTypeFiltered ? () => setSelectedBootTypes([]) : undefined}
        />

        {/* Quick Baseline Chips */}
        <div className="mt-4 border-t border-[var(--win-stroke)] pt-3.5">
          <div className="mb-2 flex items-center gap-1.5 text-[12px] font-medium text-[var(--win-ink-2)]">
            <GitCompareArrows className="h-3.5 w-3.5 text-[var(--win-warning)]" />
            {t(lang, 'baselinesTitle')}
          </div>
          {baselines.length === 0 ? (
            <p className="text-[12px] text-[var(--win-ink-2)]">{t(lang, 'baselinesEmpty')}</p>
          ) : (
            <div className="flex flex-wrap gap-2">
              {baselines.slice(0, 6).map((bl) => (
                <button
                  key={bl.id}
                  type="button"
                  onClick={() => onJumpToBaselineCompare(bl.id)}
                  className="win-control group inline-flex items-center gap-2 px-2.5 py-1 text-[12px]"
                >
                  <span className="h-1.5 w-1.5 rounded-full bg-[var(--win-warning)]" />
                  <span className="font-medium text-[var(--win-ink)]">{bl.startup_item_name}</span>
                  <span className="text-[var(--win-ink-2)]">
                    {bl.new_state === 'disabled'
                      ? t(lang, 'baselineActionDisabled')
                      : t(lang, 'baselineActionEnabled')}
                  </span>
                  <span className="inline-flex items-center gap-0.5 font-medium text-[var(--win-accent)] group-hover:underline">
                    {t(lang, 'baselineCompareBtn')}
                    <ArrowRight data-icon-motion="arrow-right" className="h-3 w-3" />
                  </span>
                </button>
              ))}
            </div>
          )}
        </div>
      </section>

      {/* Top Slowdown Ranking Table */}
      <section className="win-card overflow-hidden">
        <div className="border-b border-[var(--win-stroke)] px-5 py-3.5">
          <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
            {t(lang, 'rankingTitle')}
          </h2>
          <p className="mt-0.5 text-[12px] text-[var(--win-ink-2)]">
            {t(lang, 'rankingSubtitle')}
          </p>
        </div>

        {ranking.length === 0 ? (
          <div className="px-5 py-8 text-center text-[13px] text-[var(--win-ink-2)]">
            {t(lang, 'noRankingData')}
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-[12.5px]">
              <thead className="win-table-head text-[11.5px] font-medium">
                <tr>
                  <th className="whitespace-nowrap px-5 py-2.5">{t(lang, 'colItem')}</th>
                  <th className="whitespace-nowrap px-4 py-2.5">{t(lang, 'colKind')}</th>
                  <th className="whitespace-nowrap px-4 py-2.5 text-right">
                    {t(lang, 'colOccurrences')}
                  </th>
                  <th className="whitespace-nowrap px-4 py-2.5 text-right">
                    {t(lang, 'colAvgDelay')}
                  </th>
                  <th className="whitespace-nowrap px-4 py-2.5 text-right">
                    {t(lang, 'colMaxDelay')}
                  </th>
                  <th className="whitespace-nowrap px-4 py-2.5 text-right">
                    {t(lang, 'colAvgTotal')}
                  </th>
                  <th className="whitespace-nowrap px-5 py-2.5 text-right">
                    {t(lang, 'colLinked')}
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--win-stroke)]">
                {ranking.map((entry) => (
                  <tr key={entry.key} className="win-row-hover transition">
                    <td className="px-5 py-2.5 font-medium text-[var(--win-ink)]">
                      {entry.display_name}
                    </td>
                    <td className="px-4 py-2.5">
                      <SlowdownKindBadge kind={entry.kind} lang={lang} />
                    </td>
                    <td className="px-4 py-2.5 text-right tabular-nums text-[var(--win-ink-2)]">
                      {entry.occurrences}/{entry.total_boots_sampled}
                    </td>
                    <td className="px-4 py-2.5 text-right font-semibold tabular-nums text-[var(--win-danger)]">
                      {formatDuration(entry.avg_degradation_ms)}
                    </td>
                    <td className="px-4 py-2.5 text-right tabular-nums text-[var(--win-ink-2)]">
                      {formatDuration(entry.max_degradation_ms)}
                    </td>
                    <td className="px-4 py-2.5 text-right tabular-nums text-[var(--win-ink-2)]">
                      {formatDuration(entry.avg_total_ms)}
                    </td>
                    <td className="px-5 py-2.5 text-right">
                      {entry.linked_startup_item_id ? (
                        <button
                          type="button"
                          onClick={() => onJumpToStartupItem(entry.linked_startup_item_id!)}
                          className="group inline-flex cursor-pointer items-center gap-1 whitespace-nowrap rounded-[4px] border border-[var(--win-accent-stroke)] bg-[var(--win-accent-subtle)] px-2.5 py-1 text-[11.5px] font-medium text-[var(--win-accent)] transition hover:border-[var(--win-accent)] hover:bg-[var(--win-accent)] hover:text-[var(--win-on-accent)] active:scale-[0.98]"
                        >
                          {t(lang, 'linkedBadge')}
                          <ArrowRight className="h-3 w-3 transition-transform group-hover:translate-x-0.5" />
                        </button>
                      ) : (
                        <span className="text-[12px] text-[var(--win-ink-3)]">—</span>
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
  accentValue,
  compactValue,
}: {
  icon: React.ComponentType<{ className?: string }>;
  label: string;
  value: string;
  hint: string;
  accentValue?: boolean;
  compactValue?: boolean;
}) {
  return (
    <div className="win-card p-3.5">
      <div className="flex items-center justify-between gap-2">
        <span title={label} className="truncate text-[11.5px] font-medium text-[var(--win-ink-2)]">
          {label}
        </span>
        <Icon className="h-3.5 w-3.5 shrink-0 text-[var(--win-ink-3)]" />
      </div>
      <div
        className={`mt-2 font-semibold tracking-tight tabular-nums ${
          accentValue ? 'text-[var(--win-accent)]' : 'text-[var(--win-ink)]'
        } ${compactValue ? 'text-[15px] leading-snug' : 'text-[22px] leading-tight'}`}
      >
        {value}
      </div>
      <p title={hint} className="mt-1 truncate text-[11px] text-[var(--win-ink-3)]">
        {hint}
      </p>
    </div>
  );
}
