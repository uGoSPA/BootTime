import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import {
  ArrowRight,
  BellOff,
  CheckCircle2,
  ChevronDown,
  Download,
  ExternalLink,
  GitBranch,
  Keyboard,
  Layers,
  RefreshCw,
  Scale,
  ShieldCheck,
  Sparkles,
  Tag,
} from 'lucide-react';
import logoUrl from '../assets/boottime.svg?inline';
import {
  editionLabel,
  ReleaseNotesView,
  UpdateProgressBanner,
} from '../components/UpdateModal';
import {
  APP_VERSION,
  getLocalizedReleaseNotes,
  getReleaseHighlights,
  WHATS_NEW_RELEASES,
} from '../data/whatsNew';
import { t, type Lang, type TranslationKeys } from '../i18n';
import type { UpdateCheckResult, UpdateProgress, UpdateSettings } from '../types/boottime';
import { formatDateTime } from '../utils/format';
import {
  computeVisibleVersionTabs,
  estimateVisibleVersionTabCount,
} from '../utils/versionTabs';

const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

export { APP_VERSION };

const REPO_URL = 'https://github.com/uGoSPA/BootTime';
const RELEASES_URL = `${REPO_URL}/releases`;
const ISSUES_URL = `${REPO_URL}/issues`;

interface AboutPageProps {
  lang: Lang;
  updateSettings?: UpdateSettings | null;
  updateCheck?: UpdateCheckResult | null;
  checkingUpdate?: boolean;
  applyingUpdate?: boolean;
  updateProgress?: UpdateProgress | null;
  onCheckForUpdates?: () => void;
  onOpenUpdateModal?: () => void;
  onApplyUpdate?: () => void;
  onClearSkippedVersion?: () => void;
  onOpenExternalUrl?: (url: string) => void;
}

