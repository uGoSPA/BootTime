import logoUrl from '../assets/boottime.svg?inline';
import { t, type Lang, type TranslationKeys } from '../i18n';
import type { LoadProgressDto, LoadProgressStage } from '../types/boottime';

interface InitProgressViewProps {
  progress: LoadProgressDto | null;
  lang: Lang;
}

const STAGE_LABEL_KEY: Record<LoadProgressStage, TranslationKeys> = {
  opening_db: 'initStageOpeningDb',
  checking_access: 'initStageCheckingAccess',
  reading_telemetry: 'initStageReadingTelemetry',
  scanning_startup: 'initStageScanningStartup',
  correlating: 'initStageCorrelating',
  ready: 'initStageReady',
};

export function InitProgressView({ progress, lang }: InitProgressViewProps) {
  const stage: LoadProgressStage = progress?.stage ?? 'opening_db';
  const percent = Math.max(4, Math.min(100, Math.round(progress?.percent ?? 8)));
  const stageLabel = t(lang, STAGE_LABEL_KEY[stage] ?? 'initStageOpeningDb');

  return (
    <div className="flex min-h-[65vh] items-center justify-center px-4">
      <div className="win-card w-full max-w-md space-y-4 p-6">
        <div className="flex items-center gap-3">
          <img src={logoUrl} alt="" className="h-9 w-9 shrink-0 select-none" draggable={false} />
          <div className="min-w-0">
            <h1 className="truncate text-[16px] font-semibold tracking-tight text-[var(--win-ink)]">
              {t(lang, 'initTitle')}
            </h1>
            <p className="truncate text-[12px] text-[var(--win-ink-2)]">
              {t(lang, 'initSubtitle')}
            </p>
          </div>
        </div>

        <div className="space-y-2">
          <div className="flex items-center justify-between gap-2 text-[12px]">
            <span className="truncate font-medium text-[var(--win-ink)]">{stageLabel}</span>
            <span className="shrink-0 font-semibold tabular-nums text-[var(--win-accent)]">
              {percent}%
            </span>
          </div>
          <div
            role="progressbar"
            aria-label={t(lang, 'initTitle')}
            aria-valuenow={percent}
            aria-valuemin={0}
            aria-valuemax={100}
            className="h-2 w-full overflow-hidden rounded-full bg-[var(--win-layer-subtle)] ring-1 ring-inset ring-[var(--win-stroke)]"
          >
            <div
              className="h-full rounded-full bg-[var(--win-accent)] transition-[width] duration-300 ease-out"
              style={{ width: `${percent}%` }}
            />
          </div>
        </div>
      </div>
    </div>
  );
}
