import { useMemo, useState } from 'react';
import {
  AlertCircle,
  Clock,
  Search,
  Shield,
  SlidersHorizontal,
} from 'lucide-react';
import {
  CapabilityIcon,
  CoverageBadge,
  SourceBadge,
  TriggerChip,
} from '../components/ui/Badges';
import { t, type Lang, type TranslationKeys } from '../i18n';
import type {
  StartupInventory,
  StartupItem,
  StartupSourceKind,
  StartupState,
} from '../types/boottime';
import { formatDuration } from '../utils/format';

interface StartupManagerPageProps {
  inventory: StartupInventory | null;
  includeAdvanced: boolean;
  onIncludeAdvancedChange: (value: boolean) => void;
  togglingItemId: string | null;
  onToggleItem: (item: StartupItem, enabled: boolean) => void;
  highlightedItemId?: string | null;
  lang: Lang;
}

export function StartupManagerPage({
  inventory,
  includeAdvanced,
  onIncludeAdvancedChange,
  togglingItemId,
  onToggleItem,
  highlightedItemId,
  lang,
}: StartupManagerPageProps) {
  const [search, setSearch] = useState('');
  const [sourceFilter, setSourceFilter] = useState<StartupSourceKind | 'all'>('all');
  const [stateFilter, setStateFilter] = useState<StartupState | 'all'>('all');
  const [slowdownOnly, setSlowdownOnly] = useState(false);

  const items = inventory?.items ?? [];

  const filteredItems = useMemo(() => {
    const q = search.trim().toLowerCase();
    return items.filter((item) => {
      if (sourceFilter !== 'all' && item.source_kind !== sourceFilter) return false;
      if (stateFilter !== 'all' && item.state !== stateFilter) return false;
      if (slowdownOnly && item.observed_delay_ms === null && item.observed_launch_ms === null) {
        return false;
      }
      if (!q) return true;
      return (
        item.name.toLowerCase().includes(q) ||
        (item.publisher?.toLowerCase().includes(q) ?? false) ||
        (item.description?.toLowerCase().includes(q) ?? false) ||
        item.command.toLowerCase().includes(q) ||
        (item.executable_path?.toLowerCase().includes(q) ?? false)
      );
    });
  }, [items, search, sourceFilter, stateFilter, slowdownOnly]);

  const availableSources = useMemo(() => {
    return inventory?.sources ?? [];
  }, [inventory]);

  const isLocked = (item: StartupItem) =>
    item.control_capability === 'read_only' ||
    item.control_capability === 'system_protected' ||
    item.control_capability === 'policy_managed';

  const getDisabledTooltip = (item: StartupItem): string | undefined => {
    if (item.control_capability === 'read_only') return t(lang, 'capReadOnlyTooltip');
    if (item.control_capability === 'system_protected') return t(lang, 'capSystemProtectedTooltip');
    if (item.control_capability === 'policy_managed') return t(lang, 'capPolicyManagedTooltip');
    if (item.control_capability === 'elevation_required') return t(lang, 'capElevationTooltip');
    return undefined;
  };

  return (
    <div className="space-y-6">
      {/* Header */}
      <header className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight text-slate-900 dark:text-white">
            {t(lang, 'startupTitle')}
          </h1>
          <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
            {t(lang, 'startupSubtitle')}
          </p>
        </div>

        {/* Prominent Advanced Autoruns Toggle */}
        <label className="flex cursor-pointer items-center gap-3 rounded-xl border border-slate-200 bg-white px-3.5 py-2.5 shadow-xs transition hover:border-violet-300 dark:border-slate-700 dark:bg-slate-900 dark:hover:border-violet-700">
          <input
            type="checkbox"
            checked={includeAdvanced}
            onChange={(e) => {
              onIncludeAdvancedChange(e.target.checked);
              setSourceFilter('all');
            }}
            className="h-4 w-4 rounded border-slate-300 text-violet-600 focus:ring-violet-500"
          />
          <div>
            <div className="flex items-center gap-1.5 text-xs font-semibold text-slate-900 dark:text-white">
              <SlidersHorizontal className="h-3.5 w-3.5 text-violet-500" />
              {t(lang, 'showAdvanced')}
            </div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">
              {t(lang, 'showAdvancedHint')}
            </div>
          </div>
        </label>
      </header>

      {/* Source Coverage Strip */}
      {availableSources.length > 0 && (
        <section className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
          <div className="mb-2.5 text-xs font-semibold text-slate-600 dark:text-slate-400">
            {t(lang, 'coverageTitle')}
          </div>
          <div className="flex flex-wrap gap-2">
            {availableSources.map((src) => (
              <div
                key={src.source_id}
                title={src.error_message ?? undefined}
                className="inline-flex items-center gap-2 rounded-lg border border-slate-200/80 bg-slate-50/70 px-2.5 py-1 text-xs dark:border-slate-700 dark:bg-slate-800/50"
              >
                <span className="font-medium text-slate-700 dark:text-slate-200">
                  {t(lang, `src_${src.source_kind}` as TranslationKeys)}
                </span>
                <span className="tabular-nums text-slate-400 dark:text-slate-500">
                  {src.items.length}
                </span>
                <CoverageBadge status={src.status} lang={lang} />
              </div>
            ))}
          </div>
        </section>
      )}

      {/* Search & Filters */}
      <section className="space-y-3 rounded-2xl border border-slate-200/80 bg-white p-4 shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
        <div className="flex flex-wrap items-center gap-3">
          <div className="relative min-w-[240px] flex-1">
            <Search className="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-slate-400" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={t(lang, 'searchPlaceholder')}
              className="w-full rounded-lg border border-slate-200 bg-slate-50 py-2 pr-3 pl-9 text-xs text-slate-900 outline-none transition focus:border-teal-500 focus:bg-white focus:ring-2 focus:ring-teal-500/20 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100 dark:focus:bg-slate-900"
            />
          </div>

          <div className="inline-flex rounded-lg border border-slate-200 bg-slate-50 p-0.5 text-xs dark:border-slate-700 dark:bg-slate-800">
            {(
              [
                ['all', t(lang, 'filterAllStates')],
                ['enabled', t(lang, 'filterStateEnabled')],
                ['disabled', t(lang, 'filterStateDisabled')],
              ] as const
            ).map(([val, label]) => (
              <button
                key={val}
                type="button"
                onClick={() => setStateFilter(val)}
                className={`rounded-md px-2.5 py-1 font-medium transition ${
                  stateFilter === val
                    ? 'bg-white text-slate-900 shadow-xs dark:bg-slate-700 dark:text-white'
                    : 'text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-100'
                }`}
              >
                {label}
              </button>
            ))}
          </div>

          <button
            type="button"
            onClick={() => setSlowdownOnly((v) => !v)}
            className={`inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition ${
              slowdownOnly
                ? 'border-rose-300 bg-rose-50 text-rose-700 dark:border-rose-700 dark:bg-rose-950/50 dark:text-rose-300'
                : 'border-slate-200 bg-white text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300'
            }`}
          >
            <Clock className="h-3.5 w-3.5" />
            {t(lang, 'filterHasSlowdown')}
          </button>
        </div>

        {/* Source filter chips */}
        <div className="flex flex-wrap gap-1.5">
          <button
            type="button"
            onClick={() => setSourceFilter('all')}
            className={`rounded-full px-2.5 py-1 text-[11px] font-medium transition ${
              sourceFilter === 'all'
                ? 'bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-900'
                : 'bg-slate-100 text-slate-600 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700'
            }`}
          >
            {t(lang, 'filterAllSources')} ({items.length})
          </button>
          {availableSources.map((src) => (
            <button
              key={src.source_kind}
              type="button"
              onClick={() => setSourceFilter(src.source_kind)}
              className={`rounded-full px-2.5 py-1 text-[11px] font-medium transition ${
                sourceFilter === src.source_kind
                  ? 'bg-teal-600 text-white'
                  : 'bg-slate-100 text-slate-600 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700'
              }`}
            >
              {t(lang, `src_${src.source_kind}` as TranslationKeys)} ({src.items.length})
            </button>
          ))}
        </div>
      </section>

      {/* Startup Table */}
      <section className="overflow-hidden rounded-2xl border border-slate-200/80 bg-white shadow-xs dark:border-slate-800 dark:bg-slate-900/75">
        {filteredItems.length === 0 ? (
          <div className="px-6 py-12 text-center text-sm text-slate-500 dark:text-slate-400">
            {t(lang, 'noStartupMatches')}
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full min-w-[920px] text-left text-xs">
              <thead className="border-b border-slate-100 bg-slate-50/80 font-medium text-slate-500 dark:border-slate-800 dark:bg-slate-800/50 dark:text-slate-400">
                <tr>
                  <th className="whitespace-nowrap px-4 py-3">{t(lang, 'colName')}</th>
                  <th className="whitespace-nowrap px-3 py-3">{t(lang, 'colPublisher')}</th>
                  <th className="whitespace-nowrap px-3 py-3">{t(lang, 'colSource')}</th>
                  <th className="whitespace-nowrap px-3 py-3">{t(lang, 'colTriggers')}</th>
                  <th className="whitespace-nowrap px-3 py-3">{t(lang, 'colObserved')}</th>
                  <th className="whitespace-nowrap px-3 py-3">{t(lang, 'colPath')}</th>
                  <th className="whitespace-nowrap px-4 py-3 text-right">{t(lang, 'colControl')}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100 dark:divide-slate-800/80">
                {filteredItems.map((item) => {
                  const locked = isLocked(item);
                  const isBusy = togglingItemId === item.id;
                  const isHighlighted = highlightedItemId === item.id;
                  const tooltip = getDisabledTooltip(item);

                  return (
                    <tr
                      key={item.id}
                      className={`transition ${
                        isHighlighted
                          ? 'bg-teal-50/70 dark:bg-teal-950/35'
                          : 'hover:bg-slate-50/70 dark:hover:bg-slate-800/40'
                      }`}
                    >
                      <td className="px-4 py-3">
                        <div className="flex items-center gap-1.5 font-semibold text-slate-900 dark:text-slate-100">
                          <span>{item.name}</span>
                          {item.exists === false && (
                            <span
                              title={t(lang, 'missingTargetBadge')}
                              className="inline-flex items-center gap-0.5 rounded bg-rose-50 px-1.5 py-0.5 text-[10px] font-medium text-rose-700 dark:bg-rose-950/60 dark:text-rose-300"
                            >
                              <AlertCircle className="h-3 w-3" />
                              {t(lang, 'missingTargetBadge')}
                            </span>
                          )}
                        </div>
                        {item.description && (
                          <div className="mt-0.5 max-w-xs truncate text-[11px] text-slate-500 dark:text-slate-400">
                            {item.description}
                          </div>
                        )}
                      </td>

                      <td className="px-3 py-3 text-slate-600 dark:text-slate-300">
                        <div>{item.publisher ?? '—'}</div>
                        <div className="text-[10px] text-slate-400 dark:text-slate-500">
                          {item.scope === 'machine'
                            ? t(lang, 'scopeMachine')
                            : t(lang, 'scopeCurrentUser')}
                        </div>
                      </td>

                      <td className="px-3 py-3">
                        <SourceBadge kind={item.source_kind} lang={lang} />
                      </td>

                      <td className="px-3 py-3">
                        <div className="flex flex-wrap gap-1">
                          {item.triggers.map((trig) => (
                            <TriggerChip key={trig} trigger={trig} lang={lang} />
                          ))}
                        </div>
                      </td>

                      <td className="px-3 py-3 tabular-nums">
                        {item.observed_delay_ms !== null || item.observed_launch_ms !== null ? (
                          <div className="space-y-0.5">
                            {item.observed_delay_ms !== null && (
                              <span className="inline-flex items-center whitespace-nowrap rounded bg-rose-50 px-1.5 py-0.5 text-[11px] font-semibold text-rose-700 dark:bg-rose-950/60 dark:text-rose-300">
                                {t(lang, 'observedDelayLabel')} {formatDuration(item.observed_delay_ms)}
                              </span>
                            )}
                            {item.observed_launch_ms !== null && (
                              <div className="whitespace-nowrap text-[11px] text-slate-500 dark:text-slate-400">
                                {t(lang, 'observedLaunchLabel')} {formatDuration(item.observed_launch_ms)}
                              </div>
                            )}
                          </div>
                        ) : (
                          <span className="text-slate-400">—</span>
                        )}
                      </td>

                      <td className="max-w-[210px] px-3 py-3">
                        <code
                          title={item.executable_path ?? item.command}
                          className="block truncate font-mono text-[11px] text-slate-500 dark:text-slate-400"
                        >
                          {item.executable_path ?? item.command}
                        </code>
                      </td>

                      <td className="px-4 py-3 text-right">
                        <div className="inline-flex items-center justify-end gap-2">
                          <CapabilityIcon capability={item.control_capability} lang={lang} />
                          <button
                            type="button"
                            role="switch"
                            aria-checked={item.state === 'enabled'}
                            aria-label={item.name}
                            disabled={locked || isBusy}
                            title={tooltip}
                            onClick={() => onToggleItem(item, item.state !== 'enabled')}
                            className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border-2 border-transparent transition focus:outline-none focus:ring-2 focus:ring-teal-500/40 ${
                              item.state === 'enabled'
                                ? 'bg-teal-600'
                                : 'bg-slate-300 dark:bg-slate-600'
                            } ${
                              locked || isBusy
                                ? 'cursor-not-allowed opacity-45'
                                : 'cursor-pointer'
                            }`}
                          >
                            <span
                              className={`pointer-events-none inline-block h-4 w-4 transform rounded-full bg-white shadow transition ${
                                item.state === 'enabled' ? 'translate-x-4' : 'translate-x-0'
                              }`}
                            />
                          </button>
                          {item.control_capability === 'elevation_required' && !locked && (
                            <span className="sr-only">{t(lang, 'capElevationTooltip')}</span>
                          )}
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}

        {/* Elevation hint footer */}
        <div className="flex items-center gap-2 border-t border-slate-100 bg-slate-50/60 px-4 py-2.5 text-[11px] text-slate-500 dark:border-slate-800 dark:bg-slate-800/30 dark:text-slate-400">
          <Shield className="h-3.5 w-3.5 text-amber-500" />
          <span>{t(lang, 'capElevationTooltip')}</span>
        </div>
      </section>
    </div>
  );
}
