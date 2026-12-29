import {
  AlertTriangle,
  CheckCircle2,
  Lock,
  Shield,
  ShieldAlert,
  Snowflake,
  X,
  Zap,
  HelpCircle,
} from 'lucide-react';
import { t, type Lang, type TranslationKeys } from '../../i18n';
import type {
  BootType,
  ControlCapability,
  CoverageStatus,
  SlowdownKind,
  StartupSourceKind,
  StartupState,
  StartupTrigger,
} from '../../types/boottime';

export function BootTypeBadge({ type, lang }: { type: BootType; lang: Lang }) {
  if (type === 'cold') {
    return (
      <span className="inline-flex items-center gap-1 whitespace-nowrap rounded-full border border-sky-200 bg-sky-50 px-2 py-0.5 text-xs font-medium text-sky-700 dark:border-sky-800/70 dark:bg-sky-950/60 dark:text-sky-300">
        <Snowflake className="h-3 w-3" />
        {t(lang, 'bootCold')}
      </span>
    );
  }
  if (type === 'fast_startup') {
    return (
      <span className="inline-flex items-center gap-1 whitespace-nowrap rounded-full border border-teal-200 bg-teal-50 px-2 py-0.5 text-xs font-medium text-teal-700 dark:border-teal-800/70 dark:bg-teal-950/60 dark:text-teal-300">
        <Zap className="h-3 w-3" />
        {t(lang, 'bootFastStartup')}
      </span>
    );
  }
  return (
    <span className="inline-flex items-center gap-1 whitespace-nowrap rounded-full border border-slate-200 bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-600 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300">
      <HelpCircle className="h-3 w-3" />
      {t(lang, 'bootUnknown')}
    </span>
  );
}

export function SourceBadge({ kind, lang }: { kind: StartupSourceKind; lang: Lang }) {
  const key = `src_${kind}` as TranslationKeys;
  const isAdvanced =
    kind === 'scheduled_task' || kind === 'windows_service' || kind === 'advanced_autorun';
  return (
    <span
      className={`inline-flex items-center whitespace-nowrap rounded-md border px-2 py-0.5 text-xs font-medium ${
        isAdvanced
          ? 'border-violet-200 bg-violet-50 text-violet-700 dark:border-violet-800/60 dark:bg-violet-950/50 dark:text-violet-300'
          : 'border-slate-200 bg-slate-100 text-slate-700 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300'
      }`}
    >
      {t(lang, key)}
    </span>
  );
}

export function TriggerChip({ trigger, lang }: { trigger: StartupTrigger; lang: Lang }) {
  const key = `trig_${trigger}` as TranslationKeys;
  return (
    <span className="inline-flex items-center whitespace-nowrap rounded border border-slate-200/80 bg-white px-1.5 py-0.5 text-[11px] font-medium text-slate-600 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-300">
      {t(lang, key)}
    </span>
  );
}

export function StateBadge({ state, lang }: { state: StartupState; lang: Lang }) {
  if (state === 'enabled') {
    return (
      <span className="inline-flex items-center whitespace-nowrap rounded-full bg-emerald-50 px-2 py-0.5 text-xs font-medium text-emerald-700 ring-1 ring-inset ring-emerald-600/20 dark:bg-emerald-950/50 dark:text-emerald-300 dark:ring-emerald-500/30">
        {t(lang, 'stateEnabled')}
      </span>
    );
  }
  if (state === 'disabled') {
    return (
      <span className="inline-flex items-center whitespace-nowrap rounded-full bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-600 ring-1 ring-inset ring-slate-500/20 dark:bg-slate-800 dark:text-slate-400 dark:ring-slate-600/30">
        {t(lang, 'stateDisabled')}
      </span>
    );
  }
  return (
    <span className="inline-flex items-center whitespace-nowrap rounded-full bg-amber-50 px-2 py-0.5 text-xs font-medium text-amber-700 ring-1 ring-inset ring-amber-600/20 dark:bg-amber-950/50 dark:text-amber-300">
      {t(lang, 'stateUnknown')}
    </span>
  );
}

