import { useState } from 'react';
import {
  AlertTriangle,
  GitCompareArrows,
  Info,
  Minus,
  Plus,
  Terminal,
  ToggleLeft,
  ToggleRight,
} from 'lucide-react';
import { PhaseDeltaChart } from '../components/charts/PhaseDeltaChart';
import { PhaseWaterfallChart } from '../components/charts/PhaseWaterfallChart';
import { BootTypeBadge, SlowdownKindBadge, SourceBadge } from '../components/ui/Badges';
import { t, type Lang, type TranslationKeys } from '../i18n';
import type {
  AttributionPart,
  BootComparison,
  BootDetailDto,
  BootRecord,
  ChangeBaseline,
  StartupItem,
} from '../types/boottime';
import {
  formatDateTime,
  formatDuration,
  formatSeconds,
  formatSignedOffset,
} from '../utils/format';

export type WaterfallMode = 'single' | 'compare';
export type CompareSubMode = 'boots' | 'baseline';

interface WaterfallComparePageProps {
  mode: WaterfallMode;
  onModeChange: (mode: WaterfallMode) => void;
  boots: BootRecord[];
  selectedBootId: string;
  onSelectBootId: (bootId: string) => void;
  bootDetail: BootDetailDto | null;
  baselines: ChangeBaseline[];
  compareSubMode: CompareSubMode;
  onCompareSubModeChange: (sub: CompareSubMode) => void;
  beforeBootId: string;
  afterBootId: string;
  onBeforeBootChange: (id: string) => void;
  onAfterBootChange: (id: string) => void;
  selectedBaselineId: string;
  onSelectBaselineId: (id: string) => void;
  compareWindow: number | undefined;
  onCompareWindowChange: (w: number | undefined) => void;
  comparison: BootComparison | null;
  lang: Lang;
}

