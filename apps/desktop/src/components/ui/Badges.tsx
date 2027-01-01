import {
  AlertTriangle,
  CheckCircle2,
  HelpCircle,
  Info,
  Lock,
  Moon,
  Shield,
  ShieldAlert,
  Snowflake,
  X,
  Zap,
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

export function bootTypeLabel(type: BootType, lang: Lang): string {
  switch (type) {
    case 'cold':
      return t(lang, 'bootCold');
    case 'fast_startup':
      return t(lang, 'bootFastStartup');
    case 'hibernate':
      return t(lang, 'bootHibernate');
    default:
      return t(lang, 'bootUnknown');
  }
}

export function BootTypeBadge({ type, lang }: { type: BootType; lang: Lang }) {
  if (type === 'cold') {
    return (
      <span className="inline-flex items-center gap-1 whitespace-nowrap rounded-[4px] border border-[var(--win-accent-stroke)] bg-[var(--win-accent-subtle)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-accent)]">
        <Snowflake className="h-3 w-3" />
        {t(lang, 'bootCold')}
      </span>
    );
  }
  if (type === 'fast_startup') {
    return (
      <span className="inline-flex items-center gap-1 whitespace-nowrap rounded-[4px] border border-[var(--win-chart-post-stroke)] bg-[var(--win-chart-post-subtle)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-chart-post)]">
        <Zap className="h-3 w-3" />
        {t(lang, 'bootFastStartup')}
      </span>
    );
  }
  if (type === 'hibernate') {
    return (
      <span className="inline-flex items-center gap-1 whitespace-nowrap rounded-[4px] border border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-warning)]">
        <Moon className="h-3 w-3" />
        {t(lang, 'bootHibernate')}
      </span>
    );
  }
  return (
    <span className="inline-flex items-center gap-1 whitespace-nowrap rounded-[4px] border border-[var(--win-stroke)] bg-[var(--win-control)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-ink-2)]">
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
      className={`inline-flex items-center whitespace-nowrap rounded-[4px] border px-2 py-0.5 text-[11px] font-medium ${
        isAdvanced
          ? 'border-[var(--win-accent-stroke)] bg-[var(--win-accent-subtle)] text-[var(--win-accent)]'
          : 'border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] text-[var(--win-ink-2)]'
      }`}
    >
      {t(lang, key)}
    </span>
  );
}

export function TriggerChip({ trigger, lang }: { trigger: StartupTrigger; lang: Lang }) {
  const key = `trig_${trigger}` as TranslationKeys;
  return (
    <span className="inline-flex items-center whitespace-nowrap rounded-[4px] border border-[var(--win-stroke)] bg-[var(--win-control)] px-1.5 py-0.5 text-[11px] font-normal text-[var(--win-ink-2)]">
      {t(lang, key)}
    </span>
  );
}

export function StateBadge({ state, lang }: { state: StartupState; lang: Lang }) {
  if (state === 'enabled') {
    return (
      <span className="inline-flex items-center whitespace-nowrap rounded-[4px] border border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-success)]">
        {t(lang, 'stateEnabled')}
      </span>
    );
  }
  if (state === 'disabled') {
    return (
      <span className="inline-flex items-center whitespace-nowrap rounded-[4px] border border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-ink-2)]">
        {t(lang, 'stateDisabled')}
      </span>
    );
  }
  return (
    <span className="inline-flex items-center whitespace-nowrap rounded-[4px] border border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-warning)]">
      {t(lang, 'stateUnknown')}
    </span>
  );
}

export function CoverageBadge({ status, lang }: { status: CoverageStatus; lang: Lang }) {
  const key = `cov_${status}` as TranslationKeys;
  const styles: Record<CoverageStatus, string> = {
    complete:
      'border-[var(--win-success-stroke)] bg-[var(--win-success-bg)] text-[var(--win-success)]',
    partial:
      'border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] text-[var(--win-warning)]',
    unavailable:
      'border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] text-[var(--win-ink-2)]',
    access_denied:
      'border-[var(--win-danger-stroke)] bg-[var(--win-danger-bg)] text-[var(--win-danger)]',
  };
  return (
    <span
      className={`inline-flex items-center whitespace-nowrap rounded-[4px] border px-1.5 py-0.5 text-[10.5px] font-medium ${styles[status]}`}
    >
      {t(lang, key)}
    </span>
  );
}

export function SlowdownKindBadge({ kind, lang }: { kind: SlowdownKind; lang: Lang }) {
  const key = `kind_${kind}` as TranslationKeys;
  return (
    <span className="inline-flex items-center whitespace-nowrap rounded-[4px] border border-[var(--win-stroke)] bg-[var(--win-layer-subtle)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-ink-2)]">
      {t(lang, key)}
    </span>
  );
}

export function CapabilityIcon({ capability, lang }: { capability: ControlCapability; lang: Lang }) {
  if (capability === 'elevation_required') {
    return (
      <span title={t(lang, 'capElevationTooltip')} className="inline-flex text-[var(--win-warning)]">
        <Shield className="h-4 w-4" />
      </span>
    );
  }
  if (capability === 'system_protected') {
    return (
      <span title={t(lang, 'capSystemProtectedTooltip')} className="inline-flex text-[var(--win-danger)]">
        <ShieldAlert className="h-4 w-4" />
      </span>
    );
  }
  if (capability === 'policy_managed') {
    return (
      <span title={t(lang, 'capPolicyManagedTooltip')} className="inline-flex text-[var(--win-accent)]">
        <Lock className="h-4 w-4" />
      </span>
    );
  }
  if (capability === 'read_only') {
    return (
      <span title={t(lang, 'capReadOnlyTooltip')} className="inline-flex text-[var(--win-ink-3)]">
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
      {toasts.map((toast) => {
        const barColor =
          toast.kind === 'error'
            ? 'bg-[var(--win-danger)]'
            : toast.kind === 'info'
              ? 'bg-[var(--win-accent)]'
              : 'bg-[var(--win-success)]';
        return (
          <div
            key={toast.id}
            className="win-motion-toast relative flex max-w-sm items-start gap-2.5 overflow-hidden rounded-lg border border-[var(--win-stroke-strong)] bg-[var(--win-flyout)] py-2.5 pr-3 pl-4 text-[13px] text-[var(--win-ink)] shadow-lg backdrop-blur"
          >
            <span aria-hidden="true" className={`absolute inset-y-0 left-0 w-[3px] ${barColor}`} />
            {toast.kind === 'error' ? (
              <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-[var(--win-danger)]" />
            ) : toast.kind === 'info' ? (
              <Info className="mt-0.5 h-4 w-4 shrink-0 text-[var(--win-accent)]" />
            ) : (
              <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-[var(--win-success)]" />
            )}
            <span className="flex-1 leading-snug">{toast.text}</span>
            <button
              type="button"
              onClick={() => onDismiss(toast.id)}
              className="rounded-[4px] p-0.5 text-[var(--win-ink-2)] transition hover:bg-[var(--win-hover)] hover:text-[var(--win-ink)]"
              aria-label="Close"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        );
      })}
    </div>
  );
}
