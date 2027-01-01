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
import {
  BootTypeBadge,
  SlowdownKindBadge,
  SourceBadge,
  bootTypeLabel,
} from '../components/ui/Badges';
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
import { describeBootDegradation } from '../utils/degradation';

export type WaterfallMode = 'single' | 'compare';
export type CompareSubMode = 'boots' | 'baseline';

export interface WaterfallSingleSection {
  selectedBootId: string;
  onSelectBootId: (bootId: string) => void;
  bootDetail: BootDetailDto | null;
}

export interface WaterfallCompareSection {
  subMode: CompareSubMode;
  onSubModeChange: (sub: CompareSubMode) => void;
  beforeBootId: string;
  afterBootId: string;
  onBeforeBootChange: (id: string) => void;
  onAfterBootChange: (id: string) => void;
  selectedBaselineId: string;
  onSelectBaselineId: (id: string) => void;
  window: number | undefined;
  onWindowChange: (w: number | undefined) => void;
  comparison: BootComparison | null;
}

export interface WaterfallComparePageProps {
  mode: WaterfallMode;
  onModeChange: (mode: WaterfallMode) => void;
  boots: BootRecord[];
  baselines: ChangeBaseline[];
  single: WaterfallSingleSection;
  compare: WaterfallCompareSection;
  lang: Lang;
}