export function WaterfallComparePage({
  mode,
  onModeChange,
  boots,
  selectedBootId,
  onSelectBootId,
  bootDetail,
  baselines,
  compareSubMode,
  onCompareSubModeChange,
  beforeBootId,
  afterBootId,
  onBeforeBootChange,
  onAfterBootChange,
  selectedBaselineId,
  onSelectBaselineId,
  compareWindow,
  onCompareWindowChange,
  comparison,
  lang,
}: WaterfallComparePageProps) {
  const [diffTab, setDiffTab] = useState<'disabled' | 'enabled' | 'added' | 'removed'>('disabled');

  const beforeBootObj = boots.find((b) => b.boot_id === beforeBootId);
  const afterBootObj = boots.find((b) => b.boot_id === afterBootId);
  const isMixedBootTypes =
    mode === 'compare' &&
    compareSubMode === 'boots' &&
    beforeBootObj &&
    afterBootObj &&
    beforeBootObj.boot_type !== afterBootObj.boot_type;

  const beforeDesktopSlowdowns =
    bootDetail?.slowdowns.filter((s) => s.placement === 'before_desktop') ?? [];
  const unknownSlowdowns =
    bootDetail?.slowdowns.filter((s) => s.placement === 'unknown') ?? [];

  return (
    <div className="space-y-6">
      <header className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight text-slate-900 dark:text-white">
            {t(lang, 'waterfallTitle')}
          </h1>
          <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
            {t(lang, 'waterfallSubtitle')}
          </p>
        </div>

        {/* Mode Toggle */}
        <div className="inline-flex rounded-xl border border-slate-200 bg-white p-1 shadow-xs dark:border-slate-700 dark:bg-slate-900">
          <button
            type="button"
            onClick={() => onModeChange('single')}
            className={`rounded-lg px-3.5 py-1.5 text-xs font-semibold transition ${
              mode === 'single'
                ? 'bg-teal-600 text-white shadow-xs'
                : 'text-slate-600 hover:text-slate-900 dark:text-slate-400 dark:hover:text-slate-100'
            }`}
          >
            {t(lang, 'modeSingle')}
          </button>
          <button
            type="button"
            onClick={() => onModeChange('compare')}
            className={`inline-flex items-center gap-1.5 rounded-lg px-3.5 py-1.5 text-xs font-semibold transition ${
              mode === 'compare'
                ? 'bg-teal-600 text-white shadow-xs'
                : 'text-slate-600 hover:text-slate-900 dark:text-slate-400 dark:hover:text-slate-100'
            }`}
          >
            <GitCompareArrows className="h-3.5 w-3.5" />
            {t(lang, 'modeCompare')}
          </button>
        </div>
      </header>

      {mode === 'single' ? (
        <div className="space-y-6">
          {/* Boot Selector */}
          <section className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-slate-200/80 bg-white p-4 shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
            <div className="flex flex-wrap items-center gap-3">
              <label
                htmlFor="boot-selector"
                className="text-xs font-semibold text-slate-600 dark:text-slate-400"
              >
                {t(lang, 'selectBootLabel')}
              </label>
              <select
                id="boot-selector"
                value={selectedBootId}
                onChange={(e) => onSelectBootId(e.target.value)}
                className="rounded-lg border border-slate-200 bg-slate-50 px-3 py-1.5 text-xs font-medium text-slate-900 outline-none focus:border-teal-500 focus:ring-2 focus:ring-teal-500/20 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
              >
                {boots.map((b) => (
                  <option key={b.boot_id} value={b.boot_id}>
                    {formatDateTime(b.boot_start_utc, lang)} —{' '}
                    {b.boot_type === 'cold'
                      ? t(lang, 'bootCold')
                      : b.boot_type === 'fast_startup'
                        ? t(lang, 'bootFastStartup')
                        : t(lang, 'bootUnknown')}{' '}
                    ({formatSeconds(b.phases.total_ms, lang)})
                  </option>
                ))}
              </select>
            </div>

            {bootDetail && (
              <div className="flex flex-wrap items-center gap-2">
                <BootTypeBadge type={bootDetail.boot.boot_type} lang={lang} />
                {bootDetail.boot.is_degraded && (
                  <span className="inline-flex items-center gap-1 rounded-full border border-rose-200 bg-rose-50 px-2 py-0.5 text-xs font-medium text-rose-700 dark:border-rose-800/70 dark:bg-rose-950/60 dark:text-rose-300">
                    <AlertTriangle className="h-3 w-3" />
                    {t(lang, 'degraded')}
                  </span>
                )}
              </div>
            )}
          </section>

          {bootDetail && (
            <>
              {/* Waterfall Card */}
              <section className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
                <div className="mb-4">
                  <h2 className="text-base font-semibold text-slate-900 dark:text-white">
                    {t(lang, 'phaseWaterfallTitle')}
                  </h2>
                  <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
                    {t(lang, 'phaseWaterfallSubtitle')}
                  </p>
                </div>
                <PhaseWaterfallChart boot={bootDetail.boot} lang={lang} />
              </section>

              {/* Slowdowns split into Before Desktop vs Unknown */}
              <section className="grid grid-cols-1 gap-5 lg:grid-cols-2">
                <div className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
                  <h3 className="text-sm font-semibold text-slate-900 dark:text-white">
                    {t(lang, 'slowdownsBeforeTitle')}
                  </h3>
                  <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
                    {t(lang, 'slowdownsBeforeSubtitle')}
                  </p>
                  <div className="mt-4 space-y-2.5">
                    {beforeDesktopSlowdowns.length === 0 ? (
                      <p className="text-xs text-slate-500 dark:text-slate-400">
                        {t(lang, 'slowdownsEmpty')}
                      </p>
                    ) : (
                      beforeDesktopSlowdowns.map((s, idx) => (
                        <div
                          key={`${s.event_id}-${s.name}-${idx}`}
                          className="flex items-center justify-between gap-3 rounded-xl border border-slate-100 bg-slate-50/70 px-3.5 py-2.5 dark:border-slate-800 dark:bg-slate-800/40"
                        >
                          <div className="min-w-0">
                            <div className="truncate text-xs font-semibold text-slate-900 dark:text-slate-100">
                              {s.display_name}
                            </div>
                            <div className="mt-1">
                              <SlowdownKindBadge kind={s.kind} lang={lang} />
                            </div>
                          </div>
                          <div className="shrink-0 text-right text-xs tabular-nums">
                            <div className="font-semibold text-rose-600 dark:text-rose-400">
                              {t(lang, 'delayLabel')}: {formatDuration(s.degradation_ms)}
                            </div>
                            <div className="text-slate-500 dark:text-slate-400">
                              {t(lang, 'totalLabel')}: {formatDuration(s.total_ms)}
                            </div>
                          </div>
                        </div>
                      ))
                    )}
                  </div>
                </div>

                <div className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
                  <h3 className="text-sm font-semibold text-slate-900 dark:text-white">
                    {t(lang, 'slowdownsUnknownTitle')}
                  </h3>
                  <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
                    {t(lang, 'slowdownsUnknownSubtitle')}
                  </p>
                  <div className="mt-3 flex items-start gap-2 rounded-xl border border-sky-200/80 bg-sky-50/70 px-3 py-2 text-[11px] leading-relaxed text-sky-900 dark:border-sky-800/60 dark:bg-sky-950/35 dark:text-sky-200">
                    <Info className="mt-0.5 h-3.5 w-3.5 shrink-0 text-sky-600 dark:text-sky-400" />
                    <span>{t(lang, 'slowdownsCaveat')}</span>
                  </div>
                  <div className="mt-3 space-y-2.5">
                    {unknownSlowdowns.length === 0 ? (
                      <p className="text-xs text-slate-500 dark:text-slate-400">
                        {t(lang, 'slowdownsEmpty')}
                      </p>
                    ) : (
                      unknownSlowdowns.map((s, idx) => (
                        <div
                          key={`${s.event_id}-${s.name}-${idx}`}
                          className="flex items-center justify-between gap-3 rounded-xl border border-slate-100 bg-slate-50/70 px-3.5 py-2.5 dark:border-slate-800 dark:bg-slate-800/40"
                        >
                          <div className="min-w-0">
                            <div className="truncate text-xs font-semibold text-slate-900 dark:text-slate-100">
                              {s.display_name}
                            </div>
                            <div className="mt-1">
                              <SlowdownKindBadge kind={s.kind} lang={lang} />
                            </div>
                          </div>
                          <div className="shrink-0 text-right text-xs tabular-nums">
                            <div className="font-semibold text-rose-600 dark:text-rose-400">
                              {t(lang, 'delayLabel')}: {formatDuration(s.degradation_ms)}
                            </div>
                            <div className="text-slate-500 dark:text-slate-400">
                              {t(lang, 'totalLabel')}: {formatDuration(s.total_ms)}
                            </div>
                          </div>
                        </div>
                      ))
                    )}
                  </div>
                </div>
              </section>

              {/* Shell-Core Run-Key Attribution Timeline */}
              <section className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
                <div className="mb-4 flex items-start gap-2.5">
                  <Terminal className="mt-0.5 h-4 w-4 shrink-0 text-teal-600 dark:text-teal-400" />
                  <div>
                    <h2 className="text-base font-semibold text-slate-900 dark:text-white">
                      {t(lang, 'attributionTitle')}
                    </h2>
                    <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
                      {t(lang, 'attributionSubtitle')}
                    </p>
                  </div>
                </div>

                {!bootDetail.attribution ? (
                  <p className="text-xs text-slate-500 dark:text-slate-400">
                    {t(lang, 'attrMissingData')}
                  </p>
                ) : (
                  <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
                    <AttributionCard
                      title={t(lang, 'attrPreDesktop')}
                      part={bootDetail.attribution.pre_desktop}
                      lang={lang}
                    />
                    <AttributionCard
                      title={t(lang, 'attrPostDesktop')}
                      part={bootDetail.attribution.post_desktop}
                      lang={lang}
                    />
                  </div>
                )}
              </section>
            </>
          )}
        </div>
      ) : (
        /* A/B Compare Mode */
        <div className="space-y-6">
          <section className="space-y-4 rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() => onCompareSubModeChange('baseline')}
                className={`rounded-lg border px-3 py-1.5 text-xs font-medium transition ${
                  compareSubMode === 'baseline'
                    ? 'border-amber-300 bg-amber-50 text-amber-900 dark:border-amber-700 dark:bg-amber-950/50 dark:text-amber-200'
                    : 'border-slate-200 bg-slate-50 text-slate-600 hover:text-slate-900 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-400'
                }`}
              >
                {t(lang, 'compareSubBaseline')}
              </button>
              <button
                type="button"
                onClick={() => onCompareSubModeChange('boots')}
                className={`rounded-lg border px-3 py-1.5 text-xs font-medium transition ${
                  compareSubMode === 'boots'
                    ? 'border-teal-300 bg-teal-50 text-teal-800 dark:border-teal-700 dark:bg-teal-950/50 dark:text-teal-200'
                    : 'border-slate-200 bg-slate-50 text-slate-600 hover:text-slate-900 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-400'
                }`}
              >
                {t(lang, 'compareSubTwoBoots')}
              </button>
            </div>

            {compareSubMode === 'baseline' ? (
              <div className="flex flex-wrap items-end gap-4">
                <div className="min-w-[260px] flex-1">
                  <label
                    htmlFor="baseline-selector"
                    className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-400"
                  >
                    {t(lang, 'compareBaselineSelect')}
                  </label>
                  <select
                    id="baseline-selector"
                    value={selectedBaselineId}
                    onChange={(e) => onSelectBaselineId(e.target.value)}
                    className="w-full rounded-lg border border-slate-200 bg-slate-50 px-3 py-2 text-xs font-medium text-slate-900 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
                  >
                    {baselines.map((bl) => (
                      <option key={bl.id} value={bl.id}>
                        {bl.startup_item_name} ({bl.previous_state} → {bl.new_state}) ·{' '}
                        {formatDateTime(bl.changed_at_utc, lang)}
                      </option>
                    ))}
                  </select>
                </div>

                <div>
                  <label
                    htmlFor="window-selector"
                    className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-400"
                  >
                    {t(lang, 'compareWindowLabel')}
                  </label>
                  <select
                    id="window-selector"
                    value={compareWindow === undefined ? 'all' : String(compareWindow)}
                    onChange={(e) =>
                      onCompareWindowChange(
                        e.target.value === 'all' ? undefined : Number(e.target.value),
                      )
                    }
                    className="rounded-lg border border-slate-200 bg-slate-50 px-3 py-2 text-xs font-medium text-slate-900 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
                  >
                    <option value="1">1</option>
                    <option value="2">2</option>
                    <option value="3">3</option>
                    <option value="4">4</option>
                    <option value="all">{t(lang, 'compareWindowAll')}</option>
                  </select>
                </div>
              </div>
            ) : (
              <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                <div>
                  <label
                    htmlFor="before-boot-select"
                    className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-400"
                  >
                    {t(lang, 'compareBeforeBoot')}
                  </label>
                  <select
                    id="before-boot-select"
                    value={beforeBootId}
                    onChange={(e) => onBeforeBootChange(e.target.value)}
                    className="w-full rounded-lg border border-slate-200 bg-slate-50 px-3 py-2 text-xs font-medium text-slate-900 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
                  >
                    {boots.map((b) => (
                      <option key={b.boot_id} value={b.boot_id}>
                        {formatDateTime(b.boot_start_utc, lang)} ·{' '}
                        {b.boot_type === 'cold' ? t(lang, 'bootCold') : t(lang, 'bootFastStartup')} ·{' '}
                        {formatSeconds(b.phases.total_ms, lang)}
                      </option>
                    ))}
                  </select>
                </div>

                <div>
                  <label
                    htmlFor="after-boot-select"
                    className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-400"
                  >
                    {t(lang, 'compareAfterBoot')}
                  </label>
                  <select
                    id="after-boot-select"
                    value={afterBootId}
                    onChange={(e) => onAfterBootChange(e.target.value)}
                    className="w-full rounded-lg border border-slate-200 bg-slate-50 px-3 py-2 text-xs font-medium text-slate-900 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
                  >
                    {boots.map((b) => (
                      <option key={b.boot_id} value={b.boot_id}>
                        {formatDateTime(b.boot_start_utc, lang)} ·{' '}
                        {b.boot_type === 'cold' ? t(lang, 'bootCold') : t(lang, 'bootFastStartup')} ·{' '}
                        {formatSeconds(b.phases.total_ms, lang)}
                      </option>
                    ))}
                  </select>
                </div>
              </div>
            )}

            {isMixedBootTypes && (
              <div className="flex items-start gap-2 rounded-xl border border-amber-200 bg-amber-50/80 px-3.5 py-2.5 text-xs text-amber-900 dark:border-amber-800/70 dark:bg-amber-950/40 dark:text-amber-200">
                <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-600 dark:text-amber-400" />
                <span>{t(lang, 'compareMixedWarning')}</span>
              </div>
            )}
          </section>

          {!comparison ||
          (comparison.before_boot_count === 0 && comparison.after_boot_count === 0) ? (
            <div className="rounded-2xl border border-dashed border-slate-300 bg-white p-8 text-center text-sm text-slate-500 dark:border-slate-700 dark:bg-slate-900/50 dark:text-slate-400">
              {t(lang, 'compareNeedTwo')}
            </div>
          ) : (
            <>
              {/* Summary Strip */}
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div className="rounded-xl border border-slate-200/80 bg-white px-4 py-3 dark:border-slate-800 dark:bg-slate-900/75">
                  <div className="text-[11px] font-medium text-slate-500 dark:text-slate-400">
                    {t(lang, 'compareBeforeAvg')}
                  </div>
                  <div className="mt-0.5 text-sm font-semibold text-slate-900 dark:text-white">
                    {comparison.before_label}{' '}
                    <span className="font-normal text-slate-500 dark:text-slate-400">
                      ({comparison.before_boot_count} {t(lang, 'compareBootsSuffix')})
                    </span>
                  </div>
                </div>
                <div className="rounded-xl border border-slate-200/80 bg-white px-4 py-3 dark:border-slate-800 dark:bg-slate-900/75">
                  <div className="text-[11px] font-medium text-slate-500 dark:text-slate-400">
                    {t(lang, 'compareAfterAvg')}
                  </div>
                  <div className="mt-0.5 text-sm font-semibold text-slate-900 dark:text-white">
                    {comparison.after_label}{' '}
                    <span className="font-normal text-slate-500 dark:text-slate-400">
                      ({comparison.after_boot_count} {t(lang, 'compareBootsSuffix')})
                    </span>
                  </div>
                </div>
              </div>

              {/* Diverging Phase Delta Chart */}
              <section className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
                <div className="mb-4">
                  <h2 className="text-base font-semibold text-slate-900 dark:text-white">
                    {t(lang, 'comparePhaseDeltaTitle')}
                  </h2>
                  <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
                    {t(lang, 'comparePhaseDeltaSubtitle')}
                  </p>
                </div>
                <PhaseDeltaChart deltas={comparison.phase_deltas} lang={lang} />
              </section>

              {/* Startup Inventory Diff */}
              <section className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
                <div className="mb-4 flex flex-wrap items-start justify-between gap-3">
                  <div>
                    <h2 className="text-base font-semibold text-slate-900 dark:text-white">
                      {t(lang, 'startupDiffTitle')}
                    </h2>
                    <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
                      {t(lang, 'startupDiffSubtitle')}
                    </p>
                  </div>
                  {comparison.startup_diff && (
                    <span className="rounded-full bg-slate-100 px-2.5 py-1 text-xs font-medium text-slate-600 tabular-nums dark:bg-slate-800 dark:text-slate-300">
                      {t(lang, 'diffUnchanged')}: {comparison.startup_diff.unchanged_count}
                    </span>
                  )}
                </div>

                {!comparison.startup_diff ? (
                  <p className="text-xs text-slate-500 dark:text-slate-400">
                    {t(lang, 'diffUnavailable')}
                  </p>
                ) : (
                  <div className="space-y-4">
                    <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                      {(
                        [
                          {
                            id: 'disabled',
                            label: t(lang, 'diffDisabled'),
                            count: comparison.startup_diff.disabled.length,
                            icon: ToggleLeft,
                            color: 'text-emerald-600 dark:text-emerald-400',
                          },
                          {
                            id: 'enabled',
                            label: t(lang, 'diffEnabled'),
                            count: comparison.startup_diff.enabled.length,
                            icon: ToggleRight,
                            color: 'text-amber-600 dark:text-amber-400',
                          },
                          {
                            id: 'added',
                            label: t(lang, 'diffAdded'),
                            count: comparison.startup_diff.added.length,
                            icon: Plus,
                            color: 'text-sky-600 dark:text-sky-400',
                          },
                          {
                            id: 'removed',
                            label: t(lang, 'diffRemoved'),
                            count: comparison.startup_diff.removed.length,
                            icon: Minus,
                            color: 'text-rose-600 dark:text-rose-400',
                          },
                        ] as const
                      ).map((tab) => {
                        const Icon = tab.icon;
                        const active = diffTab === tab.id;
                        return (
                          <button
                            key={tab.id}
                            type="button"
                            onClick={() => setDiffTab(tab.id)}
                            className={`flex items-center justify-between rounded-xl border px-3 py-2 text-xs font-medium transition ${
                              active
                                ? 'border-teal-300 bg-teal-50/70 text-slate-900 dark:border-teal-700 dark:bg-teal-950/40 dark:text-white'
                                : 'border-slate-200 bg-slate-50/70 text-slate-600 hover:bg-slate-100 dark:border-slate-700 dark:bg-slate-800/50 dark:text-slate-300'
                            }`}
                          >
                            <span className="inline-flex items-center gap-1.5">
                              <Icon className={`h-3.5 w-3.5 ${tab.color}`} />
                              {tab.label}
                            </span>
                            <span className="rounded bg-white px-1.5 py-0.5 tabular-nums shadow-2xs dark:bg-slate-900">
                              {tab.count}
                            </span>
                          </button>
                        );
                      })}
                    </div>

                    <DiffItemList items={comparison.startup_diff[diffTab]} lang={lang} />
                  </div>
                )}
              </section>
            </>
          )}
        </div>
      )}
    </div>
  );
}

