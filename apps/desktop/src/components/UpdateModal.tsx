import {
  ArrowRight,
  BellOff,
  Download,
  ExternalLink,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  X,
} from 'lucide-react';
import logoUrl from '../assets/boottime.svg?inline';
import {
  getLocalizedReleaseNotes,
  parseInlineMarkdown,
  parseStructuredReleaseNotes,
  type ReleaseNoteGroupKind,
} from '../data/whatsNew';
import { t, type Lang, type TranslationKeys } from '../i18n';
import type { InstallEdition, ReleaseInfo, UpdateProgress } from '../types/boottime';
import { formatBytes, formatDateTime } from '../utils/format';
import { DialogSurface } from './ui/DialogSurface';

interface UpdateModalProps {
  open: boolean;
  currentVersion: string;
  edition: InstallEdition;
  assetName: string | null;
  release: ReleaseInfo;
  applying: boolean;
  progress?: UpdateProgress | null;
  lang: Lang;
  onUpdateNow: () => void;
  onOpenGitHub: () => void;
  onRemindLater: () => void;
  onSkipVersion: (version: string) => void;
  onOpenSettings: () => void;
}

const STAGE_LABEL_KEYS: Record<UpdateProgress['stage'], TranslationKeys> = {
  preparing: 'updateStagePreparing',
  downloading_checksums: 'updateStageChecksums',
  downloading_asset: 'updateStageDownloading',
  verifying_checksum: 'updateStageVerifying',
  extracting: 'updateStageExtracting',
  launching: 'updateStageLaunching',
  completed: 'updateStageCompleted',
};

export function editionLabel(lang: Lang, edition: InstallEdition): string {
  switch (edition) {
    case 'full_installed':
      return t(lang, 'updateEditionInstalled');
    case 'full_portable':
      return t(lang, 'updateEditionPortable');
    case 'cli_only':
      return t(lang, 'updateEditionCli');
  }
}

export function FormattedInlineText({ text }: { text: string }) {
  const segments = parseInlineMarkdown(text);
  return (
    <>
      {segments.map((seg, idx) => {
        if (seg.kind === 'bold') {
          return (
            <strong key={idx} className="font-semibold text-[var(--win-ink)]">
              {seg.text}
            </strong>
          );
        }
        if (seg.kind === 'code') {
          return (
            <code
              key={idx}
              className="rounded-[3px] border border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] px-1 py-0.5 font-mono text-[11px] text-[var(--win-ink)]"
            >
              {seg.text}
            </code>
          );
        }
        return <span key={idx}>{seg.text}</span>;
      })}
    </>
  );
}

const GROUP_PILL_STYLES: Record<
  ReleaseNoteGroupKind,
  { badge: string; dot: string; cardAccent: string; titleAccent: string }
> = {
  feature: {
    badge:
      'border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] text-[var(--win-success)]',
    dot: 'bg-[var(--win-success)]',
    cardAccent: 'border-[var(--win-success-stroke)] hover:border-[var(--win-success)]',
    titleAccent: 'text-[var(--win-success)]',
  },
  improvement: {
    badge:
      'border-[var(--win-accent-stroke)] bg-[var(--win-accent-subtle)] text-[var(--win-accent)]',
    dot: 'bg-[var(--win-accent)]',
    cardAccent: 'border-[var(--win-accent-stroke)] hover:border-[var(--win-accent)]',
    titleAccent: 'text-[var(--win-accent)]',
  },
  fix: {
    badge:
      'border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] text-[var(--win-warning)]',
    dot: 'bg-[var(--win-warning)]',
    cardAccent: 'border-[var(--win-warning-stroke)] hover:border-[var(--win-warning)]',
    titleAccent: 'text-[var(--win-warning)]',
  },
  other: {
    badge:
      'border-[var(--win-stroke-strong)] bg-[var(--win-layer-subtle)] text-[var(--win-ink-2)]',
    dot: 'bg-[var(--win-ink-3)]',
    cardAccent: 'border-[var(--win-stroke-strong)] hover:border-[var(--win-accent-stroke)]',
    titleAccent: 'text-[var(--win-ink)]',
  },
};