export function CoverageBadge({ status, lang }: { status: CoverageStatus; lang: Lang }) {
  const key = `cov_${status}` as TranslationKeys;
  const styles: Record<CoverageStatus, string> = {
    complete:
      'border-emerald-200 bg-emerald-50 text-emerald-700 dark:border-emerald-800/60 dark:bg-emerald-950/40 dark:text-emerald-300',
    partial:
      'border-amber-200 bg-amber-50 text-amber-700 dark:border-amber-800/60 dark:bg-amber-950/40 dark:text-amber-300',
    unavailable:
      'border-slate-200 bg-slate-100 text-slate-600 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-400',
    access_denied:
      'border-rose-200 bg-rose-50 text-rose-700 dark:border-rose-800/60 dark:bg-rose-950/40 dark:text-rose-300',
  };
  return (
    <span className={`inline-flex items-center whitespace-nowrap rounded-full border px-2 py-0.5 text-[11px] font-medium ${styles[status]}`}>
      {t(lang, key)}
    </span>
  );
}

export function SlowdownKindBadge({ kind, lang }: { kind: SlowdownKind; lang: Lang }) {
  const key = `kind_${kind}` as TranslationKeys;
  return (
    <span className="inline-flex items-center whitespace-nowrap rounded-md border border-slate-200 bg-slate-50 px-2 py-0.5 text-xs font-medium text-slate-700 dark:border-slate-700 dark:bg-slate-800/80 dark:text-slate-300">
      {t(lang, key)}
    </span>
  );
}

export function CapabilityIcon({ capability, lang }: { capability: ControlCapability; lang: Lang }) {
  if (capability === 'elevation_required') {
    return (
      <span title={t(lang, 'capElevationTooltip')} className="inline-flex text-amber-600 dark:text-amber-400">
        <Shield className="h-4 w-4" />
      </span>
    );
  }
  if (capability === 'system_protected') {
    return (
      <span title={t(lang, 'capSystemProtectedTooltip')} className="inline-flex text-rose-600 dark:text-rose-400">
        <ShieldAlert className="h-4 w-4" />
      </span>
    );
  }
  if (capability === 'policy_managed') {
    return (
      <span title={t(lang, 'capPolicyManagedTooltip')} className="inline-flex text-indigo-600 dark:text-indigo-400">
        <Lock className="h-4 w-4" />
      </span>
    );
  }
  if (capability === 'read_only') {
    return (
      <span title={t(lang, 'capReadOnlyTooltip')} className="inline-flex text-slate-400 dark:text-slate-500">
        <Lock className="h-3.5 w-3.5" />
      </span>
    );
  }
  return null;
}

export interface ToastMessage {
  id: number;
  kind: 'success' | 'error' | 'info';
  text: string;
}

export function ToastStack({
  toasts,
  onDismiss,
}: {
  toasts: ToastMessage[];
  onDismiss: (id: number) => void;
}) {
  if (toasts.length === 0) return null;
  return (
    <div
      className="fixed right-5 bottom-5 z-50 flex flex-col gap-2"
      role="status"
      aria-live="polite"
    >
      {toasts.map((toast) => (
        <div
          key={toast.id}
          className={`flex max-w-sm items-start gap-2.5 rounded-xl border px-3.5 py-2.5 text-sm shadow-lg backdrop-blur ${
            toast.kind === 'error'
              ? 'border-rose-200 bg-rose-50/95 text-rose-900 dark:border-rose-800 dark:bg-rose-950/95 dark:text-rose-100'
              : toast.kind === 'info'
                ? 'border-sky-200 bg-sky-50/95 text-sky-900 dark:border-sky-800 dark:bg-sky-950/95 dark:text-sky-100'
                : 'border-emerald-200 bg-emerald-50/95 text-emerald-900 dark:border-emerald-800 dark:bg-emerald-950/95 dark:text-emerald-100'
          }`}
        >
          {toast.kind === 'error' ? (
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-rose-600 dark:text-rose-400" />
          ) : (
            <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-emerald-600 dark:text-emerald-400" />
          )}
          <span className="flex-1 leading-snug">{toast.text}</span>
          <button
            type="button"
            onClick={() => onDismiss(toast.id)}
            className="rounded p-0.5 opacity-60 transition hover:opacity-100"
            aria-label="Close"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      ))}
    </div>
  );
}
