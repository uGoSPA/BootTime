import type { BootRecord } from '../types/boottime';
import { formatDayLabel } from './format';

export type TrendTickUnit = 'boot' | 'time' | 'day' | 'week' | 'month' | 'year';

export interface TrendAxisTick {
  index: number;
  x: number;
  label: string;
  anchor: 'start' | 'middle' | 'end';
}

export interface TrendAxisPlan {
  unit: TrendTickUnit;
  ticks: TrendAxisTick[];
}

interface CandidateTick {
  index: number;
  x: number;
  label: string;
}

const PER_BOOT_MIN_SLOT_PX = 42;
const DAY_MS = 86_400_000;

function pad2(value: number): string {
  return String(value).padStart(2, '0');
}

function localDayKey(d: Date): string {
  return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
}

function localWeekKey(d: Date): string {
  const monday = new Date(d.getFullYear(), d.getMonth(), d.getDate());
  const offset = (monday.getDay() + 6) % 7; // Monday = 0 .. Sunday = 6
  monday.setDate(monday.getDate() - offset);
  return `${monday.getFullYear()}-${monday.getMonth()}-${monday.getDate()}`;
}

function localMonthKey(d: Date): string {
  return `${d.getFullYear()}-${d.getMonth()}`;
}

function localYearKey(d: Date): string {
  return String(d.getFullYear());
}

function formatLocalDay(d: Date): string {
  return `${pad2(d.getMonth() + 1)}/${pad2(d.getDate())}`;
}

function formatLocalMonth(d: Date): string {
  return `${d.getFullYear()}/${pad2(d.getMonth() + 1)}`;
}

function formatLocalYear(d: Date): string {
  return String(d.getFullYear());
}

function formatLocalTime(d: Date): string {
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}

function resolveAnchor(x: number, padLeft: number, plotW: number): 'start' | 'middle' | 'end' {
  if (x - padLeft < 20) return 'start';
  if (padLeft + plotW - x < 20) return 'end';
  return 'middle';
}

function collectBucketStarts(
  dates: readonly (Date | null)[],
  rawIsos: readonly string[],
  padLeft: number,
  slotW: number,
  keyFn: (d: Date) => string,
  labelFn: (d: Date) => string,
): CandidateTick[] {
  const out: CandidateTick[] = [];
  let prevKey: string | null = null;
  for (let i = 0; i < dates.length; i++) {
    const d = dates[i];
    const x = padLeft + i * slotW + slotW / 2;
    if (!d) {
      if (i === 0) {
        out.push({ index: i, x, label: formatDayLabel(rawIsos[i]) });
      }
      continue;
    }
    const key = keyFn(d);
    if (key !== prevKey) {
      prevKey = key;
      out.push({ index: i, x, label: labelFn(d) });
    }
  }
  return out;
}

function spaceCandidates(
  candidates: readonly CandidateTick[],
  minGapPx: number,
  padLeft: number,
  plotW: number,
  preferBoundaryAtStart: boolean,
): TrendAxisTick[] {
  if (candidates.length === 0) return [];

  let startIdx = 0;
  if (
    preferBoundaryAtStart &&
    candidates.length >= 2 &&
    candidates[1].x - candidates[0].x < minGapPx &&
    candidates[1].x - padLeft < minGapPx * 1.15
  ) {
    startIdx = 1;
  }

  const kept: TrendAxisTick[] = [];
  for (let i = startIdx; i < candidates.length; i++) {
    const c = candidates[i];
    if (kept.length === 0 || c.x - kept[kept.length - 1].x >= minGapPx) {
      kept.push({
        index: c.index,
        x: c.x,
        label: c.label,
        anchor: resolveAnchor(c.x, padLeft, plotW),
      });
    }
  }
  return kept;
}

/**
 * Computes non-overlapping X-axis date ticks for `BootTrendChart`, switching
 * automatically from per-boot `MM/DD` labels to daily, weekly, monthly
 * (`YYYY/MM`), or yearly (`YYYY`) units when many records are shown (e.g. `All`).
 */
