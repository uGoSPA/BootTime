import { AlertTriangle, Database, Loader2, ShieldCheck, Upload, X } from 'lucide-react';
import { t, type Lang } from '../i18n';
import type { ConflictPolicy, ImportPlanDto } from '../types/boottime';
import { DialogSurface } from './ui/DialogSurface';

export interface HistoryImportModalProps {
  open: boolean;
  fileName: string;
  plan: ImportPlanDto;
  applying: boolean;
  lang: Lang;
  onChoosePolicy: (policy: ConflictPolicy) => void;
  onCancel: () => void;
}

export function HistoryImportModal({
  open,
  fileName,
  plan,
  applying,
  lang,
  onChoosePolicy,
  onCancel,
}: HistoryImportModalProps) {
  const totalNew = plan.new_boots + plan.new_baselines + plan.new_snapshots;
  const totalConflicts =
    plan.conflicting_boot_ids.length +
    plan.conflicting_baseline_ids.length +
    plan.conflicting_snapshots.length;
  const totalIdentical =
    plan.identical_boots + plan.identical_baselines + plan.identical_snapshots;

  const previewBootIds = plan.conflicting_boot_ids.slice(0, 4);
  const extraBootIds = Math.max(0, plan.conflicting_boot_ids.length - previewBootIds.length);

  return (
    <DialogSurface
      open={open}
      onClose={onCancel}
      dismissible={!applying}
      labelledBy="history-import-modal-title"
      maxWidthClassName="max-w-lg"
    >
      {/* Header */}
      <div className="flex items-start justify-between gap-3 border-b border-[var(--win-stroke)] px-5 py-4">
        <div className="flex min-w-0 items-start gap-3">
          <div className="mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] text-[var(--win-warning)]">
            <AlertTriangle className="h-4.5 w-4.5" />
          </div>
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <h2
                id="history-import-modal-title"
                className="text-[15px] font-semibold text-[var(--win-ink)]"
              >
                {t(lang, 'importModalTitle')}
              </h2>
              <span className="rounded-[4px] border border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] px-1.5 py-0.5 font-mono text-[10.5px] font-medium text-[var(--win-ink-2)]">
                {plan.archive_format_version === 0
                  ? t(lang, 'importModalLegacyBadge')
                  : t(lang, 'importModalFormatBadge', { version: plan.archive_format_version })}
              </span>
            </div>
            <p className="mt-1 text-[12px] leading-relaxed text-[var(--win-ink-2)]">
              {t(lang, 'importModalSubtitle', { file: fileName })}
            </p>
          </div>
        </div>
        <button
          type="button"
          onClick={onCancel}
          disabled={applying}
          aria-label={t(lang, 'importModalCancelBtn')}
          className="win-control flex h-7 w-7 shrink-0 items-center justify-center p-0 disabled:cursor-not-allowed disabled:opacity-45"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>

      {/* Body */}
      <div className="min-h-0 flex-1 space-y-4 overflow-y-auto px-5 py-4">
        {/* Summary KPI Strip */}
        <div className="grid grid-cols-3 gap-2.5">
          <div className="win-card-subtle px-3 py-2.5">
            <div className="text-[11px] font-medium text-[var(--win-ink-2)]">
              {t(lang, 'importModalStatNew')}
            </div>
            <div className="mt-0.5 font-mono text-[18px] font-semibold tabular-nums text-[var(--win-success)]">
              +{totalNew}
            </div>
          </div>
          <div className="rounded-md border border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] px-3 py-2.5">
            <div className="text-[11px] font-medium text-[var(--win-warning)]">
              {t(lang, 'importModalStatConflicts')}
            </div>
            <div className="mt-0.5 font-mono text-[18px] font-semibold tabular-nums text-[var(--win-warning)]">
              {totalConflicts}
            </div>
          </div>
          <div className="win-card-subtle px-3 py-2.5">
            <div className="text-[11px] font-medium text-[var(--win-ink-2)]">
              {t(lang, 'importModalStatIdentical')}
            </div>
            <div className="mt-0.5 font-mono text-[18px] font-semibold tabular-nums text-[var(--win-ink-2)]">
              {totalIdentical}
            </div>
          </div>
        </div>

        {/* Per-entity Breakdown */}
        <div className="win-card-subtle divide-y divide-[var(--win-stroke)]">
          <BreakdownRow
            label={t(lang, 'importModalRowBoots')}
            newCount={plan.new_boots}
            conflicts={plan.conflicting_boot_ids.length}
            identical={plan.identical_boots}
            lang={lang}
          />
          <BreakdownRow
            label={t(lang, 'importModalRowBaselines')}
            newCount={plan.new_baselines}
            conflicts={plan.conflicting_baseline_ids.length}
            identical={plan.identical_baselines}
            lang={lang}
          />
          <BreakdownRow
            label={t(lang, 'importModalRowSnapshots')}
            newCount={plan.new_snapshots}
            conflicts={plan.conflicting_snapshots.length}
            identical={plan.identical_snapshots}
            lang={lang}
          />
        </div>

        {/* Sample Conflicting Boot IDs */}
        {previewBootIds.length > 0 && (
          <div className="win-card-subtle px-3.5 py-2.5">
            <div className="flex items-center gap-1.5 text-[11px] font-medium text-[var(--win-ink-2)]">
              <Database className="h-3 w-3 text-[var(--win-warning)]" />
              <span>{t(lang, 'importModalConflictIdsLabel')}</span>
            </div>
            <div className="mt-1.5 flex flex-wrap gap-1.5">
              {previewBootIds.map((id) => (
                <code
                  key={id}
                  className="rounded border border-[var(--win-stroke)] bg-[var(--win-surface)] px-1.5 py-0.5 font-mono text-[10.5px] text-[var(--win-ink)]"
                >
                  {id}
                </code>
              ))}
              {extraBootIds > 0 && (
                <span className="self-center text-[11px] text-[var(--win-ink-2)]">
                  {t(lang, 'importModalMoreConflicts', { count: extraBootIds })}
                </span>
              )}
            </div>
          </div>
        )}

        {/* Policy Explanation */}
        <div className="space-y-2 text-[12px] leading-relaxed text-[var(--win-ink-2)]">
          <div className="flex items-start gap-2 rounded-md border border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] px-3 py-2">
            <ShieldCheck className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--win-accent)]" />
            <span>{t(lang, 'importModalKeepDesc')}</span>
          </div>
          <div className="flex items-start gap-2 rounded-md border border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] px-3 py-2 text-[var(--win-ink)]">
            <Upload className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--win-warning)]" />
            <span>{t(lang, 'importModalOverwriteDesc')}</span>
          </div>
        </div>
      </div>

      {/* Footer Actions */}
      <div className="flex flex-wrap items-center justify-end gap-2 border-t border-[var(--win-stroke)] bg-[var(--win-surface)] px-5 py-3.5">
        <button
          type="button"
          onClick={onCancel}
          disabled={applying}
          className="win-control px-3 py-1.5 text-[12px] font-medium disabled:cursor-not-allowed disabled:opacity-50"
        >
          {t(lang, 'importModalCancelBtn')}
        </button>
        <button
          type="button"
          data-icon-host="true"
          onClick={() => onChoosePolicy('overwrite_with_imported')}
          disabled={applying}
          className="inline-flex items-center gap-1.5 rounded-[5px] border border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] px-3 py-1.5 text-[12px] font-medium text-[var(--win-warning)] transition-colors hover:brightness-95 disabled:cursor-not-allowed disabled:opacity-50"
        >
          {applying && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
          {t(lang, 'importModalOverwriteBtn')}
        </button>
        <button
          type="button"
          onClick={() => onChoosePolicy('keep_local')}
          disabled={applying}
          className="win-btn-accent inline-flex items-center gap-1.5 px-3.5 py-1.5 text-[12px] font-medium disabled:cursor-not-allowed disabled:opacity-50"
        >
          {applying && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
          {t(lang, 'importModalKeepBtn')}
        </button>
      </div>
    </DialogSurface>
  );
}

function BreakdownRow({
  label,
  newCount,
  conflicts,
  identical,
  lang,
}: {
  label: string;
  newCount: number;
  conflicts: number;
  identical: number;
  lang: Lang;
}) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-2 px-3.5 py-2 text-[12px]">
      <span className="font-medium text-[var(--win-ink)]">{label}</span>
      <span className="font-mono text-[11px] tabular-nums text-[var(--win-ink-2)]">
        {t(lang, 'importModalRowSummary', { newCount, conflicts, identical })}
      </span>
    </div>
  );
}
