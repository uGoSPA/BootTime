import { useEffect, useMemo, useRef, useState } from 'react';
import {
  AlertCircle,
  Clock,
  Loader2,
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
import { SegmentedControl } from '../components/ui/SegmentedControl';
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
  scanning?: boolean;
  includeAdvanced: boolean;
  onIncludeAdvancedChange: (value: boolean) => void;
  togglingItemId: string | null;
  onToggleItem: (item: StartupItem, enabled: boolean) => void;
  highlightedItemId?: string | null;
  highlightNonce?: number;
  lang: Lang;
}

export function StartupManagerPage({
  inventory,
  scanning = false,
  includeAdvanced,
  onIncludeAdvancedChange,
  togglingItemId,
  onToggleItem,
  highlightedItemId,
  highlightNonce = 0,
  lang,
}: StartupManagerPageProps) {
  const [search, setSearch] = useState('');
  const [sourceFilter, setSourceFilter] = useState<StartupSourceKind | 'all'>('all');
  const [stateFilter, setStateFilter] = useState<StartupState | 'all'>('all');
  const [slowdownOnly, setSlowdownOnly] = useState(false);
  const rowRefs = useRef<Map<string, HTMLTableRowElement>>(new Map());
  const lastScrolledKeyRef = useRef<string | null>(null);

  const items = inventory?.items ?? [];

  // When navigating here via "Manage item" (#4), clear any conflicting filter hiding the target row.
  useEffect(() => {
    if (!highlightedItemId) return;
    const target = items.find((item) => item.id === highlightedItemId);
    if (!target) return;

    if (sourceFilter !== 'all' && target.source_kind !== sourceFilter) {
      setSourceFilter('all');
    }
    if (stateFilter !== 'all' && target.state !== stateFilter) {
      setStateFilter('all');
    }
    if (
      slowdownOnly &&
      target.observed_delay_ms === null &&
      target.observed_launch_ms === null
    ) {
      setSlowdownOnly(false);
    }
    const q = search.trim().toLowerCase();
    if (q) {
      const matchesSearch =
        target.name.toLowerCase().includes(q) ||
        (target.publisher?.toLowerCase().includes(q) ?? false) ||
        (target.description?.toLowerCase().includes(q) ?? false) ||
        target.command.toLowerCase().includes(q) ||
        (target.executable_path?.toLowerCase().includes(q) ?? false);
      if (!matchesSearch) {
        setSearch('');
      }
    }
  }, [highlightedItemId, highlightNonce, items, search, sourceFilter, stateFilter, slowdownOnly]);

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

  // Smoothly scroll the highlighted startup item into view once rendered (#4).
  useEffect(() => {
    if (!highlightedItemId) {
      lastScrolledKeyRef.current = null;
      return;
    }
    const scrollKey = `${highlightedItemId}#${highlightNonce}`;
    if (lastScrolledKeyRef.current === scrollKey) return;
    const rowEl = rowRefs.current.get(highlightedItemId);
    if (!rowEl) return;
    lastScrolledKeyRef.current = scrollKey;
    if (typeof rowEl.scrollIntoView === 'function') {
      rowEl.scrollIntoView({ behavior: 'smooth', block: 'center' });
    }
  }, [highlightedItemId, highlightNonce, filteredItems]);

  const availableSources = useMemo(() => {
    return inventory?.sources ?? [];
  }, [inventory]);

  const filterKey = `${includeAdvanced ? 'adv' : 'std'}|${sourceFilter}|${stateFilter}|${slowdownOnly ? 'slow' : 'all'}|${search.trim() ? 'q' : ''}|${filteredItems.length === 0 ? 'empty' : 'rows'}`;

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
    <div className="space-y-5">
      {/* Header */}
      <header className="flex flex-wrap items-start justify-between gap-4 lg:flex-nowrap">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2.5">
            <h1 className="text-[24px] leading-tight font-semibold tracking-tight text-[var(--win-ink)]">
              {t(lang, 'startupTitle')}
            </h1>
            {scanning && (
              <span
                role="status"
                aria-live="polite"
                data-startup-scanning-pill="true"
                className="win-motion-tooltip inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--win-accent-stroke)] bg-[var(--win-accent-subtle)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-accent)]"
              >
                <Loader2 className="h-3 w-3 animate-spin" />
                {t(lang, 'startupScanning')}
              </span>
            )}
          </div>
          <p className="mt-1 text-[13px] text-[var(--win-ink-2)]">
            {t(lang, 'startupSubtitle')}
          </p>
        </div>

        {/* Advanced Autoruns Toggle */}
        <div
          data-icon-host="true"
          onClick={() => {
            onIncludeAdvancedChange(!includeAdvanced);
            setSourceFilter('all');
          }}
          className="win-card flex shrink-0 cursor-pointer items-center justify-between gap-3.5 px-3.5 py-2.5 transition-colors duration-150 hover:border-[var(--win-stroke-strong)]"
        >
          <div>
            <div className="flex items-center gap-1.5 text-[12.5px] font-medium text-[var(--win-ink)]">
              <SlidersHorizontal className="h-3.5 w-3.5 text-[var(--win-accent)]" />
              {t(lang, 'showAdvanced')}
            </div>
            <div className="text-[11px] text-[var(--win-ink-2)]">{t(lang, 'showAdvancedHint')}</div>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={includeAdvanced}
            aria-label={t(lang, 'showAdvanced')}
            data-startup-advanced-switch="true"
            onClick={(e) => {
              e.stopPropagation();
              onIncludeAdvancedChange(!includeAdvanced);
              setSourceFilter('all');
            }}
            className="win-switch cursor-pointer"
          >
            <span className="win-switch-thumb" />
          </button>
        </div>
      </header>

      {/* Source Coverage Strip */}
      {availableSources.length > 0 && (
        <section className="win-card p-3.5">
          <div className="mb-2 text-[11.5px] font-medium text-[var(--win-ink-2)]">
            {t(lang, 'coverageTitle')}
          </div>
          <div className="flex flex-wrap gap-2">
            {availableSources.map((src, srcIdx) => (
              <div
                key={src.source_id}
                title={src.error_message ?? undefined}
                style={{ animationDelay: `${Math.min(srcIdx * 28, 168)}ms` }}
                className="win-card-subtle win-chip-enter inline-flex items-center gap-2 px-2.5 py-1 text-[11.5px]"
              >
                <span className="font-medium text-[var(--win-ink)]">
                  {t(lang, `src_${src.source_kind}` as TranslationKeys)}
                </span>
                <span className="tabular-nums text-[var(--win-ink-3)]">{src.items.length}</span>
                <CoverageBadge status={src.status} lang={lang} />
              </div>
            ))}
          </div>
        </section>
      )}

      {/* Search & Filters */}
      <section className="win-card space-y-3 p-3.5">
        <div className="flex flex-wrap items-center gap-2.5">
          <div className="relative min-w-[240px] flex-1">
            <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-[var(--win-ink-3)]" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={t(lang, 'searchPlaceholder')}
              className="win-input w-full py-1.5 pr-3 pl-8 text-[12.5px]"
            />
          </div>

          <SegmentedControl
            ariaLabel={t(lang, 'filterAllStates')}
            size="sm"
            value={stateFilter}
            onChange={setStateFilter}
            options={[
              { value: 'all', label: t(lang, 'filterAllStates') },
              { value: 'enabled', label: t(lang, 'filterStateEnabled') },
              { value: 'disabled', label: t(lang, 'filterStateDisabled') },
            ]}
          />

          <button
            type="button"
            data-icon-host="true"
            aria-pressed={slowdownOnly}
            onClick={() => setSlowdownOnly((v) => !v)}
            className={`inline-flex items-center gap-1.5 rounded-[5px] border px-3 py-1.5 text-[12px] font-medium transition active:scale-[0.98] ${
              slowdownOnly
                ? 'border-[var(--win-danger-stroke)] bg-[var(--win-danger-bg)] text-[var(--win-danger)] hover:brightness-95'
                : 'win-control text-[var(--win-ink-2)]'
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
            className={`rounded-[4px] border px-2.5 py-1 text-[11px] font-medium transition-colors duration-150 active:scale-[0.97] ${
              sourceFilter === 'all'
                ? 'border-transparent bg-[var(--win-accent)] text-[var(--win-on-accent)]'
                : 'border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] text-[var(--win-ink-2)] hover:bg-[var(--win-hover)]'
            }`}
          >
            {t(lang, 'filterAllSources')} ({items.length})
          </button>
          {availableSources.map((src, srcIdx) => (
            <button
              key={src.source_kind}
              type="button"
              style={{ animationDelay: `${Math.min(srcIdx * 28, 168)}ms` }}
              onClick={() => setSourceFilter(src.source_kind)}
              className={`win-chip-enter rounded-[4px] border px-2.5 py-1 text-[11px] font-medium transition-colors duration-150 active:scale-[0.97] ${
                sourceFilter === src.source_kind
                  ? 'border-transparent bg-[var(--win-accent)] text-[var(--win-on-accent)]'
                  : 'border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] text-[var(--win-ink-2)] hover:bg-[var(--win-hover)]'
              }`}
            >
              {t(lang, `src_${src.source_kind}` as TranslationKeys)} ({src.items.length})
            </button>
          ))}
        </div>
      </section>

      {/* Startup Table */}
      <section className="win-card overflow-hidden">
        {filteredItems.length === 0 ? (
          <div
            key={filterKey}
            className="win-list-transition flex items-center justify-center gap-2 px-6 py-12 text-center text-[13px] text-[var(--win-ink-2)]"
          >
            {scanning && !inventory ? (
              <>
                <Loader2 className="h-4 w-4 animate-spin text-[var(--win-accent)]" />
                <span>{t(lang, 'startupScanning')}</span>
              </>
            ) : (
              t(lang, 'noStartupMatches')
            )}
          </div>
        ) : (
          <div
            className={`overflow-x-auto transition-opacity duration-200 ${
              scanning ? 'opacity-65' : 'opacity-100'
            }`}
          >
            <table className="w-full text-left text-[12px]">
              <thead className="win-table-head text-[11px] font-medium">
                <tr>
                  <th className="whitespace-nowrap px-3 py-2.5">{t(lang, 'colName')}</th>
                  <th className="whitespace-nowrap px-2.5 py-2.5">{t(lang, 'colPublisher')}</th>
                  <th className="whitespace-nowrap px-2.5 py-2.5">{t(lang, 'colSource')}</th>
                  <th className="whitespace-nowrap px-2.5 py-2.5">{t(lang, 'colTriggers')}</th>
                  <th className="whitespace-nowrap px-2.5 py-2.5">
                    <span
                      title={t(lang, 'colObservedTooltip')}
                      className="cursor-help underline decoration-dotted underline-offset-2"
                    >
                      {t(lang, 'colObserved')}
                    </span>
                  </th>
                  <th className="hidden whitespace-nowrap px-2.5 py-2.5 xl:table-cell">{t(lang, 'colPath')}</th>
                  <th className="whitespace-nowrap px-3 py-2.5 text-right">
                    {t(lang, 'colControl')}
                  </th>
                </tr>
              </thead>
              <tbody
                key={filterKey}
                className="win-list-transition divide-y divide-[var(--win-stroke)]"
              >
                {filteredItems.map((item, rowIdx) => {
                  const locked = isLocked(item);
                  const isBusy = togglingItemId === item.id;
                  const isHighlighted = highlightedItemId === item.id;
                  const enabled = item.state === 'enabled';
                  const tooltip = getDisabledTooltip(item);
                  const animateRow = rowIdx < 12;

                  return (
                    <tr
                      key={item.id}
                      ref={(el) => {
                        if (el) {
                          rowRefs.current.set(item.id, el);
                        } else {
                          rowRefs.current.delete(item.id);
                        }
                      }}
                      data-startup-item-id={item.id}
                      data-highlighted={isHighlighted ? 'true' : undefined}
                      style={
                        animateRow && !isHighlighted
                          ? { animationDelay: `${Math.min(rowIdx * 18, 180)}ms` }
                          : undefined
                      }
                      className={`relative transition ${
                        isHighlighted
                          ? 'win-highlight-pulse bg-[var(--win-accent-subtle)] shadow-[inset_3px_0_0_var(--win-accent)] ring-1 ring-inset ring-[var(--win-accent-stroke)]'
                          : `win-row-hover${animateRow ? ' win-row-enter' : ''}`
                      }`}
                    >
                      <td className="px-3 py-2.5">
                        <div className="flex flex-wrap items-center gap-1.5 font-medium text-[var(--win-ink)]">
                          <span className="truncate max-w-[180px]" title={item.name}>{item.name}</span>
                          {item.exists === false && (
                            <span
                              title={t(lang, 'missingTargetBadge')}
                              className="inline-flex shrink-0 items-center gap-0.5 rounded-[4px] border border-[var(--win-danger-stroke)] bg-[var(--win-danger-bg)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--win-danger)]"
                            >
                              <AlertCircle className="h-3 w-3" />
                              {t(lang, 'missingTargetBadge')}
                            </span>
                          )}
                        </div>
                        {item.description && (
                          <div className="mt-0.5 max-w-[200px] truncate text-[11px] text-[var(--win-ink-2)]" title={item.description}>
                            {item.description}
                          </div>
                        )}
                      </td>

                      <td className="max-w-[130px] px-2.5 py-2.5 text-[var(--win-ink-2)]">
                        <div className="truncate" title={item.publisher ?? undefined}>{item.publisher ?? '—'}</div>
                        <div className="truncate text-[10.5px] text-[var(--win-ink-3)]">
                          {item.scope === 'machine'
                            ? t(lang, 'scopeMachine')
                            : t(lang, 'scopeCurrentUser')}
                        </div>
                      </td>

                      <td className="px-2.5 py-2.5">
                        <SourceBadge kind={item.source_kind} lang={lang} />
                      </td>

                      <td className="px-2.5 py-2.5">
                        <div className="flex flex-wrap gap-1">
                          {item.triggers.map((trig) => (
                            <TriggerChip key={trig} trigger={trig} lang={lang} />
                          ))}
                        </div>
                      </td>

                      <td className="px-2.5 py-2.5 tabular-nums">
                        {item.observed_delay_ms !== null || item.observed_launch_ms !== null ? (
                          <div className="space-y-0.5">
                            {item.observed_delay_ms !== null && (
                              <span className="inline-flex items-center whitespace-nowrap rounded-[4px] border border-[var(--win-danger-stroke)] bg-[var(--win-danger-bg)] px-1.5 py-0.5 text-[11px] font-medium text-[var(--win-danger)]">
                                {t(lang, 'observedDelayLabel')}{' '}
                                {formatDuration(item.observed_delay_ms)}
                              </span>
                            )}
                            {item.observed_launch_ms !== null && (
                              <div className="whitespace-nowrap text-[11px] text-[var(--win-ink-2)]">
                                {t(lang, 'observedLaunchLabel')}{' '}
                                {formatDuration(item.observed_launch_ms)}
                              </div>
                            )}
                          </div>
                        ) : (
                          <span
                            title={t(lang, 'observedEmptyTooltip')}
                            className="cursor-help text-[var(--win-ink-3)]"
                          >
                            —
                          </span>
                        )}
                      </td>

                      <td className="hidden max-w-[160px] px-2.5 py-2.5 xl:table-cell">
                        <code
                          title={item.executable_path ?? item.command}
                          className="block truncate font-mono text-[11px] text-[var(--win-ink-2)]"
                        >
                          {item.executable_path ?? item.command}
                        </code>
                      </td>

                      <td className="px-3 py-2.5 text-right">
                        <div className="inline-flex items-center justify-end gap-2">
                          <CapabilityIcon capability={item.control_capability} lang={lang} />
                          {/* Authentic Windows 11 WinUI 3 / Argus ToggleSwitch */}
                          <button
                            type="button"
                            role="switch"
                            aria-checked={enabled}
                            aria-label={item.name}
                            disabled={locked || isBusy}
                            title={tooltip}
                            onClick={() => onToggleItem(item, !enabled)}
                            className={`win-switch ${locked || isBusy ? 'cursor-not-allowed' : 'cursor-pointer'}`}
                          >
                            <span className="win-switch-thumb" />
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
        <div className="flex items-center gap-2 border-t border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] px-4 py-2 text-[11px] text-[var(--win-ink-2)]">
          <Shield className="h-3.5 w-3.5 text-[var(--win-warning)]" />
          <span>{t(lang, 'capElevationTooltip')}</span>
        </div>
      </section>
    </div>
  );
}
