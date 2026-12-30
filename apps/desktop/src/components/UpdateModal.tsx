import { useEffect, useRef } from 'react';
import { createPortal } from 'react-dom';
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
  parseInlineMarkdown,
  parseReleaseNotes,
  selectLocalizedReleaseNotes,
} from '../data/whatsNew';
import { t, type Lang, type TranslationKeys } from '../i18n';
import type { InstallEdition, ReleaseInfo, UpdateProgress } from '../types/boottime';
import { formatBytes, formatDateTime } from '../utils/format';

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

export function ReleaseNotesView({ body, lang }: { body: string; lang?: Lang }) {
  const effectiveBody = lang ? selectLocalizedReleaseNotes(body, lang) : body;
  const blocks = parseReleaseNotes(effectiveBody);
  if (blocks.length === 0) {
    return null;
  }

  return (
    <div className="space-y-2 text-[12.5px] leading-relaxed text-[var(--win-ink-2)]">
      {blocks.map((block, idx) => {
        if (block.kind === 'heading') {
          return (
            <h4
              key={idx}
              className="pt-1 text-[12px] font-semibold tracking-tight text-[var(--win-ink)] first:pt-0"
            >
              <FormattedInlineText text={block.text} />
            </h4>
          );
        }
        if (block.kind === 'bullet') {
          return (
            <div key={idx} className="flex items-start gap-2 pl-1">
              <span
                aria-hidden="true"
                className="mt-[7px] h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--win-accent)]"
              />
              <span className="min-w-0 flex-1">
                <FormattedInlineText text={block.text} />
              </span>
            </div>
          );
        }
        return (
          <p key={idx}>
            <FormattedInlineText text={block.text} />
          </p>
        );
      })}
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
  useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !applying) {
        onRemindLater();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, applying, onRemindLater]);

  const backdropRef = useRef<HTMLDivElement | null>(null);

  // Lock background page scroll cleanly while the modal is open and prevent wheel/touch bleed.
  useEffect(() => {
    if (!open || typeof document === 'undefined' || typeof window === 'undefined') return;
    const docEl = document.documentElement;
    const body = document.body;
    const prevDocOverflow = docEl.style.overflow;
    const prevBodyOverflow = body.style.overflow;
    const prevBodyPaddingRight = body.style.paddingRight;

    const scrollbarWidth = window.innerWidth - docEl.clientWidth;
    docEl.style.overflow = 'hidden';
    body.style.overflow = 'hidden';
    if (scrollbarWidth > 0) {
      body.style.paddingRight = `${scrollbarWidth}px`;
    }

    const backdrop = backdropRef.current;
    const onWheel = (event: WheelEvent) => {
      if (!backdrop) return;
      let node = event.target instanceof HTMLElement ? event.target : null;
      while (node && node !== backdrop) {
        const style = window.getComputedStyle(node);
        const canScrollY =
          (style.overflowY === 'auto' || style.overflowY === 'scroll') &&
          node.scrollHeight > node.clientHeight + 1;
        if (canScrollY) {
          const atTop = node.scrollTop <= 0;
          const atBottom = node.scrollTop + node.clientHeight >= node.scrollHeight - 1;
          if ((event.deltaY < 0 && atTop) || (event.deltaY > 0 && atBottom)) {
            event.preventDefault();
          }
          return;
        }
        node = node.parentElement;
      }
      event.preventDefault();
    };

    const onTouchMove = (event: TouchEvent) => {
      if (!backdrop) return;
      let node = event.target instanceof HTMLElement ? event.target : null;
      while (node && node !== backdrop) {
        const style = window.getComputedStyle(node);
        const canScrollY =
          (style.overflowY === 'auto' || style.overflowY === 'scroll') &&
          node.scrollHeight > node.clientHeight + 1;
        if (canScrollY) return;
        node = node.parentElement;
      }
      event.preventDefault();
    };

    if (backdrop) {
      backdrop.addEventListener('wheel', onWheel, { passive: false });
      backdrop.addEventListener('touchmove', onTouchMove, { passive: false });
    }

    return () => {
      if (backdrop) {
        backdrop.removeEventListener('wheel', onWheel);
        backdrop.removeEventListener('touchmove', onTouchMove);
      }
      docEl.style.overflow = prevDocOverflow;
      body.style.overflow = prevBodyOverflow;
      body.style.paddingRight = prevBodyPaddingRight;
    };
  }, [open]);

  if (!open) return null;

  const showProgress = Boolean(applying || progress);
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

  const modalNode = (
    <div
      ref={backdropRef}
      className="fixed inset-0 z-50 flex items-center justify-center overscroll-contain bg-black/40 p-4 backdrop-blur-[2px]"
      onClick={() => {
        if (!applying) onRemindLater();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="update-modal-title"
        className="flex max-h-[85vh] w-full max-w-[640px] flex-col overflow-hidden rounded-xl border border-[var(--win-stroke-strong)] bg-[var(--win-card)] shadow-2xl"
        onClick={(e) => e.stopPropagation()}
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
              const localizedBody = selectLocalizedReleaseNotes(release.body, lang);
              return localizedBody ? (
                <ReleaseNotesView body={localizedBody} />
              ) : (
                <p className="text-[12px] text-[var(--win-ink-2)]">
                  {t(lang, 'updateNoNotes')}
                </p>
              );
            })()}
          </div>

          {showProgress && (
            <div className="mt-3.5 rounded-lg border border-[var(--win-accent-stroke)] bg-[var(--win-accent-subtle)] px-3.5 py-2.5">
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
          )}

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
      </div>
    </div>
  );

  if (typeof document !== 'undefined' && document.body) {
    return createPortal(modalNode, document.body);
  }
  return modalNode;
}
