import { getLocaleMeta, t, type Lang } from '../i18n';
import type { BootRecord, SlowdownItem } from '../types/boottime';
import { formatDuration, formatSeconds } from './format';

export interface DegradationSummary {
  kindLabel: string | null;
  deltaLabel: string | null;
  rootCauseLabel: string | null;
  tooltipReason: string;
  bannerTitle: string;
  bannerExplain: string;
  slowdownNote: string | null;
}

/**
 * Builds localized supplementary explanations for why Windows flagged a Boot Record
 * as degraded (`BootIsDegradation = true` against Windows' rolling baseline).
 */
export function describeBootDegradation(
  boot: BootRecord,
  lang: Lang,
  slowdowns?: SlowdownItem[],
): DegradationSummary | null {
  if (!boot.is_degraded) return null;

  const info = boot.degradation ?? null;
  const isStep = Boolean(info?.is_step);
  const isGradual = Boolean(info?.is_gradual);
  const deltaMs =
    typeof info?.delta_ms === 'number' && Number.isFinite(info.delta_ms) && info.delta_ms > 0
      ? info.delta_ms
      : null;
  const rootCauseIdentified = Boolean(info?.root_cause_identified);

  const kindLabel =
    isStep && isGradual
      ? t(lang, 'degradedKindStepAndGradual')
      : isStep
        ? t(lang, 'degradedKindStep')
        : isGradual
          ? t(lang, 'degradedKindGradual')
          : null;

  const deltaFormatted = deltaMs !== null ? formatSeconds(deltaMs, lang) : null;
  const deltaLabel =
    deltaFormatted !== null
      ? t(lang, 'degradedDeltaVsBaseline', { delta: deltaFormatted })
      : null;

  const rootCauseLabel = rootCauseIdentified
    ? t(lang, 'degradedRootCauseIdentified')
    : null;

  let tooltipReason: string;
  if (deltaFormatted !== null) {
    if (isStep && isGradual) {
      tooltipReason = t(lang, 'degradedTooltipBothDelta', { delta: deltaFormatted });
    } else if (isStep) {
      tooltipReason = t(lang, 'degradedTooltipStepDelta', { delta: deltaFormatted });
    } else if (isGradual) {
      tooltipReason = t(lang, 'degradedTooltipGradualDelta', { delta: deltaFormatted });
    } else {
      tooltipReason = t(lang, 'degradedTooltipDeltaOnly', { delta: deltaFormatted });
    }
  } else if (isStep && isGradual) {
    tooltipReason = t(lang, 'degradedTooltipBothOnly');
  } else if (isStep) {
    tooltipReason = t(lang, 'degradedTooltipStepOnly');
  } else if (isGradual) {
    tooltipReason = t(lang, 'degradedTooltipGradualOnly');
  } else {
    tooltipReason = t(lang, 'degradedTooltipFallback');
  }

  let slowdownNote: string | null = null;
  if (slowdowns !== undefined) {
    const top = [...slowdowns]
      .filter((s) => s.degradation_ms > 0 || s.total_ms > 0)
      .sort((a, b) => b.degradation_ms - a.degradation_ms || b.total_ms - a.total_ms)
      .slice(0, 2);

    if (top.length > 0) {
      const separator = getLocaleMeta(lang).listSeparator;
      const formatted = top
        .map((s) => {
          const metric =
            s.degradation_ms > 0
              ? `+${formatDuration(s.degradation_ms)}`
              : formatDuration(s.total_ms);
          return `${s.display_name} (${metric})`;
        })
        .join(separator);
      slowdownNote = t(lang, 'degradedBannerTopSlowdowns', { items: formatted });
    } else {
      slowdownNote = t(lang, 'degradedBannerNoSlowdowns');
    }
  }

  return {
    kindLabel,
    deltaLabel,
    rootCauseLabel,
    tooltipReason,
    bannerTitle: t(lang, 'degradedBannerTitle'),
    bannerExplain: t(lang, 'degradedBannerExplain'),
    slowdownNote,
  };
}