export function ReleaseNotesView({
  body,
  layout = 'stack',
  defaultGroupTitle = 'Highlights',
}: {
  body: string;
  layout?: 'grid' | 'stack';
  defaultGroupTitle?: string;
}) {
  const structured = parseStructuredReleaseNotes(body, defaultGroupTitle);
  if (structured.intro.length === 0 && structured.groups.length === 0) {
    return null;
  }

  let cardIndex = 0;

  return (
    <div className="space-y-3.5 text-[12.5px] leading-relaxed text-[var(--win-ink-2)]">
      {structured.intro.length > 0 && (
        <div className="space-y-2">
          {structured.intro.map((para, idx) => (
            <p key={idx} className="text-[var(--win-ink-2)]">
              <FormattedInlineText text={para} />
            </p>
          ))}
        </div>
      )}

      {structured.groups.map((group, groupIdx) => {
        const tone = GROUP_PILL_STYLES[group.kind];
        return (
          <div key={`${group.title}-${groupIdx}`} className="space-y-2.5">
            <div className="flex items-center gap-2">
              <span
                className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[11px] font-semibold ${tone.badge}`}
              >
                <span aria-hidden="true" className={`h-1.5 w-1.5 rounded-full ${tone.dot}`} />
                <span>{group.title}</span>
                <span className="font-mono tabular-nums opacity-75">{group.items.length}</span>
              </span>
            </div>

            <div
              className={
                layout === 'grid' ? 'grid grid-cols-1 gap-3 md:grid-cols-2' : 'space-y-2.5'
              }
            >
              {group.items.map((item, itemIdx) => {
                const staggerIdx = cardIndex++;
                const isLeadCard = groupIdx === 0 && itemIdx === 0;
                return (
                  <article
                    key={itemIdx}
                    data-release-card="true"
                    style={{ animationDelay: `${Math.min(staggerIdx * 55, 330)}ms` }}
                    className={`win-motion-card-rise rounded-lg border px-3.5 py-3 transition ${
                      isLeadCard
                        ? `${tone.cardAccent} bg-[var(--win-card)]`
                        : 'border-[var(--win-stroke)] bg-[var(--win-card)] hover:border-[var(--win-stroke-strong)]'
                    }`}
                  >
                    {item.title && (
                      <h4
                        className={`mb-1 text-[13px] font-semibold tracking-tight ${
                          isLeadCard ? tone.titleAccent : 'text-[var(--win-ink)]'
                        }`}
                      >
                        <FormattedInlineText text={item.title} />
                      </h4>
                    )}
                    <p className="text-[12px] leading-relaxed text-[var(--win-ink-2)]">
                      <FormattedInlineText text={item.body} />
                    </p>
                  </article>
                );
              })}
            </div>
          </div>
        );
      })}
    </div>
  );
}

export function UpdateProgressBanner({
  applying,
  progress = null,
  lang,
  className = 'mt-3.5',
}: {
  applying: boolean;
  progress?: UpdateProgress | null;
  lang: Lang;
  className?: string;
}) {
  if (!applying && !progress) return null;
  const progressPercent =
    progress?.percent !== null && progress?.percent !== undefined
      ? Math.max(0, Math.min(100, Math.round(progress.percent)))
      : applying
        ? 4
        : 0;
  const stageText = progress
    ? t(lang, STAGE_LABEL_KEYS[progress.stage])
    : t(lang, 'updateStagePreparing');
  const byteSummary =
    progress && progress.stage === 'downloading_asset' && progress.downloaded_bytes > 0
      ? progress.total_bytes
        ? `${formatBytes(progress.downloaded_bytes)} / ${formatBytes(progress.total_bytes)}`
        : formatBytes(progress.downloaded_bytes)
      : null;

  return (
    <div
      data-update-progress="true"
      className={`${className} rounded-lg border border-[var(--win-accent-stroke)] bg-[var(--win-accent-subtle)] px-3.5 py-2.5`}
    >
      <div className="flex items-center justify-between gap-2 text-[11.5px]">
        <span className="font-medium text-[var(--win-ink)]">{stageText}</span>
        <span className="flex items-center gap-2 font-mono text-[11px] tabular-nums text-[var(--win-ink-2)]">
          {byteSummary && <span>{byteSummary}</span>}
          <span className="font-semibold text-[var(--win-accent)]">{progressPercent}%</span>
        </span>
      </div>
      <div
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={progressPercent}
        aria-label={stageText}
        className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[var(--win-stroke-strong)]"
      >
        <div
          className="h-full rounded-full bg-[var(--win-accent)] transition-[width] duration-200 ease-out"
          style={{ width: `${progressPercent}%` }}
        />
      </div>
    </div>
  );
}

export function UpdateModal({
  open,
  currentVersion,
  edition,
  assetName,
  release,
  applying,
  progress = null,
  lang,
  onUpdateNow,
  onOpenGitHub,
  onRemindLater,
  onSkipVersion,
  onOpenSettings,
}: UpdateModalProps) {
  return (
    <DialogSurface
      open={open}
      onClose={onRemindLater}
      dismissible={!applying}
      labelledBy="update-modal-title"
    >
        {/* Header */}
        <div className="flex items-start justify-between gap-3 border-b border-[var(--win-stroke)] px-5 py-4">
          <div className="flex items-center gap-3">
            <img src={logoUrl} alt="BootTime" className="h-10 w-10 shrink-0 select-none" />
            <div>
              <div className="flex flex-wrap items-center gap-2">
                <h2
                  id="update-modal-title"
                  className="text-[16px] font-semibold tracking-tight text-[var(--win-ink)]"
                >
                  {t(lang, 'updateModalTitle')}
                </h2>
                <span className="inline-flex items-center gap-1 rounded-[4px] border border-[var(--win-accent-stroke)] bg-[var(--win-accent-subtle)] px-2 py-0.5 font-mono text-[11px] font-medium text-[var(--win-accent)]">
                  v{currentVersion}
                  <ArrowRight className="h-3 w-3" />v{release.version}
                </span>
              </div>
              <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11.5px] text-[var(--win-ink-2)]">
                <span>{editionLabel(lang, edition)}</span>
                {release.published_at && (
                  <span className="tabular-nums">
                    {formatDateTime(release.published_at, lang)}
                  </span>
                )}
              </div>
            </div>
          </div>

          <button
            type="button"
            disabled={applying}
            onClick={onRemindLater}
            aria-label={t(lang, 'dismiss')}
            className="win-nav-item rounded-md p-1.5 text-[var(--win-ink-2)] disabled:opacity-45"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Body: What's New */}
        <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-5 py-4">
          <div className="mb-2.5 flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-1.5 text-[12.5px] font-semibold text-[var(--win-ink)]">
              <Sparkles className="h-3.5 w-3.5 text-[var(--win-accent)]" />
              {t(lang, 'whatsNewTitle')} — {release.name}
            </div>
            <button
              type="button"
              disabled={applying}
              onClick={onOpenGitHub}
              className="inline-flex items-center gap-1 text-[11.5px] font-medium text-[var(--win-accent)] hover:underline disabled:opacity-45"
            >
              {t(lang, 'updateViewGitHubBtn')}
              <ExternalLink className="h-3 w-3" />
            </button>
          </div>

          <div className="win-card-subtle max-h-[260px] overflow-y-auto overscroll-contain p-3.5">
            {(() => {
              const localizedBody = getLocalizedReleaseNotes(release, lang);
              return localizedBody ? (
                <ReleaseNotesView
                  body={localizedBody}
                  layout="stack"
                  defaultGroupTitle={t(lang, 'whatsNewDefaultGroup')}
                />
              ) : (
                <p className="text-[12px] text-[var(--win-ink-2)]">
                  {t(lang, 'updateNoNotes')}
                </p>
              );
            })()}
          </div>

          <UpdateProgressBanner applying={applying} progress={progress} lang={lang} />

          <div className="mt-3 flex flex-wrap items-center justify-between gap-2 text-[11px] text-[var(--win-ink-2)]">
            <span className="inline-flex items-center gap-1.5 text-[var(--win-success)]">
              <ShieldCheck className="h-3.5 w-3.5 shrink-0" />
              {t(lang, 'updateSha256VerifiedHint')}
            </span>
            {assetName && <code className="font-mono text-[10.5px]">{assetName}</code>}
          </div>
        </div>

        {/* Footer */}
        <div className="border-t border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] px-5 py-3.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <button
              type="button"
              disabled={applying}
              onClick={() => onSkipVersion(release.version)}
              className="win-control inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium disabled:opacity-45"
            >
              <BellOff className="h-3.5 w-3.5" />
              {t(lang, 'updateSkipVersionBtn')}
            </button>

            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                disabled={applying}
                onClick={onRemindLater}
                className="win-control px-3 py-1.5 text-[12px] font-medium disabled:opacity-45"
              >
                {t(lang, 'updateRemindLaterBtn')}
              </button>
              <button
                type="button"
                disabled={applying}
                onClick={onUpdateNow}
                className="win-btn-accent inline-flex items-center gap-1.5 px-3.5 py-1.5 text-[12px] font-medium disabled:opacity-55"
              >
                {applying ? (
                  <RefreshCw className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Download className="h-3.5 w-3.5" />
                )}
                {applying ? t(lang, 'updateApplyingBtn') : t(lang, 'updateNowBtn')}
              </button>
            </div>
          </div>

          <div className="mt-2.5 flex flex-wrap items-center gap-1 text-[11px] text-[var(--win-ink-2)]">
            <span>{t(lang, 'updateAutoCheckSettingsHint')}</span>
            <button
              type="button"
              onClick={onOpenSettings}
              className="font-medium text-[var(--win-accent)] hover:underline"
            >
              {t(lang, 'navSettings')}
            </button>
          </div>
        </div>
    </DialogSurface>
  );
}