export function computeTrendAxisTicks(
  orderedBoots: readonly Pick<BootRecord, 'boot_start_utc'>[],
  plotW: number,
  padLeft: number,
): TrendAxisPlan {
  const n = orderedBoots.length;
  if (n === 0) {
    return { unit: 'boot', ticks: [] };
  }

  const slotW = plotW / n;

  // When every bar has comfortable breathing room, keep the 1:1 per-boot MM/DD labels.
  if (slotW >= PER_BOOT_MIN_SLOT_PX) {
    return {
      unit: 'boot',
      ticks: orderedBoots.map((boot, index) => ({
        index,
        x: padLeft + index * slotW + slotW / 2,
        label: formatDayLabel(boot.boot_start_utc),
        anchor: 'middle',
      })),
    };
  }

  const rawIsos = orderedBoots.map((b) => b.boot_start_utc);
  const dates: Array<Date | null> = rawIsos.map((iso) => {
    const d = new Date(iso);
    return Number.isNaN(d.getTime()) ? null : d;
  });

  const validDates = dates.filter((d): d is Date => d !== null);
  const firstMs = validDates.length > 0 ? validDates[0].getTime() : 0;
  const lastMs = validDates.length > 0 ? validDates[validDates.length - 1].getTime() : 0;
  const spanDays = Math.max(0, (lastMs - firstMs) / DAY_MS);

  const distinctDays = new Set(validDates.map(localDayKey)).size;
  const distinctWeeks = new Set(validDates.map(localWeekKey)).size;
  const distinctMonths = new Set(validDates.map(localMonthKey)).size;
  const distinctYears = new Set(validDates.map(localYearKey)).size;

  const fallbackOrder: TrendTickUnit[] =
    spanDays >= 540 && distinctYears >= 3 && distinctMonths > 12
      ? ['year', 'month', 'week', 'day', 'time']
      : spanDays >= 75 || distinctMonths >= 4
        ? ['month', 'week', 'day', 'time']
        : spanDays >= 21 && distinctWeeks >= 3
          ? ['week', 'day', 'time']
          : distinctDays >= 3
            ? ['day', 'time']
            : ['time'];

  let lastPlan: TrendAxisPlan = { unit: 'time', ticks: [] };

  for (const unit of fallbackOrder) {
    let candidates: CandidateTick[];
    let minGapPx: number;
    let preferBoundaryAtStart = false;

    if (unit === 'year') {
      candidates = collectBucketStarts(
        dates,
        rawIsos,
        padLeft,
        slotW,
        localYearKey,
        formatLocalYear,
      );
      minGapPx = 48;
      preferBoundaryAtStart = true;
    } else if (unit === 'month') {
      candidates = collectBucketStarts(
        dates,
        rawIsos,
        padLeft,
        slotW,
        localMonthKey,
        formatLocalMonth,
      );
      minGapPx = 58;
      preferBoundaryAtStart = true;
    } else if (unit === 'week') {
      candidates = collectBucketStarts(
        dates,
        rawIsos,
        padLeft,
        slotW,
        localWeekKey,
        formatLocalDay,
      );
      minGapPx = 48;
      preferBoundaryAtStart = true;
    } else if (unit === 'day') {
      candidates = collectBucketStarts(
        dates,
        rawIsos,
        padLeft,
        slotW,
        localDayKey,
        formatLocalDay,
      );
      minGapPx = 46;
    } else {
      // Fallback for high-frequency same-day bursts: show HH:mm (with MM/DD on first boot of each day)
      let prevDay: string | null = null;
      candidates = dates.map((d, index) => {
        const x = padLeft + index * slotW + slotW / 2;
        if (!d) return { index, x, label: formatDayLabel(rawIsos[index]) };
        const dayKey = localDayKey(d);
        const label =
          distinctDays > 1 && dayKey !== prevDay ? formatLocalDay(d) : formatLocalTime(d);
        prevDay = dayKey;
        return { index, x, label };
      });
      minGapPx = 48;
    }

    const ticks = spaceCandidates(candidates, minGapPx, padLeft, plotW, preferBoundaryAtStart);
    lastPlan = { unit, ticks };
    if (ticks.length >= 2) {
      return lastPlan;
    }
  }

  return lastPlan;
}
