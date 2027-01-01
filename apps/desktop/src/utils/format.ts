import { getLocaleMeta, type Lang } from '../i18n';
import type { BootRecord, PhaseWaterfallEntry } from '../types/boottime';

export type { Lang };

export function formatSeconds(ms: number | null | undefined, lang: Lang = 'en-US'): string {
  if (ms === null || ms === undefined || Number.isNaN(ms)) return '—';
  const unit = getLocaleMeta(lang).secondsUnit;
  return `${(ms / 1000).toFixed(1)}${unit}`;
}

export function formatDuration(ms: number | null | undefined): string {
  if (ms === null || ms === undefined || Number.isNaN(ms)) return '—';
  if (Math.abs(ms) < 1000) {
    return `${Math.round(ms)} ms`;
  }
  return `${(ms / 1000).toFixed(2)} s`;
}

export function formatSignedDuration(ms: number): string {
  const prefix = ms > 0 ? '+' : '';
  if (Math.abs(ms) < 1000) {
    return `${prefix}${Math.round(ms)} ms`;
  }
  return `${prefix}${(ms / 1000).toFixed(2)} s`;
}

export function formatSignedPct(pct: number | null | undefined): string {
  if (pct === null || pct === undefined || Number.isNaN(pct)) return '—';
  const prefix = pct > 0 ? '+' : '';
  return `${prefix}${pct.toFixed(1)}%`;
}

export function formatSignedOffset(ms: number): string {
  const prefix = ms >= 0 ? '+' : '';
  return `${prefix}${(ms / 1000).toFixed(1)} s`;
}

export function formatDateTime(iso: string | null | undefined, lang: Lang = 'en-US'): string {
  if (!iso) return '—';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  try {
    return new Intl.DateTimeFormat(lang, {
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
      hour12: false,
    }).format(d);
  } catch {
    return iso.slice(0, 16).replace('T', ' ');
  }
}

export function formatShortDate(iso: string, lang: Lang = 'en-US'): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  try {
    return new Intl.DateTimeFormat(lang, {
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
      hour12: false,
    }).format(d);
  } catch {
    return iso.slice(5, 16).replace('T', ' ');
  }
}

export function formatDayLabel(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso.slice(5, 10);
  const m = String(d.getMonth() + 1).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  return `${m}/${day}`;
}

export function formatRefreshTime(iso: string | null | undefined, lang: Lang = 'en-US'): string {
  if (!iso) return '—';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '—';
  const now = new Date();
  const sameDay =
    d.getFullYear() === now.getFullYear() &&
    d.getMonth() === now.getMonth() &&
    d.getDate() === now.getDate();
  try {
    if (sameDay) {
      return new Intl.DateTimeFormat(lang, {
        hour: '2-digit',
        minute: '2-digit',
        second: '2-digit',
        hour12: false,
      }).format(d);
    }
    return new Intl.DateTimeFormat(lang, {
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
      hour12: false,
    }).format(d);
  } catch {
    return sameDay ? iso.slice(11, 19) : iso.slice(5, 16).replace('T', ' ');
  }
}

/**
 * Mirrors crates/boottime-core/src/diagnostics.rs `build_phase_waterfall`.
 */
export function buildPhaseWaterfall(record: BootRecord): PhaseWaterfallEntry[] {
  const p = record.phases;
  const entries: PhaseWaterfallEntry[] = [];
  let cursor = 0;

  const fw = record.firmware_ms ?? p.firmware_ms;
  if (fw !== null && fw !== undefined) {
    entries.push({
      phase: 'firmware_ms',
      label: 'Firmware (BIOS/UEFI POST)',
      duration_ms: fw,
      start_offset_ms: 0,
      is_summary: false,
      is_firmware: true,
    });
  }

  const isResumeBreakdown =
    p.hiber_read_ms !== null &&
    p.hiber_read_ms !== undefined &&
    p.kernel_init_ms === null &&
    p.smss_init_ms === null &&
    p.winlogon_init_ms === null &&
    p.explorer_init_ms === null;

  if (p.hiber_read_ms !== null && p.hiber_read_ms !== undefined) {
    const startOffset = cursor;
    cursor += p.hiber_read_ms;
    entries.push({
      phase: 'hiber_read_ms',
      label: 'Hibernate image read',
      duration_ms: p.hiber_read_ms,
      start_offset_ms: startOffset,
      is_summary: false,
      is_firmware: false,
    });
  }

  if (isResumeBreakdown) {
    const resumePhases: Array<[string, string, number | null]> = [
      ['driver_init_ms', 'Driver init', p.driver_init_ms],
      ['devices_init_ms', 'Devices init', p.devices_init_ms],
    ];
    for (const [phase, label, duration] of resumePhases) {
      if (duration !== null) {
        const startOffset = cursor;
        cursor += duration;
        entries.push({
          phase,
          label,
          duration_ms: duration,
          start_offset_ms: startOffset,
          is_summary: false,
          is_firmware: false,
        });
      }
    }
  } else {
    const preDesktop: Array<[string, string, number | null]> = [
      ['kernel_init_ms', 'Kernel init', p.kernel_init_ms],
      ['driver_init_ms', 'Driver init', p.driver_init_ms],
      ['devices_init_ms', 'Devices init', p.devices_init_ms],
      ['prefetch_init_ms', 'Prefetch init', p.prefetch_init_ms],
      ['smss_init_ms', 'Session Manager (SMSS)', p.smss_init_ms],
      ['winlogon_init_ms', 'Winlogon init', p.winlogon_init_ms],
      ['explorer_init_ms', 'Explorer init', p.explorer_init_ms],
      ['shell_startup_ms', 'Shell startup', p.shell_startup_ms],
    ];

    for (const [phase, label, duration] of preDesktop) {
      if (phase === 'shell_startup_ms' && duration === null) {
        continue;
      }
      const startOffset = duration !== null ? cursor : null;
      if (duration !== null) {
        cursor += duration;
      }
      entries.push({
        phase,
        label,
        duration_ms: duration,
        start_offset_ms: startOffset,
        is_summary: false,
        is_firmware: false,
      });
    }
  }

  entries.push({
    phase: 'main_path_ms',
    label: 'To desktop (MainPath)',
    duration_ms: p.main_path_ms,
    start_offset_ms: 0,
    is_summary: true,
    is_firmware: false,
  });

  if (!isResumeBreakdown || p.user_logon_wait_ms > 0) {
    entries.push({
      phase: 'user_logon_wait_ms',
      label: 'User logon wait',
      duration_ms: p.user_logon_wait_ms,
      start_offset_ms: null,
      is_summary: false,
      is_firmware: false,
    });
  }

  if (!isResumeBreakdown || p.post_boot_ms > 0) {
    entries.push({
      phase: 'post_boot_ms',
      label: 'After desktop (PostBoot)',
      duration_ms: p.post_boot_ms,
      start_offset_ms: p.main_path_ms,
      is_summary: true,
      is_firmware: false,
    });
  }

  entries.push({
    phase: 'total_ms',
    label: 'Total OS boot',
    duration_ms: p.total_ms,
    start_offset_ms: 0,
    is_summary: true,
    is_firmware: false,
  });

  return entries;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(kb >= 100 ? 0 : 1)} KB`;
  const mb = kb / 1024;
  if (mb < 1024) return `${mb.toFixed(1)} MB`;
  return `${(mb / 1024).toFixed(2)} GB`;
}