export function WaterfallComparePage({
  mode,
  onModeChange,
  boots,
  baselines,
  single,
  compare,
  lang,
}: WaterfallComparePageProps) {
  const { selectedBootId, onSelectBootId, bootDetail } = single;
  const {
    subMode: compareSubMode,
    onSubModeChange: onCompareSubModeChange,
    beforeBootId,
    afterBootId,
    onBeforeBootChange,
    onAfterBootChange,
    selectedBaselineId,
    onSelectBaselineId,
    window: compareWindow,
    onWindowChange: onCompareWindowChange,
    comparison,
  } = compare;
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
  const degradationSummary = bootDetail
    ? describeBootDegradation(bootDetail.boot, lang, bootDetail.slowdowns)
    : null;

  return (
    <div className="space-y-5">
      <header className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-[24px] leading-tight font-semibold tracking-tight text-[var(--win-ink)]">
            {t(lang, 'waterfallTitle')}
          </h1>
          <p className="mt-1 text-[13px] text-[var(--win-ink-2)]">
            {t(lang, 'waterfallSubtitle')}
          </p>
        </div>

        {/* WinUI 3 Mode Segmented Switch */}
        <div className="win-segmented inline-flex">
          <button
            type="button"
            onClick={() => onModeChange('single')}
            className={`rounded-[4px] px-3 py-1.5 text-[12px] font-medium transition ${
              mode === 'single'
                ? 'win-segmented-active'
                : 'text-[var(--win-ink-2)] hover:text-[var(--win-ink)]'
            }`}
          >
            {t(lang, 'modeSingle')}
          </button>
          <button
            type="button"
            onClick={() => onModeChange('compare')}
            className={`inline-flex items-center gap-1.5 rounded-[4px] px-3 py-1.5 text-[12px] font-medium transition ${
              mode === 'compare'
                ? 'win-segmented-active'
                : 'text-[var(--win-ink-2)] hover:text-[var(--win-ink)]'
            }`}
          >
            <GitCompareArrows className="h-3.5 w-3.5 text-[var(--win-accent)]" />
            {t(lang, 'modeCompare')}
          </button>
        </div>
      </header>

      {mode === 'single' ? (
        <div className="space-y-5">
          {/* Boot Selector */}
          <section className="win-card flex flex-wrap items-center justify-between gap-3 p-3.5">
            <div className="flex flex-wrap items-center gap-2.5">
              <label
                htmlFor="boot-selector"
                className="text-[12px] font-medium text-[var(--win-ink-2)]"
              >
                {t(lang, 'selectBootLabel')}
              </label>
              <select
                id="boot-selector"
                value={selectedBootId}
                onChange={(e) => onSelectBootId(e.target.value)}
                className="win-input px-3 py-1.5 text-[12px] font-medium"
              >
                {boots.map((b) => (
                  <option key={b.boot_id} value={b.boot_id}>
                    {formatDateTime(b.boot_start_utc, lang)} —{' '}
                    {bootTypeLabel(b.boot_type, lang)} ({formatSeconds(b.phases.total_ms, lang)})
                  </option>
                ))}
              </select>
            </div>

            {bootDetail && (
              <div className="flex flex-wrap items-center gap-2">
                <BootTypeBadge type={bootDetail.boot.boot_type} lang={lang} />
                {bootDetail.boot.is_degraded && (
                  <span
                    title={degradationSummary?.tooltipReason}
                    className="inline-flex cursor-help items-center gap-1 whitespace-nowrap rounded-[4px] border border-[var(--win-danger-stroke)] bg-[var(--win-danger-bg)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-danger)]"
                  >
                    <AlertTriangle className="h-3 w-3" />
                    {t(lang, 'degraded')}
                  </span>
                )}
              </div>
            )}
          </section>

          {degradationSummary && (
            <section
              data-degradation-banner="true"
              className="flex items-start gap-3 rounded-lg border border-[var(--win-danger-stroke)] bg-[var(--win-danger-bg)] px-4 py-3 text-[12px]"
            >
              <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-[var(--win-danger)]" />
              <div className="min-w-0 flex-1 space-y-1.5">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="font-semibold text-[var(--win-danger)]">
                    {degradationSummary.bannerTitle}
                  </span>
                  {degradationSummary.kindLabel && (
                    <span className="rounded-[4px] border border-[var(--win-danger-stroke)] bg-[var(--win-card)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-danger)]">
                      {degradationSummary.kindLabel}
                    </span>
                  )}
                  {degradationSummary.deltaLabel && (
                    <span className="rounded-[4px] border border-[var(--win-danger-stroke)] bg-[var(--win-card)] px-2 py-0.5 text-[11px] font-medium tabular-nums text-[var(--win-danger)]">
                      {degradationSummary.deltaLabel}
                    </span>
                  )}
                  {degradationSummary.rootCauseLabel && (
                    <span className="rounded-[4px] border border-[var(--win-stroke)] bg-[var(--win-card)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-ink-2)]">
                      {degradationSummary.rootCauseLabel}
                    </span>
                  )}
                </div>
                <p className="leading-relaxed text-[var(--win-ink)]">
                  {degradationSummary.bannerExplain}
                </p>
                {degradationSummary.slowdownNote && (
                  <p className="text-[11.5px] leading-relaxed text-[var(--win-ink-2)]">
                    {degradationSummary.slowdownNote}
                  </p>
                )}
              </div>
            </section>
          )}

          {bootDetail && (
            <>
              {/* Waterfall Card */}
              <section className="win-card p-5">
                <div className="mb-4">
                  <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
                    {t(lang, 'phaseWaterfallTitle')}
                  </h2>
                  <p className="mt-0.5 text-[12px] text-[var(--win-ink-2)]">
                    {t(lang, 'phaseWaterfallSubtitle')}
                  </p>
                </div>
                <PhaseWaterfallChart
                  boot={bootDetail.boot}
                  phases={bootDetail.phases}
                  lang={lang}
                />
              </section>

              {/* Slowdowns split into Before Desktop vs Unknown */}
              <section className="grid grid-cols-1 gap-4 lg:grid-cols-2">
                <div className="win-card p-5">
                  <h3 className="text-[13.5px] font-semibold text-[var(--win-ink)]">
                    {t(lang, 'slowdownsBeforeTitle')}
                  </h3>
                  <p className="mt-0.5 text-[12px] text-[var(--win-ink-2)]">
                    {t(lang, 'slowdownsBeforeSubtitle')}
                  </p>
                  <div className="mt-3.5 space-y-2">
                    {beforeDesktopSlowdowns.length === 0 ? (
                      <p className="text-[12px] text-[var(--win-ink-2)]">
                        {t(lang, 'slowdownsEmpty')}
                      </p>
                    ) : (
                      beforeDesktopSlowdowns.map((s, idx) => (
                        <div
                          key={`${s.event_id}-${s.name}-${idx}`}
                          className="win-card-subtle flex items-center justify-between gap-3 px-3 py-2"
                        >
                          <div className="min-w-0">
                            <div className="truncate text-[12px] font-medium text-[var(--win-ink)]">
                              {s.display_name}
                            </div>
                            <div className="mt-1">
                              <SlowdownKindBadge kind={s.kind} lang={lang} />
                            </div>
                          </div>
                          <div className="shrink-0 text-right text-[11.5px] tabular-nums">
                            <div className="font-semibold text-[var(--win-danger)]">
                              {t(lang, 'delayLabel')}: {formatDuration(s.degradation_ms)}
                            </div>
                            <div className="text-[var(--win-ink-2)]">
                              {t(lang, 'totalLabel')}: {formatDuration(s.total_ms)}
                            </div>
                          </div>
                        </div>
                      ))
                    )}
                  </div>
                </div>

                <div className="win-card p-5">
                  <h3 className="text-[13.5px] font-semibold text-[var(--win-ink)]">
                    {t(lang, 'slowdownsUnknownTitle')}
                  </h3>
                  <p className="mt-0.5 text-[12px] text-[var(--win-ink-2)]">
                    {t(lang, 'slowdownsUnknownSubtitle')}
                  </p>
                  <div className="mt-3 flex items-start gap-2 rounded-md border border-[var(--win-info-stroke)] bg-[var(--win-info-bg)] px-3 py-2 text-[11.5px] leading-relaxed text-[var(--win-ink-2)]">
                    <Info className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--win-info)]" />
                    <span>{t(lang, 'slowdownsCaveat')}</span>
                  </div>
                  <div className="mt-3 space-y-2">
                    {unknownSlowdowns.length === 0 ? (
                      <p className="text-[12px] text-[var(--win-ink-2)]">
                        {t(lang, 'slowdownsEmpty')}
                      </p>
                    ) : (
                      unknownSlowdowns.map((s, idx) => (
                        <div
                          key={`${s.event_id}-${s.name}-${idx}`}
                          className="win-card-subtle flex items-center justify-between gap-3 px-3 py-2"
                        >
                          <div className="min-w-0">
                            <div className="truncate text-[12px] font-medium text-[var(--win-ink)]">
                              {s.display_name}
                            </div>
                            <div className="mt-1">
                              <SlowdownKindBadge kind={s.kind} lang={lang} />
                            </div>
                          </div>
                          <div className="shrink-0 text-right text-[11.5px] tabular-nums">
                            <div className="font-semibold text-[var(--win-danger)]">
                              {t(lang, 'delayLabel')}: {formatDuration(s.degradation_ms)}
                            </div>
                            <div className="text-[var(--win-ink-2)]">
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
              <section className="win-card p-5">
                <div className="mb-4 flex items-start gap-2.5">
                  <Terminal className="mt-0.5 h-4 w-4 shrink-0 text-[var(--win-accent)]" />
                  <div>
                    <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
                      {t(lang, 'attributionTitle')}
                    </h2>
                    <p className="mt-0.5 text-[12px] text-[var(--win-ink-2)]">
                      {t(lang, 'attributionSubtitle')}
                    </p>
                  </div>
                </div>

                {!bootDetail.attribution ? (
                  <p className="text-[12px] text-[var(--win-ink-2)]">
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
        <div className="space-y-5">
          <section className="win-card space-y-4 p-5">
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() => onCompareSubModeChange('baseline')}
                className={`rounded-[5px] border px-3 py-1.5 text-[12px] font-medium transition ${
                  compareSubMode === 'baseline'
                    ? 'border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] text-[var(--win-ink)]'
                    : 'win-control text-[var(--win-ink-2)]'
                }`}
              >
                {t(lang, 'compareSubBaseline')}
              </button>
              <button
                type="button"
                onClick={() => onCompareSubModeChange('boots')}
                className={`rounded-[5px] border px-3 py-1.5 text-[12px] font-medium transition ${
                  compareSubMode === 'boots'
                    ? 'border-[var(--win-accent-stroke)] bg-[var(--win-accent-subtle)] text-[var(--win-accent)]'
                    : 'win-control text-[var(--win-ink-2)]'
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
                    className="mb-1 block text-[11.5px] font-medium text-[var(--win-ink-2)]"
                  >
                    {t(lang, 'compareBaselineSelect')}
                  </label>
                  <select
                    id="baseline-selector"
                    value={selectedBaselineId}
                    onChange={(e) => onSelectBaselineId(e.target.value)}
                    className="win-input w-full px-3 py-1.5 text-[12px] font-medium"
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
                    className="mb-1 block text-[11.5px] font-medium text-[var(--win-ink-2)]"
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
                    className="win-input px-3 py-1.5 text-[12px] font-medium"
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
                    className="mb-1 block text-[11.5px] font-medium text-[var(--win-ink-2)]"
                  >
                    {t(lang, 'compareBeforeBoot')}
                  </label>
                  <select
                    id="before-boot-select"
                    value={beforeBootId}
                    onChange={(e) => onBeforeBootChange(e.target.value)}
                    className="win-input w-full px-3 py-1.5 text-[12px] font-medium"
                  >
                    {boots.map((b) => (
                      <option key={b.boot_id} value={b.boot_id}>
                        {formatDateTime(b.boot_start_utc, lang)} ·{' '}
                        {bootTypeLabel(b.boot_type, lang)} ·{' '}
                        {formatSeconds(b.phases.total_ms, lang)}
                      </option>
                    ))}
                  </select>
                </div>

                <div>
                  <label
                    htmlFor="after-boot-select"
                    className="mb-1 block text-[11.5px] font-medium text-[var(--win-ink-2)]"
                  >
                    {t(lang, 'compareAfterBoot')}
                  </label>
                  <select
                    id="after-boot-select"
                    value={afterBootId}
                    onChange={(e) => onAfterBootChange(e.target.value)}
                    className="win-input w-full px-3 py-1.5 text-[12px] font-medium"
                  >
                    {boots.map((b) => (
                      <option key={b.boot_id} value={b.boot_id}>
                        {formatDateTime(b.boot_start_utc, lang)} ·{' '}
                        {bootTypeLabel(b.boot_type, lang)} ·{' '}
                        {formatSeconds(b.phases.total_ms, lang)}
                      </option>
                    ))}
                  </select>
                </div>
              </div>
            )}

            {isMixedBootTypes && (
              <div className="flex items-start gap-2 rounded-md border border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] px-3.5 py-2 text-[12px] text-[var(--win-ink)]">
                <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-[var(--win-warning)]" />
                <span>{t(lang, 'compareMixedWarning')}</span>
              </div>
            )}
          </section>

          {!comparison ||
          (comparison.before_boot_count === 0 && comparison.after_boot_count === 0) ? (
            <div className="win-card border-dashed p-8 text-center text-[13px] text-[var(--win-ink-2)]">
              {t(lang, 'compareNeedTwo')}
            </div>
          ) : (
            <>
              {/* Summary Strip */}
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div className="win-card px-4 py-3">
                  <div className="text-[11px] font-medium text-[var(--win-ink-2)]">
                    {t(lang, 'compareBeforeAvg')}
                  </div>
                  <div className="mt-0.5 text-[13.5px] font-semibold text-[var(--win-ink)]">
                    {comparison.before_label}{' '}
                    <span className="font-normal text-[var(--win-ink-2)]">
                      ({comparison.before_boot_count} {t(lang, 'compareBootsSuffix')})
                    </span>
                  </div>
                </div>
                <div className="win-card px-4 py-3">
                  <div className="text-[11px] font-medium text-[var(--win-ink-2)]">
                    {t(lang, 'compareAfterAvg')}
                  </div>
                  <div className="mt-0.5 text-[13.5px] font-semibold text-[var(--win-ink)]">
                    {comparison.after_label}{' '}
                    <span className="font-normal text-[var(--win-ink-2)]">
                      ({comparison.after_boot_count} {t(lang, 'compareBootsSuffix')})
                    </span>
                  </div>
                </div>
              </div>

              {/* Diverging Phase Delta Chart */}
              <section className="win-card p-5">
                <div className="mb-4">
                  <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
                    {t(lang, 'comparePhaseDeltaTitle')}
                  </h2>
                  <p className="mt-0.5 text-[12px] text-[var(--win-ink-2)]">
                    {t(lang, 'comparePhaseDeltaSubtitle')}
                  </p>
                </div>
                <PhaseDeltaChart deltas={comparison.phase_deltas} lang={lang} />
              </section>

              {/* Startup Inventory Diff */}
              <section className="win-card p-5">
                <div className="mb-4 flex flex-wrap items-start justify-between gap-3">
                  <div>
                    <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
                      {t(lang, 'startupDiffTitle')}
                    </h2>
                    <p className="mt-0.5 text-[12px] text-[var(--win-ink-2)]">
                      {t(lang, 'startupDiffSubtitle')}
                    </p>
                  </div>
                  {comparison.startup_diff && (
                    <span className="rounded-[4px] border border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] px-2.5 py-1 text-[11.5px] font-medium text-[var(--win-ink-2)] tabular-nums">
                      {t(lang, 'diffUnchanged')}: {comparison.startup_diff.unchanged_count}
                    </span>
                  )}
                </div>

                {!comparison.startup_diff ? (
                  <p className="text-[12px] text-[var(--win-ink-2)]">{t(lang, 'diffUnavailable')}</p>
                ) : (
                  <div className="space-y-3.5">
                    <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                      {(
                        [
                          {
                            id: 'disabled',
                            label: t(lang, 'diffDisabled'),
                            count: comparison.startup_diff.disabled.length,
                            icon: ToggleLeft,
                            color: 'text-[var(--win-success)]',
                          },
                          {
                            id: 'enabled',
                            label: t(lang, 'diffEnabled'),
                            count: comparison.startup_diff.enabled.length,
                            icon: ToggleRight,
                            color: 'text-[var(--win-warning)]',
                          },
                          {
                            id: 'added',
                            label: t(lang, 'diffAdded'),
                            count: comparison.startup_diff.added.length,
                            icon: Plus,
                            color: 'text-[var(--win-accent)]',
                          },
                          {
                            id: 'removed',
                            label: t(lang, 'diffRemoved'),
                            count: comparison.startup_diff.removed.length,
                            icon: Minus,
                            color: 'text-[var(--win-danger)]',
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
                            className={`flex items-center justify-between rounded-[6px] border px-3 py-2 text-[12px] font-medium transition ${
                              active
                                ? 'border-[var(--win-accent-stroke)] bg-[var(--win-accent-subtle)] text-[var(--win-ink)]'
                                : 'border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] text-[var(--win-ink-2)] hover:bg-[var(--win-hover)]'
                            }`}
                          >
                            <span className="inline-flex items-center gap-1.5">
                              <Icon className={`h-3.5 w-3.5 ${tab.color}`} />
                              {tab.label}
                            </span>
                            <span className="rounded-[4px] border border-[var(--win-stroke)] bg-[var(--win-card)] px-1.5 py-0.5 tabular-nums text-[11px]">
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
    <div className="win-card-subtle p-3.5">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-[12.5px] font-semibold text-[var(--win-ink)]">{title}</h3>
        <span
          className={`rounded-[4px] border px-2 py-0.5 text-[11px] font-medium ${
            part.state === 'ok'
              ? 'border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] text-[var(--win-success)]'
              : 'border-[var(--win-stroke)] bg-[var(--win-control)] text-[var(--win-ink-2)]'
          }`}
        >
          {t(lang, stateKey)}
        </span>
      </div>

      {part.logon_at_utc && (
        <div className="mt-1 text-[11px] text-[var(--win-ink-2)]">
          {t(lang, 'attrLogonAnchor')}: {formatDateTime(part.logon_at_utc, lang)}
        </div>
      )}

      {part.commands.length === 0 ? (
        <p className="mt-3 text-[12px] text-[var(--win-ink-3)] italic">
          {t(lang, 'attrNoCommands')}
        </p>
      ) : (
        <div className="mt-3 space-y-2">
          {part.commands.map((cmd, idx) => (
            <div
              key={`${cmd.process_id}-${idx}`}
              className="rounded-[5px] border border-[var(--win-stroke)] bg-[var(--win-card)] px-3 py-2 text-[12px]"
            >
              <div className="flex items-start justify-between gap-2">
                <code className="break-all font-mono text-[11px] text-[var(--win-ink)]">
                  {cmd.executable_path ?? cmd.command}
                </code>
                <span className="shrink-0 rounded-[4px] border border-[var(--win-accent-stroke)] bg-[var(--win-accent-subtle)] px-1.5 py-0.5 font-mono text-[10.5px] font-medium text-[var(--win-accent)] tabular-nums">
                  {formatSignedOffset(cmd.after_desktop_ms)}
                </span>
              </div>
              <div className="mt-1 flex flex-wrap gap-3 text-[11px] text-[var(--win-ink-2)] tabular-nums">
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
      <p className="rounded-md border border-dashed border-[var(--win-stroke-strong)] py-5 text-center text-[12px] text-[var(--win-ink-2)]">
        {t(lang, 'diffNone')}
      </p>
    );
  }
  return (
    <div className="divide-y divide-[var(--win-stroke)] overflow-hidden rounded-md border border-[var(--win-stroke)]">
      {items.map((item) => (
        <div
          key={item.id}
          className="win-row-hover flex flex-wrap items-center justify-between gap-2 px-3.5 py-2.5 text-[12px]"
        >
          <div className="min-w-0">
            <div className="font-medium text-[var(--win-ink)]">{item.name}</div>
            <div className="truncate font-mono text-[11px] text-[var(--win-ink-2)]">
              {item.executable_path ?? item.command}
            </div>
          </div>
          <SourceBadge kind={item.source_kind} lang={lang} />
        </div>
      ))}
    </div>
  );
}
