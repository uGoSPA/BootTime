import type {
  AclStatus,
  BackgroundSettings,
  BootComparison,
  BootDetailDto,
  BootOverviewDto,
  BootRecord,
  BootTimeClient,
  ChangeBaseline,
  ClientActionOutcome,
  CompareBootsArgs,
  ConflictPolicy,
  DashboardSnapshotDto,
  ExportHistoryResultDto,
  ExportLogResultDto,
  GetBootDetailArgs,
  GetSlowdownRankingArgs,
  HistoryArchiveDto,
  ImportPlanDto,
  ImportReportDto,
  LaunchTarget,
  ListBootsArgs,
  ListChangeHistoryArgs,
  ListStartupItemsArgs,
  LoadProgressDto,
  McpConfigDto,
  PhaseDelta,
  PhaseWaterfallEntry,
  RelaunchOutcome,
  ReleaseInfo,
  SlowdownItem,
  SlowdownRankingEntry,
  SnapshotConflictKey,
  StartupAttribution,
  StartupInventory,
  StartupInventoryDiff,
  StartupItem,
  ToggleResultDto,
  ToggleStartupItemArgs,
  UpdateApplyOutcome,
  UpdateCheckResult,
  UpdateSettings,
} from '../types/boottime';
import {
  buildDemoAttributions,
  buildDemoSlowdowns,
  DEMO_BOOTS,
  DEMO_CURRENT_BOOT,
  DEMO_DB_PATH,
  DEMO_LOG_PATH,
  DEMO_INITIAL_ACL,
  DEMO_INITIAL_BASELINES,
  DEMO_INITIAL_STARTUP_ITEMS,
  groupStartupInventory,
  MCP_READ_ONLY_TOOLS,
} from './mockData';