function AttributionCard({
  title,
  part,
  lang,
}: {
  title: string;
  part: AttributionPart;
  lang: Lang;
}) {
  const stateKey = `attr_${part.state}` as TranslationKeys;
  return (
    <div className="rounded-xl border border-slate-200/80 bg-slate-50/60 p-4 dark:border-slate-800 dark:bg-slate-800/35">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-xs font-semibold text-slate-900 dark:text-slate-100">{title}</h3>
        <span
          className={`rounded-full px-2 py-0.5 text-[11px] font-medium ${
            part.state === 'ok'
              ? 'bg-emerald-100 text-emerald-800 dark:bg-emerald-950/70 dark:text-emerald-300'
              : 'bg-slate-200 text-slate-700 dark:bg-slate-700 dark:text-slate-300'
          }`}
        >
          {t(lang, stateKey)}
        </span>
      </div>

      {part.logon_at_utc && (
        <div className="mt-1 text-[11px] text-slate-500 dark:text-slate-400">
          {t(lang, 'attrLogonAnchor')}: {formatDateTime(part.logon_at_utc, lang)}
        </div>
      )}

      {part.commands.length === 0 ? (
        <p className="mt-3 text-xs text-slate-500 italic dark:text-slate-400">
          {t(lang, 'attrNoCommands')}
        </p>
      ) : (
        <div className="mt-3 space-y-2">
          {part.commands.map((cmd, idx) => (
            <div
              key={`${cmd.process_id}-${idx}`}
              className="rounded-lg border border-slate-200/80 bg-white px-3 py-2 text-xs dark:border-slate-700 dark:bg-slate-900"
            >
              <div className="flex items-start justify-between gap-2">
                <code className="break-all font-mono text-[11px] text-slate-800 dark:text-slate-200">
                  {cmd.executable_path ?? cmd.command}
                </code>
                <span className="shrink-0 rounded bg-teal-50 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-teal-700 tabular-nums dark:bg-teal-950/60 dark:text-teal-300">
                  {formatSignedOffset(cmd.after_desktop_ms)}
                </span>
              </div>
              <div className="mt-1 flex flex-wrap gap-3 text-[11px] text-slate-500 tabular-nums dark:text-slate-400">
                <span>
                  {t(lang, 'attrHandoff')}: {formatDuration(cmd.launch_duration_ms)}
                </span>
                <span>PID {cmd.process_id}</span>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

function DiffItemList({ items, lang }: { items: StartupItem[]; lang: Lang }) {
  if (items.length === 0) {
    return (
      <p className="rounded-xl border border-dashed border-slate-200 py-5 text-center text-xs text-slate-500 dark:border-slate-700 dark:text-slate-400">
        {t(lang, 'diffNone')}
      </p>
    );
  }
  return (
    <div className="divide-y divide-slate-100 rounded-xl border border-slate-200/80 dark:divide-slate-800 dark:border-slate-800">
      {items.map((item) => (
        <div key={item.id} className="flex flex-wrap items-center justify-between gap-2 px-3.5 py-2.5 text-xs">
          <div className="min-w-0">
            <div className="font-semibold text-slate-900 dark:text-slate-100">{item.name}</div>
            <div className="truncate font-mono text-[11px] text-slate-500 dark:text-slate-400">
              {item.executable_path ?? item.command}
            </div>
          </div>
          <SourceBadge kind={item.source_kind} lang={lang} />
        </div>
      ))}
    </div>
  );
}
