import { useEffect } from 'react';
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
import { parseInlineMarkdown, parseReleaseNotes } from '../data/whatsNew';
import { t, type Lang } from '../i18n';
import type { InstallEdition, ReleaseInfo } from '../types/boottime';
import { formatDateTime } from '../utils/format';

interface UpdateModalProps {
  open: boolean;
  currentVersion: string;
  edition: InstallEdition;
  assetName: string | null;
  release: ReleaseInfo;
  applying: boolean;
  lang: Lang;
  onUpdateNow: () => void;
  onOpenGitHub: () => void;
  onRemindLater: () => void;
  onSkipVersion: (version: string) => void;
  onOpenSettings: () => void;
}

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

export function ReleaseNotesView({ body }: { body: string }) {
  const blocks = parseReleaseNotes(body);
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

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-[2px]"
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
        <div className="min-h-0 flex-1 overflow-y-auto px-5 py-4">
          <div className="mb-2.5 flex items-center gap-1.5 text-[12.5px] font-semibold text-[var(--win-ink)]">
            <Sparkles className="h-3.5 w-3.5 text-[var(--win-accent)]" />
            {t(lang, 'whatsNewTitle')} — {release.name}
          </div>

          <div className="win-card-subtle max-h-[260px] overflow-y-auto p-3.5">
            {release.body.trim() ? (
              <ReleaseNotesView body={release.body} />
            ) : (
              <p className="text-[12px] text-[var(--win-ink-2)]">
                {t(lang, 'updateNoNotes')}
              </p>
            )}
          </div>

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
            <div className="flex flex-wrap items-center gap-1.5">
              <button
                type="button"
                disabled={applying}
                onClick={() => onSkipVersion(release.version)}
                className="win-control inline-flex items-center gap-1.5 px-3 py-1.5 text-[12px] font-medium disabled:opacity-45"
              >
                <BellOff className="h-3.5 w-3.5" />
                {t(lang, 'updateSkipVersionBtn')}
              </button>
              <button
                type="button"
                disabled={applying}
                onClick={onOpenGitHub}
                className="win-control inline-flex items-center gap-1 px-2.5 py-1.5 text-[12px] font-medium disabled:opacity-45"
              >
                {t(lang, 'updateViewGitHubBtn')}
                <ExternalLink className="h-3 w-3" />
              </button>
            </div>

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
}