function triggerBrowserDownload(fileName: string, content: string, mimeType: string): void {
  if (
    typeof document === 'undefined' ||
    typeof URL === 'undefined' ||
    typeof URL.createObjectURL !== 'function'
  ) {
    return;
  }
  const blob = new Blob([content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = fileName;
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}

/**
 * Demo-only fixture helper mirroring `boottime_core::build_phase_waterfall`.
 * Production Tauri builds receive precomputed `phases` directly from Rust `BootDetailDto`.
 */
function buildDemoPhaseWaterfall(record: BootRecord): PhaseWaterfallEntry[] {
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

function avgRequired(boots: BootRecord[], pick: (b: BootRecord) => number): number | null {
  if (boots.length === 0) return null;
  const sum = boots.reduce((acc, b) => acc + pick(b), 0);
  return Math.round(sum / boots.length);
}

function avgOptional(boots: BootRecord[], pick: (b: BootRecord) => number | null): number | null {
  let sum = 0;
  let count = 0;
  for (const b of boots) {
    const val = pick(b);
    if (val !== null && val !== undefined) {
      sum += val;
      count += 1;
    }
  }
  return count === 0 ? null : Math.round(sum / count);
}

function computePhaseDelta(phase: string, beforeMs: number | null, afterMs: number | null): PhaseDelta {
  if (beforeMs !== null && afterMs !== null) {
    const deltaMs = afterMs - beforeMs;
    const deltaPct = beforeMs > 0 ? (deltaMs / beforeMs) * 100 : null;
    return {
      phase,
      before_ms: beforeMs,
      after_ms: afterMs,
      delta_ms: deltaMs,
      delta_pct: deltaPct,
    };
  }
  return {
    phase,
    before_ms: beforeMs,
    after_ms: afterMs,
    delta_ms: 0,
    delta_pct: null,
  };
}

export function computeBootComparison(
  beforeLabel: string,
  beforeBoots: BootRecord[],
  afterLabel: string,
  afterBoots: BootRecord[],
  startupDiff: StartupInventoryDiff | null,
): BootComparison {
  const beforeHiber = avgOptional(beforeBoots, (b) => b.phases.hiber_read_ms ?? null);
  const afterHiber = avgOptional(afterBoots, (b) => b.phases.hiber_read_ms ?? null);

  const phaseDeltas: PhaseDelta[] = [
    computePhaseDelta(
      'firmware_ms',
      avgOptional(beforeBoots, (b) => b.firmware_ms ?? b.phases.firmware_ms),
      avgOptional(afterBoots, (b) => b.firmware_ms ?? b.phases.firmware_ms),
    ),
    ...(beforeHiber !== null || afterHiber !== null
      ? [computePhaseDelta('hiber_read_ms', beforeHiber, afterHiber)]
      : []),
    computePhaseDelta(
      'kernel_init_ms',
      avgOptional(beforeBoots, (b) => b.phases.kernel_init_ms),
      avgOptional(afterBoots, (b) => b.phases.kernel_init_ms),
    ),
    computePhaseDelta(
      'driver_init_ms',
      avgOptional(beforeBoots, (b) => b.phases.driver_init_ms),
      avgOptional(afterBoots, (b) => b.phases.driver_init_ms),
    ),
    computePhaseDelta(
      'devices_init_ms',
      avgOptional(beforeBoots, (b) => b.phases.devices_init_ms),
      avgOptional(afterBoots, (b) => b.phases.devices_init_ms),
    ),
    computePhaseDelta(
      'prefetch_init_ms',
      avgOptional(beforeBoots, (b) => b.phases.prefetch_init_ms),
      avgOptional(afterBoots, (b) => b.phases.prefetch_init_ms),
    ),
    computePhaseDelta(
      'smss_init_ms',
      avgOptional(beforeBoots, (b) => b.phases.smss_init_ms),
      avgOptional(afterBoots, (b) => b.phases.smss_init_ms),
    ),
    computePhaseDelta(
      'winlogon_init_ms',
      avgOptional(beforeBoots, (b) => b.phases.winlogon_init_ms),
      avgOptional(afterBoots, (b) => b.phases.winlogon_init_ms),
    ),
    computePhaseDelta(
      'explorer_init_ms',
      avgOptional(beforeBoots, (b) => b.phases.explorer_init_ms),
      avgOptional(afterBoots, (b) => b.phases.explorer_init_ms),
    ),
    ...(avgOptional(beforeBoots, (b) => b.phases.shell_startup_ms) !== null ||
    avgOptional(afterBoots, (b) => b.phases.shell_startup_ms) !== null
      ? [
          computePhaseDelta(
            'shell_startup_ms',
            avgOptional(beforeBoots, (b) => b.phases.shell_startup_ms),
            avgOptional(afterBoots, (b) => b.phases.shell_startup_ms),
          ),
        ]
      : []),
    computePhaseDelta(
      'main_path_ms',
      avgRequired(beforeBoots, (b) => b.phases.main_path_ms),
      avgRequired(afterBoots, (b) => b.phases.main_path_ms),
    ),
    computePhaseDelta(
      'user_logon_wait_ms',
      avgRequired(beforeBoots, (b) => b.phases.user_logon_wait_ms),
      avgRequired(afterBoots, (b) => b.phases.user_logon_wait_ms),
    ),
    computePhaseDelta(
      'post_boot_ms',
      avgRequired(beforeBoots, (b) => b.phases.post_boot_ms),
      avgRequired(afterBoots, (b) => b.phases.post_boot_ms),
    ),
    computePhaseDelta(
      'total_ms',
      avgRequired(beforeBoots, (b) => b.phases.total_ms),
      avgRequired(afterBoots, (b) => b.phases.total_ms),
    ),
  ];

  return {
    before_label: beforeLabel,
    after_label: afterLabel,
    before_boot_count: beforeBoots.length,
    after_boot_count: afterBoots.length,
    phase_deltas: phaseDeltas,
    startup_diff: startupDiff,
  };
}

export function diffStartupInventories(
  before: StartupInventory,
  after: StartupInventory,
): StartupInventoryDiff {
  const beforeMap = new Map(before.items.map((item) => [item.id, item]));
  const afterMap = new Map(after.items.map((item) => [item.id, item]));

  const added: StartupItem[] = [];
  const removed: StartupItem[] = [];
  const enabled: StartupItem[] = [];
  const disabled: StartupItem[] = [];
  let unchangedCount = 0;

  for (const afterItem of after.items) {
    const beforeItem = beforeMap.get(afterItem.id);
    if (!beforeItem) {
      added.push({ ...afterItem });
    } else if (
      (beforeItem.state === 'disabled' || beforeItem.state === 'unknown') &&
      afterItem.state === 'enabled'
    ) {
      enabled.push({ ...afterItem });
    } else if (beforeItem.state === 'enabled' && afterItem.state === 'disabled') {
      disabled.push({ ...afterItem });
    } else {
      unchangedCount += 1;
    }
  }

  for (const beforeItem of before.items) {
    if (!afterMap.has(beforeItem.id)) {
      removed.push({ ...beforeItem });
    }
  }

  return {
    added: added.sort((a, b) => a.id.localeCompare(b.id)),
    removed: removed.sort((a, b) => a.id.localeCompare(b.id)),
    enabled: enabled.sort((a, b) => a.id.localeCompare(b.id)),
    disabled: disabled.sort((a, b) => a.id.localeCompare(b.id)),
    unchanged_count: unchangedCount,
  };
}

function findLinkedStartupItemId(name: string, items: StartupItem[]): string | null {
  const needle = name.toLowerCase().replace(/\.exe$/i, '');
  if (!needle) return null;
  const exact = items.find(
    (i) =>
      i.executable_path?.toLowerCase().includes(needle) ||
      i.command.toLowerCase().includes(needle) ||
      i.name.toLowerCase().includes(needle),
  );
  return exact?.id ?? null;
}

export interface MockClientOptions {
  emptyCache?: boolean;
}

export function createMockClient(options?: MockClientOptions): BootTimeClient {
  const simulateEmptyCache =
    options?.emptyCache ??
    (typeof window !== 'undefined' &&
      new URLSearchParams(window.location.search).get('demoInit') === '1');
  const boots: BootRecord[] = DEMO_BOOTS.map((b) => ({ ...b, phases: { ...b.phases } }));
  const slowdownsMap = buildDemoSlowdowns();
  const attributionsMap = buildDemoAttributions();
  let startupItems: StartupItem[] = DEMO_INITIAL_STARTUP_ITEMS.map((i) => ({
    ...i,
    triggers: [...i.triggers],
  }));
  let baselines: ChangeBaseline[] = DEMO_INITIAL_BASELINES.map((b) => ({ ...b }));
  let acl: AclStatus = { ...DEMO_INITIAL_ACL };
  let seqCounter = 3;

  // Snapshot before Baseline 1 (both OneDrive & Adobe CC enabled)
  const snapshotInitial = (): StartupInventory =>
    groupStartupInventory(
      DEMO_INITIAL_STARTUP_ITEMS.map((i) =>
        i.id === 'hkcu-run:onedrive' || i.id === 'task:adobe-creative-cloud'
          ? { ...i, state: 'enabled' }
          : { ...i },
      ),
      true,
      '2026-12-19T12:00:00.000Z',
    );

  // Snapshot after Baseline 1 (OneDrive disabled, Adobe CC enabled)
  const snapshotAfterOneDrive = (): StartupInventory =>
    groupStartupInventory(
      DEMO_INITIAL_STARTUP_ITEMS.map((i) =>
        i.id === 'task:adobe-creative-cloud' ? { ...i, state: 'enabled' } : { ...i },
      ),
      true,
      '2026-12-20T10:00:01.000Z',
    );

  // Chronological Startup Item snapshots matching HistoryArchive v1 (`startup_snapshots`)
  const startupSnapshots: StartupInventory[] = [
    snapshotInitial(),
    snapshotAfterOneDrive(),
    groupStartupInventory(startupItems, true, '2026-12-24T12:00:01.000Z'),
  ];

  const sortedBootsDesc = () =>
    [...boots].sort(
      (a, b) => new Date(b.boot_start_utc).getTime() - new Date(a.boot_start_utc).getTime(),
    );

  const getBootOverview = async (): Promise<BootOverviewDto> => {
    const desc = sortedBootsDesc();
    const asc = [...desc].reverse();
    const latestBoot = desc[0] ?? null;
    // Matches crates/boottime-app/src/sync.rs `is_current_boot_pending`
    const pendingCurrentBoot = latestBoot
      ? new Date(DEMO_CURRENT_BOOT.last_boot_utc).getTime() >
        new Date(latestBoot.recorded_at_utc).getTime()
      : true;

    return {
      current_boot: { ...DEMO_CURRENT_BOOT },
      firmware_ms: DEMO_CURRENT_BOOT.firmware_ms,
      pending_current_boot: pendingCurrentBoot,
      acl: { ...acl },
      stats: {
        boot_count: boots.length,
        oldest_boot_utc: asc[0]?.boot_start_utc ?? null,
        newest_boot_utc: desc[0]?.boot_start_utc ?? null,
        snapshot_count: startupSnapshots.length,
        baseline_count: baselines.length,
      },
      latest_boot: latestBoot ? { ...latestBoot, phases: { ...latestBoot.phases } } : null,
      db_path: DEMO_DB_PATH,
      log_path: DEMO_LOG_PATH,
    };
  };

  const listBoots = async (args?: ListBootsArgs): Promise<BootRecord[]> => {
    const desc = sortedBootsDesc();
    const limit = args?.limit ?? desc.length;
    return desc.slice(0, Math.max(0, limit)).map((b) => ({ ...b, phases: { ...b.phases } }));
  };

  const getBootDetail = async (args?: GetBootDetailArgs): Promise<BootDetailDto> => {
    const desc = sortedBootsDesc();
    const boot = args?.bootId
      ? desc.find((b) => b.boot_id === args.bootId) ?? desc[0]
      : desc[0];
    if (!boot) {
      throw new Error('No boot records available.');
    }
    const bootCopy = { ...boot, phases: { ...boot.phases } };
    const slowdowns = (slowdownsMap[boot.boot_id] ?? []).map((s) => ({ ...s }));
    const attribution = attributionsMap[boot.boot_id] ?? null;
    return {
      boot: bootCopy,
      phases: buildDemoPhaseWaterfall(bootCopy),
      slowdowns,
      attribution,
    };
  };

  const compareBoots = async (args?: CompareBootsArgs): Promise<BootComparison> => {
    const asc = [...sortedBootsDesc()].reverse();

    if (args?.baselineId) {
      const baseline = baselines.find((b) => b.id === args.baselineId);
      if (!baseline) {
        throw new Error(`Change baseline not found: ${args.baselineId}`);
      }
      const markerMs = new Date(baseline.changed_at_utc).getTime();
      let before = asc.filter((b) => new Date(b.boot_start_utc).getTime() < markerMs);
      let after = asc.filter((b) => new Date(b.boot_start_utc).getTime() >= markerMs);
      const windowSize = args.window && args.window > 0 ? args.window : undefined;
      if (windowSize) {
        before = before.slice(-windowSize);
        after = after.slice(0, windowSize);
      }

      let diff: StartupInventoryDiff;
      if (baseline.id === 'baseline-onedrive-001') {
        diff = diffStartupInventories(snapshotInitial(), snapshotAfterOneDrive());
      } else if (baseline.id === 'baseline-adobe-002') {
        diff = diffStartupInventories(
          snapshotAfterOneDrive(),
          groupStartupInventory(startupItems, true, baseline.changed_at_utc),
        );
      } else {
        const beforeInv = groupStartupInventory(
          startupItems.map((item) =>
            item.id === baseline.startup_item_id
              ? { ...item, state: baseline.previous_state }
              : { ...item },
          ),
          true,
          baseline.changed_at_utc,
        );
        const afterInv = groupStartupInventory(
          startupItems.map((item) =>
            item.id === baseline.startup_item_id
              ? { ...item, state: baseline.new_state }
              : { ...item },
          ),
          true,
          baseline.changed_at_utc,
        );
        diff = diffStartupInventories(beforeInv, afterInv);
      }

      return computeBootComparison(
        `Before ${baseline.startup_item_name}`,
        before,
        `After ${baseline.startup_item_name}`,
        after,
        diff,
      );
    }

    const beforeBoot =
      (args?.beforeBootId && boots.find((b) => b.boot_id === args.beforeBootId)) || asc[0];
    const afterBoot =
      (args?.afterBootId && boots.find((b) => b.boot_id === args.afterBootId)) ||
      asc[asc.length - 1];

    if (!beforeBoot || !afterBoot) {
      return computeBootComparison('Before', [], 'After', [], null);
    }

    const beforeSnap =
      new Date(beforeBoot.boot_start_utc).getTime() < new Date('2026-12-20T10:00:00.000Z').getTime()
        ? snapshotInitial()
        : new Date(beforeBoot.boot_start_utc).getTime() <
            new Date('2026-12-24T12:00:00.000Z').getTime()
          ? snapshotAfterOneDrive()
          : groupStartupInventory(startupItems, true, beforeBoot.boot_start_utc);
    const afterSnap =
      new Date(afterBoot.boot_start_utc).getTime() < new Date('2026-12-20T10:00:00.000Z').getTime()
        ? snapshotInitial()
        : new Date(afterBoot.boot_start_utc).getTime() <
            new Date('2026-12-24T12:00:00.000Z').getTime()
          ? snapshotAfterOneDrive()
          : groupStartupInventory(startupItems, true, afterBoot.boot_start_utc);

    return computeBootComparison(
      beforeBoot.boot_start_utc.slice(0, 16).replace('T', ' '),
      [beforeBoot],
      afterBoot.boot_start_utc.slice(0, 16).replace('T', ' '),
      [afterBoot],
      diffStartupInventories(beforeSnap, afterSnap),
    );
  };

  const getSlowdownRanking = async (
    args?: GetSlowdownRankingArgs,
  ): Promise<SlowdownRankingEntry[]> => {
    const limitBoots = args?.limitBoots ?? 12;
    const top = args?.top ?? 15;
    const sampled = sortedBootsDesc().slice(0, Math.max(1, limitBoots));

    const groups = new Map<
      string,
      {
        display_name: string;
        kind: SlowdownRankingEntry['kind'];
        occurrences: number;
        sum_degradation: number;
        max_degradation: number;
        sum_total: number;
        linked_startup_item_id: string | null;
      }
    >();

    for (const b of sampled) {
      const items = slowdownsMap[b.boot_id] ?? [];
      for (const s of items) {
        const key = `${s.kind}:${(s.name || s.display_name).toLowerCase()}`;
        const existing = groups.get(key) ?? {
          display_name: s.display_name,
          kind: s.kind,
          occurrences: 0,
          sum_degradation: 0,
          max_degradation: 0,
          sum_total: 0,
          linked_startup_item_id: findLinkedStartupItemId(s.name, startupItems),
        };
        existing.occurrences += 1;
        existing.sum_degradation += s.degradation_ms;
        existing.max_degradation = Math.max(existing.max_degradation, s.degradation_ms);
        existing.sum_total += s.total_ms;
        groups.set(key, existing);
      }
    }

    const ranked: SlowdownRankingEntry[] = Array.from(groups.entries()).map(([key, g]) => ({
      key,
      display_name: g.display_name,
      kind: g.kind,
      occurrences: g.occurrences,
      total_boots_sampled: sampled.length,
      avg_degradation_ms: g.sum_degradation / g.occurrences,
      max_degradation_ms: g.max_degradation,
      avg_total_ms: g.sum_total / g.occurrences,
      linked_startup_item_id: g.linked_startup_item_id,
    }));

    ranked.sort((a, b) => {
      if (b.avg_degradation_ms !== a.avg_degradation_ms) {
        return b.avg_degradation_ms - a.avg_degradation_ms;
      }
      if (b.avg_total_ms !== a.avg_total_ms) {
        return b.avg_total_ms - a.avg_total_ms;
      }
      if (b.max_degradation_ms !== a.max_degradation_ms) {
        return b.max_degradation_ms - a.max_degradation_ms;
      }
      return b.occurrences - a.occurrences;
    });

    return ranked.slice(0, Math.max(0, top));
  };

  const listStartupItems = async (args?: ListStartupItemsArgs): Promise<StartupInventory> => {
    const includeAdvanced = args?.includeAdvanced ?? false;
    return groupStartupInventory(startupItems, includeAdvanced, new Date().toISOString());
  };

  const toggleStartupItem = async (args: ToggleStartupItemArgs): Promise<ToggleResultDto> => {
    const idx = startupItems.findIndex((i) => i.id === args.itemId);
    if (idx === -1) {
      throw new Error(`Startup item not found: ${args.itemId}`);
    }
    const item = startupItems[idx];
    if (
      item.control_capability === 'read_only' ||
      item.control_capability === 'system_protected' ||
      item.control_capability === 'policy_managed'
    ) {
      throw new Error(`Startup item is not toggleable (${item.control_capability}).`);
    }

    const previousState = item.state;
    const newState = args.enabled ? 'enabled' : 'disabled';
    startupItems = startupItems.map((it, i) => (i === idx ? { ...it, state: newState } : it));

    const changedAt = new Date().toISOString();
    startupSnapshots.push(groupStartupInventory(startupItems, true, changedAt));
    const baseline: ChangeBaseline = {
      id: `baseline-demo-${String(seqCounter++).padStart(3, '0')}`,
      changed_at_utc: changedAt,
      startup_item_id: item.id,
      startup_item_name: item.name,
      source_kind: item.source_kind,
      previous_state: previousState,
      new_state: newState,
      note: args.note ?? null,
    };
    baselines = [baseline, ...baselines];

    return {
      outcome: {
        previous_state: previousState,
        new_state: newState,
        verified: true,
        message: 'Updated in demo mode and recorded Change Baseline.',
      },
      baseline,
    };
  };

  const listChangeHistory = async (args?: ListChangeHistoryArgs): Promise<ChangeBaseline[]> => {
    const sorted = [...baselines].sort(
      (a, b) => new Date(b.changed_at_utc).getTime() - new Date(a.changed_at_utc).getTime(),
    );
    const limit = args?.limit ?? sorted.length;
    return sorted.slice(0, Math.max(0, limit)).map((b) => ({ ...b }));
  };

  const getAclStatus = async (): Promise<AclStatus> => ({ ...acl });

  const grantAcl = async (): Promise<AclStatus> => {
    acl = {
      state: 'granted',
      backup_exists: true,
      message: 'Read-only access granted for Diagnostics-Performance (demo mode).',
    };
    return { ...acl };
  };

  const restoreAcl = async (): Promise<AclStatus> => {
    acl = {
      state: 'not_granted',
      backup_exists: false,
      message: 'Original Event Log ACL restored (demo mode).',
    };
    return { ...acl };
  };

  const getMcpConfig = async (): Promise<McpConfigDto> => {
    const command = 'C:\\Program Files\\BootTime\\boottime.exe';
    const args = ['--mcp'];
    const jsonConfig = JSON.stringify(
      {
        mcpServers: {
          boottime: {
            command,
            args,
          },
        },
      },
      null,
      2,
    );
    const aiPrompt = [
      'Please connect to my local BootTime MCP server (strictly read-only):',
      `- Command: ${command}`,
      `- Args: ${args.join(' ')}`,
      `- Tools: ${MCP_READ_ONLY_TOOLS.join(', ')}`,
      'Then summarize my recent boot trends, top slowdown items, and the impact of my latest Change Baseline.',
    ].join('\n');

    return {
      command,
      args,
      json_config: jsonConfig,
      ai_prompt: aiPrompt,
      tools: [...MCP_READ_ONLY_TOOLS],
    };
  };

  const exportHistoryJson = async (): Promise<string> => {
    const overview = await getBootOverview();
    const archive: HistoryArchiveDto = {
      format_version: 1,
      exported_at_utc: new Date().toISOString(),
      stats: overview.stats,
      boots: sortedBootsDesc(),
      slowdowns_by_boot: slowdownsMap,
      attributions_by_boot: attributionsMap,
      baselines: await listChangeHistory(),
      startup_snapshots: [...startupSnapshots],
      latest_startup_snapshot: startupSnapshots[startupSnapshots.length - 1] ?? null,
    };
    return JSON.stringify(archive, null, 2);
  };

  const exportHistoryToFile = async (): Promise<ExportHistoryResultDto> => {
    const json = await exportHistoryJson();
    const now = new Date();
    const pad = (n: number) => String(n).padStart(2, '0');
    const stamp = `${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-${pad(now.getHours())}${pad(now.getMinutes())}${pad(now.getSeconds())}`;
    const fileName = `boottime-history-${stamp}.json`;
    triggerBrowserDownload(fileName, json, 'application/json;charset=utf-8');
    const bytes = new TextEncoder().encode(json).length;
    return {
      path: `Downloads\\${fileName}`,
      file_name: fileName,
      bytes,
      boot_count: boots.length,
    };
  };

  const exportLogsToFile = async (): Promise<ExportLogResultDto> => {
    const now = new Date();
    const pad = (n: number) => String(n).padStart(2, '0');
    const stamp = `${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-${pad(now.getHours())}${pad(now.getMinutes())}${pad(now.getSeconds())}`;
    const fileName = `boottime-logs-${stamp}.log`;
    const sample = [
      'BootTime Diagnostic Logs (Demo Mode)',
      `Exported: ${now.toISOString()}`,
      'Version: v4.0.0-beta2',
      '',
      `${now.toISOString()} [INFO] [app] launch v4.0.0-beta2 elevated=false`,
      `${now.toISOString()} [INFO] [update.check] current=4.0.0-beta2 latest=4.0.0 available=true`,
    ].join('\n');
    triggerBrowserDownload(fileName, sample, 'text/plain;charset=utf-8');
    const bytes = new TextEncoder().encode(sample).length;
    return {
      path: `Downloads\\${fileName}`,
      file_name: fileName,
      bytes,
      line_count: sample.split('\n').length,
    };
  };

  const revealExportedFile = async (_path: string): Promise<ClientActionOutcome> => {
    // Demo mode surfaces confirmation via toast stack.
    return { simulated: true };
  };

  const canonicalize = (value: unknown): string => {
    if (value === null || typeof value !== 'object') {
      return JSON.stringify(value);
    }
    if (Array.isArray(value)) {
      return `[${value.map((item) => canonicalize(item)).join(',')}]`;
    }
    const obj = value as Record<string, unknown>;
    const keys = Object.keys(obj)
      .filter((k) => obj[k] !== undefined)
      .sort();
    return `{${keys.map((k) => `${JSON.stringify(k)}:${canonicalize(obj[k])}`).join(',')}}`;
  };

  const snapshotKeyString = (inv: StartupInventory): string =>
    `${inv.scanned_at_utc}|${inv.include_advanced ? '1' : '0'}`;

  interface ParsedArchive {
    format_version: number;
    boots: BootRecord[];
    slowdowns_by_boot: Record<string, SlowdownItem[]>;
    attributions_by_boot?: Record<string, StartupAttribution>;
    baselines: ChangeBaseline[];
    snapshots: StartupInventory[];
  }

  const parseAndValidateArchive = (rawJson: string): ParsedArchive => {
    let parsed: unknown;
    try {
      parsed = JSON.parse(rawJson);
    } catch (err) {
      throw new Error(`invalid JSON: ${err instanceof Error ? err.message : String(err)}`);
    }
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
      throw new Error('archive root must be a JSON object');
    }
    const rec = parsed as Partial<HistoryArchiveDto>;
    const formatVersion = rec.format_version ?? 0;
    if (!Number.isInteger(formatVersion) || formatVersion < 0 || formatVersion > 1) {
      throw new Error(`unsupported archive format_version ${String(formatVersion)} (max supported: 1)`);
    }
    const archiveBoots = Array.isArray(rec.boots) ? rec.boots : [];
    const bootIdSet = new Set<string>();
    for (const boot of archiveBoots) {
      if (!boot || typeof boot.boot_id !== 'string' || !boot.boot_id.trim()) {
        throw new Error('boot record has empty boot_id');
      }
      if (bootIdSet.has(boot.boot_id)) {
        throw new Error(`duplicate boot_id "${boot.boot_id}" in archive`);
      }
      bootIdSet.add(boot.boot_id);
    }
    const slowdownsByBoot =
      rec.slowdowns_by_boot && typeof rec.slowdowns_by_boot === 'object'
        ? rec.slowdowns_by_boot
        : {};
    for (const bootId of Object.keys(slowdownsByBoot)) {
      if (!bootIdSet.has(bootId)) {
        throw new Error(`orphan slowdown entry references missing boot_id "${bootId}"`);
      }
    }
    const attributionsByBoot =
      rec.attributions_by_boot && typeof rec.attributions_by_boot === 'object'
        ? rec.attributions_by_boot
        : undefined;
    if (attributionsByBoot) {
      for (const bootId of Object.keys(attributionsByBoot)) {
        if (!bootIdSet.has(bootId)) {
          throw new Error(`orphan attribution entry references missing boot_id "${bootId}"`);
        }
      }
    }
    const archiveBaselines = Array.isArray(rec.baselines) ? rec.baselines : [];
    const baselineIdSet = new Set<string>();
    for (const bl of archiveBaselines) {
      if (!bl || typeof bl.id !== 'string' || !bl.id.trim()) {
        throw new Error('change baseline has empty id');
      }
      if (baselineIdSet.has(bl.id)) {
        throw new Error(`duplicate change baseline id "${bl.id}" in archive`);
      }
      baselineIdSet.add(bl.id);
    }
    const rawSnapshots: StartupInventory[] = [
      ...(Array.isArray(rec.startup_snapshots) ? rec.startup_snapshots : []),
      ...(rec.latest_startup_snapshot ? [rec.latest_startup_snapshot] : []),
    ];
    const snapshotMap = new Map<string, StartupInventory>();
    for (const snap of rawSnapshots) {
      const key = snapshotKeyString(snap);
      const existing = snapshotMap.get(key);
      if (existing && canonicalize(existing) !== canonicalize(snap)) {
        throw new Error(
          `conflicting duplicate startup snapshot at ${snap.scanned_at_utc} (include_advanced=${snap.include_advanced})`,
        );
      }
      snapshotMap.set(key, snap);
    }

    return {
      format_version: formatVersion,
      boots: archiveBoots,
      slowdowns_by_boot: slowdownsByBoot,
      attributions_by_boot: attributionsByBoot,
      baselines: archiveBaselines,
      snapshots: [...snapshotMap.values()],
    };
  };

  const classifyBootEntry = (
    archive: ParsedArchive,
    incoming: BootRecord,
  ): 'new' | 'identical' | 'conflict' => {
    const localBoot = boots.find((b) => b.boot_id === incoming.boot_id);
    if (!localBoot) return 'new';
    const localSlowdowns = slowdownsMap[incoming.boot_id] ?? [];
    const incomingSlowdowns = archive.slowdowns_by_boot[incoming.boot_id] ?? [];
    const bootMatches = canonicalize(localBoot) === canonicalize(incoming);
    const slowdownsMatch = canonicalize(localSlowdowns) === canonicalize(incomingSlowdowns);
    const attrMatches =
      archive.attributions_by_boot === undefined
        ? true
        : canonicalize(attributionsMap[incoming.boot_id] ?? null) ===
          canonicalize(archive.attributions_by_boot[incoming.boot_id] ?? null);
    return bootMatches && slowdownsMatch && attrMatches ? 'identical' : 'conflict';
  };

  const planHistoryImport = async (rawJson: string): Promise<ImportPlanDto> => {
    const archive = parseAndValidateArchive(rawJson);
    const plan: ImportPlanDto = {
      archive_format_version: archive.format_version,
      new_boots: 0,
      identical_boots: 0,
      conflicting_boot_ids: [],
      new_baselines: 0,
      identical_baselines: 0,
      conflicting_baseline_ids: [],
      new_snapshots: 0,
      identical_snapshots: 0,
      conflicting_snapshots: [],
    };

    for (const boot of archive.boots) {
      const disp = classifyBootEntry(archive, boot);
      if (disp === 'new') plan.new_boots += 1;
      else if (disp === 'identical') plan.identical_boots += 1;
      else plan.conflicting_boot_ids.push(boot.boot_id);
    }

    for (const bl of archive.baselines) {
      const localBl = baselines.find((b) => b.id === bl.id);
      if (!localBl) plan.new_baselines += 1;
      else if (canonicalize(localBl) === canonicalize(bl)) plan.identical_baselines += 1;
      else plan.conflicting_baseline_ids.push(bl.id);
    }

    for (const snap of archive.snapshots) {
      const key = snapshotKeyString(snap);
      const localSnap = startupSnapshots.find((s) => snapshotKeyString(s) === key);
      if (!localSnap) plan.new_snapshots += 1;
      else if (canonicalize(localSnap) === canonicalize(snap)) plan.identical_snapshots += 1;
      else {
        const conflictKey: SnapshotConflictKey = {
          scanned_at_utc: snap.scanned_at_utc,
          include_advanced: snap.include_advanced,
        };
        plan.conflicting_snapshots.push(conflictKey);
      }
    }

    return plan;
  };

  const applyHistoryImport = async (
    rawJson: string,
    policy: ConflictPolicy,
  ): Promise<ImportReportDto> => {
    const archive = parseAndValidateArchive(rawJson);
    const report: ImportReportDto = {
      policy,
      boots_inserted: 0,
      boots_overwritten: 0,
      boots_skipped: 0,
      baselines_inserted: 0,
      baselines_overwritten: 0,
      baselines_skipped: 0,
      snapshots_inserted: 0,
      snapshots_overwritten: 0,
      snapshots_skipped: 0,
    };

    for (const boot of archive.boots) {
      const disp = classifyBootEntry(archive, boot);
      if (disp === 'identical' || (disp === 'conflict' && policy === 'keep_local')) {
        report.boots_skipped += 1;
        continue;
      }
      const cloned: BootRecord = { ...boot, phases: { ...boot.phases } };
      const existingIdx = boots.findIndex((b) => b.boot_id === boot.boot_id);
      if (existingIdx >= 0) {
        boots[existingIdx] = cloned;
        report.boots_overwritten += 1;
      } else {
        boots.push(cloned);
        report.boots_inserted += 1;
      }
      slowdownsMap[boot.boot_id] = (archive.slowdowns_by_boot[boot.boot_id] ?? []).map((s) => ({
        ...s,
      }));
      if (archive.attributions_by_boot !== undefined) {
        const incomingAttr = archive.attributions_by_boot[boot.boot_id];
        if (incomingAttr) {
          attributionsMap[boot.boot_id] = incomingAttr;
        } else {
          delete attributionsMap[boot.boot_id];
        }
      }
    }

    for (const bl of archive.baselines) {
      const existingIdx = baselines.findIndex((b) => b.id === bl.id);
      if (existingIdx < 0) {
        baselines = [{ ...bl }, ...baselines];
        report.baselines_inserted += 1;
      } else if (canonicalize(baselines[existingIdx]) === canonicalize(bl)) {
        report.baselines_skipped += 1;
      } else if (policy === 'overwrite_with_imported') {
        baselines[existingIdx] = { ...bl };
        report.baselines_overwritten += 1;
      } else {
        report.baselines_skipped += 1;
      }
    }

    for (const snap of archive.snapshots) {
      const key = snapshotKeyString(snap);
      const existingIdx = startupSnapshots.findIndex((s) => snapshotKeyString(s) === key);
      if (existingIdx < 0) {
        startupSnapshots.push(snap);
        report.snapshots_inserted += 1;
      } else if (canonicalize(startupSnapshots[existingIdx]) === canonicalize(snap)) {
        report.snapshots_skipped += 1;
      } else if (policy === 'overwrite_with_imported') {
        startupSnapshots[existingIdx] = snap;
        report.snapshots_overwritten += 1;
      } else {
        report.snapshots_skipped += 1;
      }
    }

    return report;
  };

  const ALWAYS_ADMIN_KEY = 'boottime.demo.alwaysRunAsAdmin';
  let demoAlwaysRunAsAdmin = false;
  if (typeof window !== 'undefined') {
    try {
      const stored = window.localStorage.getItem(ALWAYS_ADMIN_KEY);
      demoAlwaysRunAsAdmin = stored === 'true' || stored === '1';
    } catch {
      // ignore storage errors
    }
  }
  let demoElevated = false;

  const DEMO_HIBERNATE_TASK_CMD = '"C:\\Program Files\\BootTime\\BootTime.exe" --post-resume';

  let backgroundState: BackgroundSettings = {
    startup_task_enabled: true,
    startup_registration: 'enabled',
    startup_command: '"C:\\Program Files\\BootTime\\BootTime.exe" --post-boot',
    post_boot_notify_enabled: true,
    effective_post_boot_notify: true,
    hibernate_notify_enabled: false,
    hibernate_task_registration: 'not_registered',
    hibernate_task_command: null,
    effective_hibernate_notify: false,
    windows_app_identity_registered: true,
    windows_notifications_enabled: true,
    last_notified_boot_id: DEMO_BOOTS[0]?.boot_id ?? null,
    last_post_boot_run_utc: DEMO_BOOTS[0]?.recorded_at_utc ?? new Date().toISOString(),
    is_elevated: demoElevated,
    always_run_as_admin: demoAlwaysRunAsAdmin,
  };

  const getBackgroundSettings = async (): Promise<BackgroundSettings> => ({
    ...backgroundState,
    is_elevated: demoElevated,
    always_run_as_admin: demoAlwaysRunAsAdmin,
  });

  const setStartupTaskEnabled = async (enabled: boolean): Promise<BackgroundSettings> => {
    const hibernateActive = enabled && backgroundState.hibernate_notify_enabled;
    backgroundState = {
      ...backgroundState,
      startup_task_enabled: enabled,
      startup_registration: enabled ? 'enabled' : 'disabled',
      effective_post_boot_notify: enabled && backgroundState.post_boot_notify_enabled,
      hibernate_task_registration: hibernateActive ? 'enabled' : 'not_registered',
      hibernate_task_command: hibernateActive ? DEMO_HIBERNATE_TASK_CMD : null,
      effective_hibernate_notify: hibernateActive,
      is_elevated: demoElevated,
      always_run_as_admin: demoAlwaysRunAsAdmin,
    };
    return { ...backgroundState };
  };

  const setPostBootNotifyEnabled = async (enabled: boolean): Promise<BackgroundSettings> => {
    backgroundState = {
      ...backgroundState,
      post_boot_notify_enabled: enabled,
      effective_post_boot_notify: backgroundState.startup_task_enabled && enabled,
      is_elevated: demoElevated,
      always_run_as_admin: demoAlwaysRunAsAdmin,
    };
    return { ...backgroundState };
  };

  const setHibernateNotifyEnabled = async (enabled: boolean): Promise<BackgroundSettings> => {
    const hibernateActive = backgroundState.startup_task_enabled && enabled;
    backgroundState = {
      ...backgroundState,
      hibernate_notify_enabled: enabled,
      hibernate_task_registration: hibernateActive ? 'enabled' : 'not_registered',
      hibernate_task_command: hibernateActive ? DEMO_HIBERNATE_TASK_CMD : null,
      effective_hibernate_notify: hibernateActive,
      is_elevated: demoElevated,
      always_run_as_admin: demoAlwaysRunAsAdmin,
    };
    return { ...backgroundState };
  };

  const setPreferredLanguage = async (_lang: string): Promise<void> => {
    // Demo mode stores UI language in localStorage via persistLang.
  };

  const sendTestBootNotification = async (_lang?: string): Promise<void> => {
    // Demo mode surfaces confirmation via in-app toast stack.
  };

  const repairWindowsIdentity = async (): Promise<BackgroundSettings> => {
    backgroundState = {
      ...backgroundState,
      windows_app_identity_registered: true,
      windows_notifications_enabled: backgroundState.windows_notifications_enabled ?? true,
      is_elevated: demoElevated,
      always_run_as_admin: demoAlwaysRunAsAdmin,
    };
    return { ...backgroundState };
  };

  const setAlwaysRunAsAdmin = async (enabled: boolean): Promise<BackgroundSettings> => {
    demoAlwaysRunAsAdmin = enabled;
    if (typeof window !== 'undefined') {
      try {
        window.localStorage.setItem(ALWAYS_ADMIN_KEY, enabled ? '1' : '0');
      } catch {
        // ignore storage errors
      }
    }
    backgroundState = {
      ...backgroundState,
      is_elevated: demoElevated,
      always_run_as_admin: demoAlwaysRunAsAdmin,
    };
    return { ...backgroundState };
  };

  const relaunchAsAdmin = async (): Promise<RelaunchOutcome> => {
    if (demoElevated) {
      return { status: 'already_elevated' };
    }
    demoElevated = true;
    backgroundState = {
      ...backgroundState,
      is_elevated: true,
      always_run_as_admin: demoAlwaysRunAsAdmin,
    };
    return {
      status: 'simulated',
      settings: { ...backgroundState },
    };
  };

  const openWindowsSettings = async (_uri: string): Promise<ClientActionOutcome> => {
    // Demo mode surfaces a toast describing the Windows Settings URI.
    return { simulated: true };
  };

  const getLaunchTarget = async (): Promise<LaunchTarget | null> => null;

  const AUTO_CHECK_KEY = 'boottime.demo.autoCheckUpdates';
  const INCLUDE_PRERELEASES_KEY = 'boottime.demo.includePrereleases';
  const SKIPPED_VERSION_KEY = 'boottime.demo.skippedVersion';
  const DEMO_PRERELEASE_RELEASE: ReleaseInfo = {
    tag_name: 'v4.1.0-beta1',
    version: '4.1.0-beta1',
    name: 'BootTime 4.1.0-beta1',
    body: [
      '## Highlights',
      '- Preview **Beta Channel** builds directly inside BootTime Settings.',
      '- Includes early localization and installer polish ahead of stable release.',
      '',
      '## 更新说明（中文）',
      '- 支持在设置页直接接收 **Beta 测试版** 预览更新。',
      '- 提前体验多语言与安装器细节优化。',
      '',
      '## Assets',
      '- `BootTime_4.1.0-beta1_x64-setup.exe`',
      '- `SHA256SUMS.txt`',
    ].join('\n'),
    localized_notes: {
      'en-US': [
        '- Preview **Beta Channel** builds directly inside BootTime Settings.',
        '- Includes early localization and installer polish ahead of stable release.',
      ].join('\n'),
      'zh-CN': [
        '- 支持在设置页直接接收 **Beta 测试版** 预览更新。',
        '- 提前体验多语言与安装器细节优化。',
      ].join('\n'),
    },
    html_url: 'https://github.com/uGoSPA/BootTime/releases/tag/v4.1.0-beta1',
    published_at: '2027-01-02T05:00:00.000Z',
    prerelease: true,
    assets: [
      {
        name: 'BootTime_4.1.0-beta1_x64-setup.exe',
        download_url:
          'https://github.com/uGoSPA/BootTime/releases/download/v4.1.0-beta1/BootTime_4.1.0-beta1_x64-setup.exe',
        size: 9_620_000,
      },
      {
        name: 'SHA256SUMS.txt',
        download_url:
          'https://github.com/uGoSPA/BootTime/releases/download/v4.1.0-beta1/SHA256SUMS.txt',
        size: 512,
      },
    ],
  };
  const DEMO_LATEST_RELEASE: ReleaseInfo = {
    tag_name: 'v4.0.0',
    version: '4.0.0',
    name: 'BootTime 4.0.0',
    body: [
      '## Highlights',
      '- Added **Boot Comparison Presets** to compare Cold vs. Cold boots across weekly windows.',
      '- Faster `ScheduledTask` and MSIX `StartupTask` enumeration on machines with 200+ tasks.',
      '- Improved dark-mode contrast for Event 101/106 warning badges and phase delta tooltips.',
      '',
      '## 中文说明',
      '- 新增 **开机对比预设**，可按周维度快速对比冷启动耗时变化。',
      '- 优化包含 200+ 计划任务的机器上 `ScheduledTask` 与 MSIX `StartupTask` 枚举速度。',
      '- 改善深色模式下 Event 101/106 警告徽章与阶段差值提示的对比度。',
      '',
      '## Assets',
      '- `BootTime_4.0.0_x64-setup.exe`',
      '- `SHA256SUMS.txt`',
      '',
      '**Full Changelog**: https://github.com/uGoSPA/BootTime/compare/v4.0.0-beta2...v4.0.0',
    ].join('\n'),
    localized_notes: {
      'en-US': [
        '- Added **Boot Comparison Presets** to compare Cold vs. Cold boots across weekly windows.',
        '- Faster `ScheduledTask` and MSIX `StartupTask` enumeration on machines with 200+ tasks.',
        '- Improved dark-mode contrast for Event 101/106 warning badges and phase delta tooltips.',
      ].join('\n'),
      'zh-CN': [
        '- 新增 **开机对比预设**，可按周维度快速对比冷启动耗时变化。',
        '- 优化包含 200+ 计划任务的机器上 `ScheduledTask` 与 MSIX `StartupTask` 枚举速度。',
        '- 改善深色模式下 Event 101/106 警告徽章与阶段差值提示的对比度。',
      ].join('\n'),
    },
    html_url: 'https://github.com/uGoSPA/BootTime/releases/tag/v4.0.0',
    published_at: '2027-01-01T15:00:00.000Z',
    prerelease: false,
    assets: [
      {
        name: 'BootTime_4.0.0_x64-setup.exe',
        download_url:
          'https://github.com/uGoSPA/BootTime/releases/download/v4.0.0/BootTime_4.0.0_x64-setup.exe',
        size: 9_420_000,
      },
      {
        name: 'SHA256SUMS.txt',
        download_url:
          'https://github.com/uGoSPA/BootTime/releases/download/v4.0.0/SHA256SUMS.txt',
        size: 512,
      },
    ],
  };

  const readStoredBool = (key: string, fallback: boolean): boolean => {
    if (typeof window === 'undefined') return fallback;
    try {
      const raw = window.localStorage.getItem(key);
      if (raw === 'false' || raw === '0') return false;
      if (raw === 'true' || raw === '1') return true;
    } catch {
      // ignore storage errors
    }
    return fallback;
  };

  const readStoredStr = (key: string): string | null => {
    if (typeof window === 'undefined') return null;
    try {
      const raw = window.localStorage.getItem(key);
      return raw && raw.trim() ? raw.trim().replace(/^v/i, '') : null;
    } catch {
      return null;
    }
  };

  const writeStored = (key: string, value: string | null): void => {
    if (typeof window === 'undefined') return;
    try {
      if (value === null) window.localStorage.removeItem(key);
      else window.localStorage.setItem(key, value);
    } catch {
      // ignore storage errors
    }
  };

  let updateState: UpdateSettings = {
    current_version: '4.0.0-beta2',
    edition: 'full_installed',
    arch: 'x64',
    auto_check_updates: readStoredBool(AUTO_CHECK_KEY, true),
    include_prereleases: readStoredBool(INCLUDE_PRERELEASES_KEY, false),
    skipped_version: readStoredStr(SKIPPED_VERSION_KEY),
    last_checked_utc: null,
  };

  const getUpdateSettings = async (): Promise<UpdateSettings> => ({
    ...updateState,
  });

  const setAutoCheckUpdates = async (enabled: boolean): Promise<UpdateSettings> => {
    writeStored(AUTO_CHECK_KEY, enabled ? 'true' : 'false');
    updateState = { ...updateState, auto_check_updates: enabled };
    return { ...updateState };
  };

  const setIncludePrereleases = async (enabled: boolean): Promise<UpdateSettings> => {
    writeStored(INCLUDE_PRERELEASES_KEY, enabled ? 'true' : 'false');
    updateState = { ...updateState, include_prereleases: enabled };
    return { ...updateState };
  };

  const skipUpdateVersion = async (version: string | null): Promise<UpdateSettings> => {
    const norm = version ? version.trim().replace(/^v/i, '') : null;
    const cleaned = norm && norm.length > 0 ? norm : null;
    writeStored(SKIPPED_VERSION_KEY, cleaned);
    updateState = { ...updateState, skipped_version: cleaned };
    return { ...updateState };
  };

  const checkForUpdates = async (): Promise<UpdateCheckResult> => {
    const checkedAt = new Date().toISOString();
    updateState = { ...updateState, last_checked_utc: checkedAt };
    const target = updateState.include_prereleases ? DEMO_PRERELEASE_RELEASE : DEMO_LATEST_RELEASE;
    const isSkipped = updateState.skipped_version === target.version;
    return {
      current_version: updateState.current_version,
      edition: updateState.edition,
      arch: updateState.arch,
      update_available: true,
      is_skipped: isSkipped,
      should_notify: !isSkipped,
      latest: target,
      asset_name: `BootTime_${target.version}_x64-setup.exe`,
      checked_at_utc: checkedAt,
    };
  };

  const applyUpdate = async (
    release: ReleaseInfo,
    onProgress?: (progress: {
      stage:
        | 'preparing'
        | 'downloading_checksums'
        | 'downloading_asset'
        | 'verifying_checksum'
        | 'extracting'
        | 'launching'
        | 'completed';
      percent: number | null;
      downloaded_bytes: number;
      total_bytes: number | null;
      asset_name: string;
    }) => void,
  ): Promise<UpdateApplyOutcome> => {
    const assetName = `BootTime_${release.version}_x64-setup.exe`;
    const matched = release.assets.find((a) => a.name === assetName);
    const total = matched?.size && matched.size > 0 ? matched.size : 9_420_000;
    if (onProgress) {
      const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));
      const steps: Array<{
        stage:
          | 'preparing'
          | 'downloading_checksums'
          | 'downloading_asset'
          | 'verifying_checksum'
          | 'launching'
          | 'completed';
        percent: number;
        downloaded_bytes: number;
        delay: number;
      }> = [
        { stage: 'preparing', percent: 5, downloaded_bytes: 0, delay: 90 },
        { stage: 'downloading_checksums', percent: 10, downloaded_bytes: 0, delay: 110 },
        {
          stage: 'downloading_asset',
          percent: 26,
          downloaded_bytes: Math.round(total * 0.21),
          delay: 150,
        },
        {
          stage: 'downloading_asset',
          percent: 54,
          downloaded_bytes: Math.round(total * 0.59),
          delay: 150,
        },
        {
          stage: 'downloading_asset',
          percent: 82,
          downloaded_bytes: Math.round(total * 0.96),
          delay: 140,
        },
        { stage: 'verifying_checksum', percent: 92, downloaded_bytes: total, delay: 120 },
        { stage: 'launching', percent: 97, downloaded_bytes: total, delay: 110 },
        { stage: 'completed', percent: 100, downloaded_bytes: total, delay: 60 },
      ];
      for (const s of steps) {
        onProgress({
          stage: s.stage,
          percent: s.percent,
          downloaded_bytes: s.downloaded_bytes,
          total_bytes: total,
          asset_name: assetName,
        });
        await wait(s.delay);
      }
    }
    return {
      applied_version: release.version,
      edition: updateState.edition,
      asset_name: assetName,
      sha256: 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
      requires_restart: false,
      message: `Demo mode: simulated SHA-256 verification and update to v${release.version}.`,
    };
  };

  const openExternalUrl = async (_url: string): Promise<ClientActionOutcome> => {
    // Demo mode surfaces confirmation via toast stack.
    return { simulated: true };
  };

  const getSystemAppearance = async () => ({
    supports_system_accent: true,
    supports_mica: true,
    windows_build: 22631,
    accent_hex: '#6b69d6',
    accent_light_hex: '#5452b8',
    accent_dark_hex: '#9c9aff',
    transparency_enabled: true,
    always_show_scrollbars: false,
  });

  const buildDashboardSnapshot = async (
    fromCache: boolean,
    hasCachedData: boolean,
  ): Promise<DashboardSnapshotDto> => {
    if (!hasCachedData) {
      const ov = await getBootOverview();
      return {
        from_cache: fromCache,
        has_cached_data: false,
        overview: {
          ...ov,
          latest_boot: null,
          stats: {
            boot_count: 0,
            oldest_boot_utc: null,
            newest_boot_utc: null,
            snapshot_count: 0,
            baseline_count: 0,
          },
        },
        boots: [],
        ranking: [],
        baselines: [],
        inventory: null,
      };
    }

    const [ov, bootList, rankList, blList, fullInv] = await Promise.all([
      getBootOverview(),
      listBoots({ limit: 50 }),
      getSlowdownRanking({ limitBoots: 12, top: 15 }),
      listChangeHistory({ limit: 50 }),
      listStartupItems({ includeAdvanced: true }),
    ]);

    return {
      from_cache: fromCache,
      has_cached_data: true,
      overview: ov,
      boots: bootList,
      ranking: rankList,
      baselines: blList,
      inventory: fullInv,
    };
  };

  const getCachedDashboard = async (): Promise<DashboardSnapshotDto> =>
    buildDashboardSnapshot(true, !simulateEmptyCache);

  const refreshLiveDashboard = async (
    onProgress?: (progress: LoadProgressDto) => void,
  ): Promise<DashboardSnapshotDto> => {
    if (onProgress) {
      const delay = simulateEmptyCache ? 180 : 35;
      const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));
      const stages: LoadProgressDto[] = [
        { stage: 'opening_db', percent: 12 },
        { stage: 'checking_access', percent: 25 },
        { stage: 'reading_telemetry', percent: 50 },
        { stage: 'scanning_startup', percent: 78 },
        { stage: 'correlating', percent: 92 },
        { stage: 'ready', percent: 100 },
      ];
      for (const step of stages) {
        onProgress(step);
        if (step.stage !== 'ready') {
          await wait(delay);
        }
      }
    }
    return buildDashboardSnapshot(false, true);
  };

  return {
    isDemo: true,
    getCachedDashboard,
    refreshLiveDashboard,
    getBootOverview,
    listBoots,
    getBootDetail,
    compareBoots,
    getSlowdownRanking,
    listStartupItems,
    toggleStartupItem,
    listChangeHistory,
    getAclStatus,
    grantAcl,
    restoreAcl,
    getMcpConfig,
    exportHistoryJson,
    exportHistoryToFile,
    exportLogsToFile,
    revealExportedFile,
    planHistoryImport,
    applyHistoryImport,
    getBackgroundSettings,
    setStartupTaskEnabled,
    setPostBootNotifyEnabled,
    setHibernateNotifyEnabled,
    setPreferredLanguage,
    sendTestBootNotification,
    repairWindowsIdentity,
    setAlwaysRunAsAdmin,
    relaunchAsAdmin,
    openWindowsSettings,
    getLaunchTarget,
    getSystemAppearance,
    getUpdateSettings,
    setAutoCheckUpdates,
    setIncludePrereleases,
    skipUpdateVersion,
    checkForUpdates,
    applyUpdate,
    openExternalUrl,
  };
}