export function AboutPage({
  lang,
  updateSettings = null,
  updateCheck = null,
  checkingUpdate = false,
  applyingUpdate = false,
  updateProgress = null,
  onCheckForUpdates,
  onOpenUpdateModal,
  onApplyUpdate,
  onClearSkippedVersion,
  onOpenExternalUrl,
}: AboutPageProps) {
  const currentVersion = updateSettings?.current_version ?? APP_VERSION;
  const incomingRelease = updateCheck?.update_available ? updateCheck.latest : null;
  const [selectedTab, setSelectedTab] = useState<string>(
    incomingRelease ? `incoming:${incomingRelease.version}` : currentVersion,
  );
  const [overflowOpen, setOverflowOpen] = useState(false);
  const [maxVisibleTabs, setMaxVisibleTabs] = useState(7);
  const tabRowRef = useRef<HTMLDivElement>(null);
  const overflowWrapRef = useRef<HTMLDivElement>(null);

  useIsoLayoutEffect(() => {
    const el = tabRowRef.current;
    if (!el) return;
    const updateCapacity = () => {
      const width = el.getBoundingClientRect().width;
      if (width > 0) {
        setMaxVisibleTabs(estimateVisibleVersionTabCount(width, Boolean(incomingRelease)));
      }
    };
    updateCapacity();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(updateCapacity);
    observer.observe(el);
    return () => observer.disconnect();
  }, [incomingRelease]);

  useEffect(() => {
    if (!overflowOpen) return;
    const onPointerDown = (event: MouseEvent) => {
      if (
        overflowWrapRef.current &&
        event.target instanceof Node &&
        !overflowWrapRef.current.contains(event.target)
      ) {
        setOverflowOpen(false);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.stopPropagation();
        setOverflowOpen(false);
      }
    };
    window.addEventListener('mousedown', onPointerDown);
    window.addEventListener('keydown', onKeyDown, true);
    return () => {
      window.removeEventListener('mousedown', onPointerDown);
      window.removeEventListener('keydown', onKeyDown, true);
    };
  }, [overflowOpen]);

  const { visibleTabs, overflowTabs, selectedOverflowTab } = computeVisibleVersionTabs({
    incomingVersion: incomingRelease?.version ?? null,
    builtInVersions: WHATS_NEW_RELEASES,
    currentVersion,
    selectedTab,
    maxVisibleCount: maxVisibleTabs,
  });

  const techRows: Array<{ label: TranslationKeys; value: TranslationKeys }> = [
    { label: 'aboutEngineLabel', value: 'aboutEngineValue' },
    { label: 'aboutUiLabel', value: 'aboutUiValue' },
    { label: 'aboutCliLabel', value: 'aboutCliValue' },
    { label: 'aboutFootprintLabel', value: 'aboutFootprintValue' },
  ];

  const shortcuts: Array<{ keys: string; label: TranslationKeys }> = [
    { keys: 'Ctrl+1', label: 'navOverview' },
    { keys: 'Ctrl+2', label: 'navWaterfall' },
    { keys: 'Ctrl+3', label: 'navStartup' },
    { keys: 'Ctrl+4', label: 'navSettings' },
    { keys: 'Ctrl+5', label: 'navAbout' },
    { keys: 'Esc', label: 'shortcutMinimizeWindow' },
    { keys: 'Ctrl+W', label: 'shortcutCloseWindow' },
    { keys: t(lang, 'shortcutMouseBackKey'), label: 'shortcutNavBack' },
    { keys: t(lang, 'shortcutMouseForwardKey'), label: 'shortcutNavForward' },
  ];

  const handleLinkClick = (event: React.MouseEvent<HTMLAnchorElement>, url: string) => {
    if (onOpenExternalUrl) {
      event.preventDefault();
      onOpenExternalUrl(url);
    }
  };

  const activeIncoming =
    incomingRelease && selectedTab === `incoming:${incomingRelease.version}`;
  const selectedBuiltIn =
    WHATS_NEW_RELEASES.find((r) => r.version === selectedTab) ?? WHATS_NEW_RELEASES[0];

  const skippedVersion = updateSettings?.skipped_version ?? null;
  const lastChecked = updateCheck?.checked_at_utc ?? updateSettings?.last_checked_utc ?? null;

  return (
    <div className="space-y-5">
      <header>
        <h1 className="text-[24px] leading-tight font-semibold tracking-tight text-[var(--win-ink)]">
          {t(lang, 'aboutTitle')}
        </h1>
        <p className="mt-1 text-[13px] text-[var(--win-ink-2)]">{t(lang, 'aboutSubtitle')}</p>
      </header>

      {/* Identity Card */}
      <section className="win-card p-5">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-4">
            <img src={logoUrl} alt="BootTime" className="h-14 w-14 shrink-0 select-none" />
            <div>
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-[18px] font-semibold tracking-tight text-[var(--win-ink)]">
                  {t(lang, 'appTitle')}
                </h2>
                <span className="inline-flex items-center gap-1 rounded-[4px] border border-[var(--win-accent-stroke)] bg-[var(--win-accent-subtle)] px-2 py-0.5 font-mono text-[11px] font-medium text-[var(--win-accent)]">
                  <Tag className="h-3 w-3" />
                  {t(lang, 'aboutVersionLabel')} v{APP_VERSION}
                </span>
                {updateSettings && (
                  <span className="rounded-[4px] border border-[var(--win-stroke-strong)] bg-[var(--win-layer-subtle)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-ink-2)]">
                    {editionLabel(lang, updateSettings.edition)}
                  </span>
                )}
              </div>
              <p className="mt-1 max-w-xl text-[12.5px] text-[var(--win-ink-2)]">
                {t(lang, 'aboutSubtitle')}
              </p>
            </div>
          </div>

          <div className="flex flex-wrap gap-2">
            <a
              href={REPO_URL}
              target="_blank"
              rel="noopener noreferrer"
              onClick={(e) => handleLinkClick(e, REPO_URL)}
              className="win-control inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium no-underline"
            >
              <GitBranch className="h-3.5 w-3.5 text-[var(--win-accent)]" />
              {t(lang, 'aboutRepoBtn')}
              <ExternalLink data-icon-motion="external" className="h-3 w-3 text-[var(--win-ink-3)]" />
            </a>
            <a
              href={RELEASES_URL}
              target="_blank"
              rel="noopener noreferrer"
              onClick={(e) => handleLinkClick(e, RELEASES_URL)}
              className="win-control inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium no-underline"
            >
              {t(lang, 'aboutReleasesBtn')}
              <ExternalLink data-icon-motion="external" className="h-3 w-3 text-[var(--win-ink-3)]" />
            </a>
            <a
              href={ISSUES_URL}
              target="_blank"
              rel="noopener noreferrer"
              onClick={(e) => handleLinkClick(e, ISSUES_URL)}
              className="win-control inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium no-underline"
            >
              {t(lang, 'aboutIssuesBtn')}
              <ExternalLink data-icon-motion="external" className="h-3 w-3 text-[var(--win-ink-3)]" />
            </a>
          </div>
        </div>
      </section>

      {/* Software Updates Card */}
      <section className="win-card p-5" aria-label={t(lang, 'updateCardTitle')}>
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <Download className="h-4 w-4 text-[var(--win-accent)]" />
              <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
                {t(lang, 'updateCardTitle')}
              </h2>
              {updateSettings && (
                <span
                  className={`rounded-[4px] border px-2 py-0.5 text-[10.5px] font-medium ${
                    updateSettings.auto_check_updates
                      ? 'border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] text-[var(--win-success)]'
                      : 'border-[var(--win-stroke-strong)] bg-[var(--win-layer-subtle)] text-[var(--win-ink-2)]'
                  }`}
                >
                  {updateSettings.auto_check_updates
                    ? t(lang, 'updateAutoCheckOnBadge')
                    : t(lang, 'updateAutoCheckOffBadge')}
                </span>
              )}
              {updateSettings?.include_prereleases && (
                <span
                  data-update-channel-badge="beta"
                  className="rounded-[4px] border border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] px-2 py-0.5 text-[10.5px] font-medium text-[var(--win-warning)]"
                >
                  {t(lang, 'updateChannelBetaBadge')}
                </span>
              )}
            </div>
            <p className="mt-1 max-w-2xl text-[12px] leading-relaxed text-[var(--win-ink-2)]">
              {t(lang, 'updateCardSubtitle')}
            </p>

            <div className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-1.5 text-[12px]">
              {incomingRelease ? (
                <span className="inline-flex flex-wrap items-center gap-1.5 font-medium text-[var(--win-accent)]">
                  <Sparkles className="h-3.5 w-3.5" />
                  <span>
                    {t(lang, 'updateAvailableStatus', {
                      current: APP_VERSION,
                      latest: incomingRelease.version,
                    })}
                  </span>
                  {incomingRelease.prerelease && (
                    <span
                      data-release-prerelease-badge="true"
                      className="rounded-[4px] border border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] px-1.5 py-0.5 text-[10.5px] font-medium text-[var(--win-warning)]"
                    >
                      {t(lang, 'updatePrereleaseBadge')}
                    </span>
                  )}
                </span>
              ) : updateCheck ? (
                <span className="inline-flex items-center gap-1.5 font-medium text-[var(--win-success)]">
                  <CheckCircle2 className="h-3.5 w-3.5" />
                  {t(lang, 'updateUpToDate', { version: APP_VERSION })}
                </span>
              ) : null}

              <span className="tabular-nums text-[11.5px] text-[var(--win-ink-2)]">
                {t(lang, 'updateLastCheckedLabel')}:{' '}
                <strong className="font-medium text-[var(--win-ink)]">
                  {lastChecked ? formatDateTime(lastChecked, lang) : t(lang, 'updateNeverChecked')}
                </strong>
              </span>
            </div>

            {skippedVersion && (
              <div className="mt-2.5 flex flex-wrap items-center gap-2 text-[11.5px] text-[var(--win-ink-2)]">
                <BellOff className="h-3.5 w-3.5 shrink-0" />
                <span>{t(lang, 'updateSkippedLabel', { version: skippedVersion })}</span>
                {onClearSkippedVersion && (
                  <button
                    type="button"
                    onClick={onClearSkippedVersion}
                    className="font-medium text-[var(--win-accent)] hover:underline"
                  >
                    {t(lang, 'updateRestoreReminderBtn')}
                  </button>
                )}
              </div>
            )}
          </div>

          <div className="flex flex-wrap gap-2">
            {incomingRelease && onOpenUpdateModal && (
              <button
                type="button"
                onClick={onOpenUpdateModal}
                className="win-control inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium"
              >
                {t(lang, 'updateViewNotesBtn')}
              </button>
            )}
            {incomingRelease && onApplyUpdate && (
              <button
                type="button"
                disabled={applyingUpdate}
                onClick={onApplyUpdate}
                className="win-btn-accent inline-flex items-center gap-1.5 px-3.5 py-1.5 text-[12px] font-medium disabled:opacity-55"
              >
                {applyingUpdate ? (
                  <RefreshCw className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Download data-icon-motion="download" className="h-3.5 w-3.5" />
                )}
                {applyingUpdate ? t(lang, 'updateApplyingBtn') : t(lang, 'updateNowBtn')}
              </button>
            )}
            <button
              type="button"
              disabled={checkingUpdate || applyingUpdate || !onCheckForUpdates}
              onClick={onCheckForUpdates}
              className={`${
                incomingRelease ? 'win-control' : 'win-btn-accent'
              } inline-flex items-center gap-1.5 px-3.5 py-1.5 text-[12px] font-medium disabled:cursor-not-allowed disabled:opacity-55`}
            >
              <RefreshCw
                data-icon-motion="refresh"
                className={`h-3.5 w-3.5 ${checkingUpdate ? 'animate-spin' : ''}`}
              />
              {checkingUpdate ? t(lang, 'updateCheckingBtn') : t(lang, 'updateCheckBtn')}
            </button>
          </div>
        </div>

        <UpdateProgressBanner
          applying={applyingUpdate}
          progress={updateProgress}
          lang={lang}
          className="mt-4"
        />
      </section>

      {/* What's New Card */}
      <section className="win-card p-5" aria-label={t(lang, 'whatsNewTitle')}>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Sparkles className="h-4 w-4 text-[var(--win-accent)]" />
            <div>
              <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
                {t(lang, 'whatsNewTitle')}
              </h2>
              <p className="text-[11.5px] text-[var(--win-ink-2)]">{t(lang, 'whatsNewSubtitle')}</p>
            </div>
          </div>
        </div>

        <div
          ref={tabRowRef}
          data-whats-new-tabs="single-row"
          className="mt-3.5 flex flex-nowrap items-center gap-1.5"
        >
          {visibleTabs.map((tab) => {
            const active = tab.isIncoming ? Boolean(activeIncoming) : !activeIncoming && selectedBuiltIn.version === tab.version;
            return (
              <button
                key={tab.id}
                type="button"
                data-version-tab={tab.id}
                onClick={() => {
                  setSelectedTab(tab.id);
                  setOverflowOpen(false);
                }}
                className={`inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-[4px] border px-2.5 py-1 font-mono text-[11.5px] font-medium transition ${
                  active
                    ? 'border-[var(--win-accent)] bg-[var(--win-accent-subtle)] text-[var(--win-accent)]'
                    : 'border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] text-[var(--win-ink-2)] hover:text-[var(--win-ink)]'
                }`}
              >
                {tab.isIncoming
                  ? t(lang, 'whatsNewIncomingTab', { version: tab.version })
                  : tab.isCurrent
                    ? t(lang, 'whatsNewCurrentTab', { version: tab.version })
                    : `v${tab.version}`}
              </button>
            );
          })}

          {overflowTabs.length > 0 && (
            <div ref={overflowWrapRef} className="relative shrink-0">
              <button
                type="button"
                data-whats-new-more="true"
                aria-haspopup="menu"
                aria-expanded={overflowOpen}
                onClick={() => setOverflowOpen((open) => !open)}
                className={`inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-[4px] border px-2.5 py-1 font-mono text-[11.5px] font-medium transition ${
                  selectedOverflowTab
                    ? 'border-[var(--win-accent)] bg-[var(--win-accent-subtle)] text-[var(--win-accent)]'
                    : 'border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] text-[var(--win-ink-2)] hover:text-[var(--win-ink)]'
                }`}
              >
                <span>
                  {selectedOverflowTab
                    ? `v${selectedOverflowTab.version}`
                    : t(lang, 'whatsNewMoreBtn', { count: overflowTabs.length })}
                </span>
                <ChevronDown
                  className={`h-3.5 w-3.5 transition-transform ${overflowOpen ? 'rotate-180' : ''}`}
                />
              </button>

              {overflowOpen && (
                <div
                  role="menu"
                  aria-label={t(lang, 'whatsNewOverflowAria')}
                  className="win-popover win-motion-tooltip absolute right-0 z-30 mt-1.5 max-h-64 w-48 overflow-y-auto rounded-lg border border-[var(--win-stroke-strong)] bg-[var(--win-flyout)] p-1 shadow-lg"
                >
                  {overflowTabs.map((tab) => {
                    const active = selectedTab === tab.id;
                    return (
                      <button
                        key={tab.id}
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          setSelectedTab(tab.id);
                          setOverflowOpen(false);
                        }}
                        className={`flex w-full items-center justify-between gap-2 rounded-[5px] px-2.5 py-1.5 text-left font-mono text-[11.5px] transition ${
                          active
                            ? 'bg-[var(--win-accent-subtle)] font-semibold text-[var(--win-accent)]'
                            : 'text-[var(--win-ink)] hover:bg-[var(--win-hover)]'
                        }`}
                      >
                        <span>v{tab.version}</span>
                        {tab.date && (
                          <span className="text-[10px] font-normal tabular-nums text-[var(--win-ink-3)]">
                            {tab.date}
                          </span>
                        )}
                      </button>
                    );
                  })}
                </div>
              )}
            </div>
          )}
        </div>

        <div key={selectedTab} className="mt-3.5">
          {activeIncoming && incomingRelease ? (
            <div>
              <div className="mb-2.5 flex flex-wrap items-center gap-2 text-[12px]">
                <span className="font-semibold text-[var(--win-ink)]">{incomingRelease.name}</span>
                <span className="inline-flex items-center gap-1 font-mono text-[11px] text-[var(--win-accent)]">
                  v{APP_VERSION} <ArrowRight className="h-3 w-3" /> v{incomingRelease.version}
                </span>
                {incomingRelease.published_at && (
                  <span className="tabular-nums text-[11px] text-[var(--win-ink-2)]">
                    {formatDateTime(incomingRelease.published_at, lang)}
                  </span>
                )}
              </div>
              {(() => {
                const localized = getLocalizedReleaseNotes(incomingRelease, lang);
                return localized ? (
                  <ReleaseNotesView
                    body={localized}
                    layout="grid"
                    defaultGroupTitle={t(lang, 'whatsNewDefaultGroup')}
                  />
                ) : (
                  <p className="text-[12px] text-[var(--win-ink-2)]">{t(lang, 'updateNoNotes')}</p>
                );
              })()}
            </div>
          ) : (
            <div>
              <div className="mb-2.5 flex flex-wrap items-center gap-2 text-[12px]">
                <span className="font-mono font-semibold text-[var(--win-ink)]">
                  v{selectedBuiltIn.version}
                </span>
                <span className="tabular-nums text-[11px] text-[var(--win-ink-2)]">
                  {selectedBuiltIn.date}
                </span>
              </div>
              <ReleaseNotesView
                body={getReleaseHighlights(selectedBuiltIn, lang)
                  .map((line) => `- ${line}`)
                  .join('\n')}
                layout="grid"
                defaultGroupTitle={t(lang, 'whatsNewDefaultGroup')}
              />
            </div>
          )}
        </div>
      </section>

      {/* Architecture & Runtime (separate full-width card, #5) */}
      <section className="win-card p-5" data-about-card="architecture">
        <div className="flex items-center gap-2">
          <Layers className="h-4 w-4 text-[var(--win-accent)]" />
          <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
            {t(lang, 'aboutTechTitle')}
          </h2>
        </div>
        <dl className="mt-4 divide-y divide-[var(--win-stroke)]">
          {techRows.map((row) => (
            <div
              key={row.label}
              className="flex flex-wrap items-baseline justify-between gap-2 py-2.5 text-[12.5px] first:pt-0 last:pb-0"
            >
              <dt className="text-[var(--win-ink-2)]">{t(lang, row.label)}</dt>
              <dd className="text-right font-medium text-[var(--win-ink)]">
                {t(lang, row.value)}
              </dd>
            </div>
          ))}
        </dl>
      </section>

      {/* Keyboard & Mouse Shortcuts (separate full-width card, #5) */}
      <section className="win-card p-5" data-about-card="shortcuts">
        <div className="flex items-center gap-2">
          <Keyboard className="h-4 w-4 text-[var(--win-accent)]" />
          <h2 className="text-[15px] font-semibold text-[var(--win-ink)]">
            {t(lang, 'aboutShortcutsTitle')}
          </h2>
        </div>
        <ul className="mt-4 grid grid-cols-1 gap-x-8 gap-y-0.5 md:grid-cols-2">
          {shortcuts.map((item) => (
            <li
              key={item.label}
              className="flex items-center justify-between gap-3 border-b border-[var(--win-stroke)] py-2 text-[12.5px] last:border-b-0 md:[&:nth-last-child(2):nth-child(odd)]:border-b-0"
            >
              <span className="text-[var(--win-ink-2)]">{t(lang, item.label)}</span>
              <kbd className="shrink-0 rounded-[4px] border border-[var(--win-control-stroke)] border-b-[var(--win-control-stroke-bottom)] bg-[var(--win-control)] px-2 py-0.5 font-mono text-[11px] font-medium text-[var(--win-ink)]">
                {item.keys}
              </kbd>
            </li>
          ))}
        </ul>
      </section>

      {/* Privacy & License */}
      <section className="win-card space-y-4 p-5">
        <div className="flex items-start gap-2.5">
          <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-[var(--win-success)]" />
          <div>
            <h2 className="text-[14px] font-semibold text-[var(--win-ink)]">
              {t(lang, 'aboutSafetyTitle')}
            </h2>
            <p className="mt-1 text-[12.5px] leading-relaxed text-[var(--win-ink-2)]">
              {t(lang, 'aboutPrivacyBody')}
            </p>
          </div>
        </div>

        <div className="border-t border-[var(--win-stroke)] pt-4">
          <div className="flex items-start gap-2.5">
            <Scale className="mt-0.5 h-4 w-4 shrink-0 text-[var(--win-ink-2)]" />
            <div>
              <h2 className="text-[14px] font-semibold text-[var(--win-ink)]">
                {t(lang, 'aboutLicenseTitle')}
              </h2>
              <p className="mt-1 text-[12.5px] leading-relaxed text-[var(--win-ink-2)]">
                {t(lang, 'aboutLicenseBody')}
              </p>
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}
