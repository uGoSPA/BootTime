import { describe, expect, it } from 'vitest';
import { createMockClient } from '../api/mockClient';

const EXPECTED_MCP_TOOLS = [
  'get_boot_overview',
  'list_boots',
  'get_boot_detail',
  'compare_boots',
  'get_slowdown_ranking',
  'list_startup_items',
  'list_change_history',
];

describe('mockClient (all 13 IPC methods)', () => {
  it('returns boot overview with expected snake_case DTO fields', async () => {
    const client = createMockClient();
    const overview = await client.getBootOverview();

    expect(overview.current_boot).not.toBeNull();
    expect(overview.firmware_ms).toBeTypeOf('number');
    expect(overview.pending_current_boot).toBe(true);
    expect(overview.acl.state).toBe('not_granted');
    expect(overview.stats.boot_count).toBe(12);
    expect(overview.stats.baseline_count).toBe(2);
    expect(overview.latest_boot).not.toBeNull();
    expect(overview.db_path).toContain('boottime.db');
  });

  it('lists boots respecting limit and descending chronological order', async () => {
    const client = createMockClient();
    const all = await client.listBoots();
    expect(all).toHaveLength(12);
    expect(new Date(all[0].boot_start_utc).getTime()).toBeGreaterThan(
      new Date(all[all.length - 1].boot_start_utc).getTime(),
    );

    const top3 = await client.listBoots({ limit: 3 });
    expect(top3).toHaveLength(3);
    expect(top3[0].boot_id).toBe(all[0].boot_id);
  });

  it('returns boot detail with precomputed phases, slowdowns split, and Shell-Core attribution', async () => {
    const client = createMockClient();
    const detail = await client.getBootDetail();
    expect(detail.boot).toBeDefined();
    expect(detail.phases.length).toBeGreaterThan(0);
    expect(detail.phases.some((p) => p.phase === 'firmware_ms' && p.is_firmware)).toBe(true);
    expect(detail.phases.some((p) => p.phase === 'main_path_ms' && p.is_summary)).toBe(true);
    expect(detail.phases[detail.phases.length - 1]?.phase).toBe('total_ms');
    expect(detail.slowdowns.some((s) => s.placement === 'before_desktop')).toBe(true);
    expect(detail.slowdowns.some((s) => s.placement === 'unknown')).toBe(true);
    expect(detail.attribution?.post_desktop.state).toBe('ok');
    expect(detail.attribution?.post_desktop.commands.length).toBeGreaterThan(0);

    // Older boot falls outside rolling Shell-Core window
    const boots = await client.listBoots();
    const oldest = await client.getBootDetail({ bootId: boots[boots.length - 1].boot_id });
    expect(oldest.attribution?.post_desktop.state).toBe('out_of_range');
  });

  it('computes accurate baseline comparison deltas showing post-boot drop after disabling OneDrive', async () => {
    const client = createMockClient();
    const cmp = await client.compareBoots({ baselineId: 'baseline-onedrive-001' });

    expect(cmp.before_boot_count).toBe(4);
    expect(cmp.after_boot_count).toBe(8);
    const postBoot = cmp.phase_deltas.find((d) => d.phase === 'post_boot_ms');
    expect(postBoot).toBeDefined();
    expect(postBoot!.delta_ms).toBeLessThan(-5000);
    expect(postBoot!.delta_pct).toBeLessThan(0);

    expect(cmp.startup_diff?.disabled.map((i) => i.id)).toContain('hkcu-run:onedrive');

    // Window clamping limits boots per side
    const windowed = await client.compareBoots({ baselineId: 'baseline-onedrive-001', window: 2 });
    expect(windowed.before_boot_count).toBe(2);
    expect(windowed.after_boot_count).toBe(2);
  });

  it('compares two individual boots directly', async () => {
    const client = createMockClient();
    const boots = await client.listBoots();
    const cmp = await client.compareBoots({
      beforeBootId: boots[boots.length - 1].boot_id,
      afterBootId: boots[0].boot_id,
    });
    expect(cmp.before_boot_count).toBe(1);
    expect(cmp.after_boot_count).toBe(1);
    expect(cmp.phase_deltas.find((d) => d.phase === 'total_ms')?.delta_ms).toBeLessThan(0);
  });

  it('ranks recurring slowdowns and links matching startup items', async () => {
    const client = createMockClient();
    const ranking = await client.getSlowdownRanking({ limitBoots: 12, top: 10 });
    expect(ranking.length).toBeGreaterThan(0);
    expect(ranking[0].avg_degradation_ms).toBeGreaterThanOrEqual(ranking[1].avg_degradation_ms);
    const discord = ranking.find((r) => r.display_name.includes('Discord'));
    expect(discord?.linked_startup_item_id).toBe('hkcu-run:discord');
  });

  it('separates default 5-source startup items from advanced autoruns', async () => {
    const client = createMockClient();
    const defaultInv = await client.listStartupItems({ includeAdvanced: false });
    expect(defaultInv.include_advanced).toBe(false);
    expect(defaultInv.sources).toHaveLength(5);
    expect(defaultInv.items.every((i) => i.tier === 'default')).toBe(true);

    const advInv = await client.listStartupItems({ includeAdvanced: true });
    expect(advInv.include_advanced).toBe(true);
    expect(advInv.sources.length).toBeGreaterThan(5);
    expect(advInv.items.some((i) => i.tier === 'advanced')).toBe(true);
  });

  it('toggles startup items, creates a ChangeBaseline, and rejects protected entries', async () => {
    const client = createMockClient();
    const beforeHistory = await client.listChangeHistory();
    const result = await client.toggleStartupItem({
      itemId: 'hkcu-run:discord',
      enabled: false,
      note: 'Testing toggle',
    });

    expect(result.outcome.previous_state).toBe('enabled');
    expect(result.outcome.new_state).toBe('disabled');
    expect(result.outcome.verified).toBe(true);
    expect(result.baseline.startup_item_id).toBe('hkcu-run:discord');
    expect(result.baseline.note).toBe('Testing toggle');

    const afterHistory = await client.listChangeHistory();
    expect(afterHistory.length).toBe(beforeHistory.length + 1);
    expect(afterHistory[0].id).toBe(result.baseline.id);

    const inv = await client.listStartupItems();
    expect(inv.items.find((i) => i.id === 'hkcu-run:discord')?.state).toBe('disabled');

    await expect(
      client.toggleStartupItem({ itemId: 'hklm-run:security-health', enabled: false }),
    ).rejects.toThrow(/system_protected/);
    await expect(
      client.toggleStartupItem({ itemId: 'hklm-policy:corp-vpn', enabled: false }),
    ).rejects.toThrow(/policy_managed/);
    await expect(
      client.toggleStartupItem({ itemId: 'hkcu-runonce:installer-cleanup', enabled: false }),
    ).rejects.toThrow(/read_only/);
  });

  it('handles ACL status, grant, and restore', async () => {
    const client = createMockClient();
    expect((await client.getAclStatus()).state).toBe('not_granted');

    const granted = await client.grantAcl();
    expect(granted.state).toBe('granted');
    expect(granted.backup_exists).toBe(true);

    const restored = await client.restoreAcl();
    expect(restored.state).toBe('not_granted');
    expect(restored.backup_exists).toBe(false);
  });

  it('returns MCP config with exact 7 read-only tools and valid JSON', async () => {
    const client = createMockClient();
    const mcp = await client.getMcpConfig();
    expect(mcp.tools).toEqual(EXPECTED_MCP_TOOLS);
    const parsed = JSON.parse(mcp.json_config) as {
      mcpServers: { boottime: { command: string; args: string[] } };
    };
    expect(parsed.mcpServers.boottime.args).toEqual(['--mcp']);
    expect(mcp.ai_prompt).toContain('get_boot_overview');
  });

  it('exports valid HistoryArchive v1 JSON dump', async () => {
    const client = createMockClient();
    const raw = await client.exportHistoryJson();
    const parsed = JSON.parse(raw) as {
      format_version: number;
      boots: Array<{ boot_id: string }>;
      slowdowns_by_boot: Record<string, unknown[]>;
      attributions_by_boot: Record<string, unknown>;
      baselines: unknown[];
      startup_snapshots: unknown[];
      latest_startup_snapshot: unknown;
      stats: { boot_count: number; snapshot_count: number };
    };
    expect(parsed.format_version).toBe(1);
    expect(parsed.stats.boot_count).toBe(12);
    expect(parsed.boots).toHaveLength(12);
    expect(Object.keys(parsed.slowdowns_by_boot).length).toBeGreaterThan(0);
    expect(Object.keys(parsed.attributions_by_boot).length).toBeGreaterThan(0);
    expect(parsed.baselines.length).toBeGreaterThanOrEqual(2);
    expect(parsed.startup_snapshots).toHaveLength(parsed.stats.snapshot_count);
    expect(parsed.latest_startup_snapshot).not.toBeNull();
  });

  it('supports update check, skip/restore, auto-check toggle, and simulated apply', async () => {
    const client = createMockClient();
    const initial = await client.getUpdateSettings();
    expect(initial.auto_check_updates).toBe(true);
    expect(initial.include_prereleases).toBe(false);
    expect(initial.edition).toBe('full_installed');

    const check = await client.checkForUpdates();
    expect(check.update_available).toBe(true);
    expect(check.should_notify).toBe(true);
    expect(check.latest).not.toBeNull();
    expect(check.latest!.prerelease).toBe(false);

    const skipped = await client.skipUpdateVersion(check.latest!.version);
    expect(skipped.skipped_version).toBe(check.latest!.version);
    const checkSkipped = await client.checkForUpdates();
    expect(checkSkipped.is_skipped).toBe(true);
    expect(checkSkipped.should_notify).toBe(false);

    const restored = await client.skipUpdateVersion(null);
    expect(restored.skipped_version).toBeNull();

    const betaOn = await client.setIncludePrereleases(true);
    expect(betaOn.include_prereleases).toBe(true);
    const betaCheck = await client.checkForUpdates();
    expect(betaCheck.latest?.version).toBe('4.1.0-beta1');
    expect(betaCheck.latest?.prerelease).toBe(true);

    const betaOff = await client.setIncludePrereleases(false);
    expect(betaOff.include_prereleases).toBe(false);
    const stableCheck = await client.checkForUpdates();
    expect(stableCheck.latest?.version).toBe('4.0.0');
    expect(stableCheck.latest?.prerelease).toBe(false);

    const toggled = await client.setAutoCheckUpdates(false);
    expect(toggled.auto_check_updates).toBe(false);

    const outcome = await client.applyUpdate(check.latest!);
    expect(outcome.applied_version).toBe(check.latest!.version);
    expect(outcome.asset_name).toContain('-setup.exe');
  });

  it('emits ordered progress events ending at completed when applying an update', async () => {
    const client = createMockClient();
    const check = await client.checkForUpdates();
    const events: Array<{ stage: string; percent: number | null }> = [];
    await client.applyUpdate(check.latest!, (p) => {
      events.push({ stage: p.stage, percent: p.percent });
    });
    expect(events.length).toBeGreaterThanOrEqual(5);
    expect(events[0].stage).toBe('preparing');
    expect(events[events.length - 1]).toEqual({ stage: 'completed', percent: 100 });
    expect(events.some((e) => e.stage === 'downloading_asset')).toBe(true);
    expect(events.some((e) => e.stage === 'verifying_checksum')).toBe(true);
    expect(events.some((e) => e.stage === 'launching')).toBe(true);
  });

  it('returns Windows 11 system appearance metadata in demo mode', async () => {
    const client = createMockClient();
    const appearance = await client.getSystemAppearance();
    expect(appearance.supports_system_accent).toBe(true);
    expect(appearance.windows_build).toBeGreaterThanOrEqual(22000);
    expect(appearance.accent_hex).toMatch(/^#[0-9a-f]{6}$/i);
  });

  it('toggles always_run_as_admin and simulates relaunchAsAdmin in demo mode', async () => {
    const client = createMockClient();
    const initial = await client.getBackgroundSettings();
    expect(initial.is_elevated).toBe(false);
    expect(initial.always_run_as_admin).toBe(false);

    const enabled = await client.setAlwaysRunAsAdmin(true);
    expect(enabled.always_run_as_admin).toBe(true);

    const relaunched = await client.relaunchAsAdmin();
    expect(relaunched.status).toBe('simulated');
    if (relaunched.status === 'simulated') {
      expect(relaunched.settings.is_elevated).toBe(true);
      expect(relaunched.settings.always_run_as_admin).toBe(true);
    }
    const afterRelaunch = await client.getBackgroundSettings();
    expect(afterRelaunch.is_elevated).toBe(true);
    expect(afterRelaunch.always_run_as_admin).toBe(true);

    const secondRelaunch = await client.relaunchAsAdmin();
    expect(secondRelaunch).toEqual({ status: 'already_elevated' });
  });

  it('returns cached dashboard immediately, supports emptyCache, and emits live refresh progress', async () => {
    const cachedClient = createMockClient();
    const cached = await cachedClient.getCachedDashboard();
    expect(cached.from_cache).toBe(true);
    expect(cached.has_cached_data).toBe(true);
    expect(cached.boots.length).toBeGreaterThan(0);
    expect(cached.inventory?.include_advanced).toBe(true);

    const freshClient = createMockClient({ emptyCache: true });
    const empty = await freshClient.getCachedDashboard();
    expect(empty.from_cache).toBe(true);
    expect(empty.has_cached_data).toBe(false);
    expect(empty.boots).toHaveLength(0);
    expect(empty.inventory).toBeNull();

    const stages: string[] = [];
    const live = await cachedClient.refreshLiveDashboard((p) => stages.push(p.stage));
    expect(live.from_cache).toBe(false);
    expect(live.has_cached_data).toBe(true);
    expect(live.inventory?.include_advanced).toBe(true);
    expect(stages).toEqual([
      'opening_db',
      'checking_access',
      'reading_telemetry',
      'scanning_startup',
      'correlating',
      'ready',
    ]);
  });

  it('exports history to a timestamped file metadata record via exportHistoryToFile', async () => {
    const client = createMockClient();
    const res = await client.exportHistoryToFile();
    expect(res.file_name).toMatch(/^boottime-history-\d{8}-\d{6}\.json$/);
    expect(res.path).toContain(res.file_name);
    expect(res.bytes).toBeGreaterThan(0);
    expect(res.boot_count).toBeGreaterThan(0);
    await expect(client.revealExportedFile(res.path)).resolves.toEqual({ simulated: true });
    await expect(client.openWindowsSettings('ms-settings:startupapps')).resolves.toEqual({
      simulated: true,
    });
    await expect(client.openExternalUrl('https://github.com/uGoSPA/BootTime')).resolves.toEqual({
      simulated: true,
    });
  });

  it('exports diagnostic logs to a timestamped file metadata record via exportLogsToFile', async () => {
    const client = createMockClient();
    const res = await client.exportLogsToFile();
    expect(res.file_name).toMatch(/^boottime-logs-\d{8}-\d{6}\.log$/);
    expect(res.path).toContain(res.file_name);
    expect(res.bytes).toBeGreaterThan(0);
    expect(res.line_count).toBeGreaterThan(0);
    await expect(client.revealExportedFile(res.path)).resolves.toEqual({ simulated: true });
  });

  it('toggles hibernate resume notification in lockstep with parent startup task', async () => {
    const client = createMockClient();
    const initial = await client.getBackgroundSettings();
    expect(initial.hibernate_notify_enabled).toBe(false);
    expect(initial.hibernate_task_registration).toBe('not_registered');
    expect(initial.effective_hibernate_notify).toBe(false);

    const enabled = await client.setHibernateNotifyEnabled(true);
    expect(enabled.hibernate_notify_enabled).toBe(true);
    expect(enabled.hibernate_task_registration).toBe('enabled');
    expect(enabled.hibernate_task_command).toContain('--post-resume');
    expect(enabled.effective_hibernate_notify).toBe(true);

    // Turning off parent pauses/removes the scheduled task while keeping preference true
    const paused = await client.setStartupTaskEnabled(false);
    expect(paused.hibernate_notify_enabled).toBe(true);
    expect(paused.hibernate_task_registration).toBe('not_registered');
    expect(paused.effective_hibernate_notify).toBe(false);

    // Re-enabling parent restores the scheduled task
    const restored = await client.setStartupTaskEnabled(true);
    expect(restored.hibernate_task_registration).toBe('enabled');
    expect(restored.effective_hibernate_notify).toBe(true);

    const disabled = await client.setHibernateNotifyEnabled(false);
    expect(disabled.hibernate_notify_enabled).toBe(false);
    expect(disabled.hibernate_task_registration).toBe('not_registered');
    expect(disabled.effective_hibernate_notify).toBe(false);
  });

  it('plans and applies History Archive imports with conflict detection, keep_local, and overwrite_with_imported', async () => {
    const client = createMockClient();
    const exportedRaw = await client.exportHistoryJson();

    // 1. Re-importing identical archive reports 0 new and 0 conflicts
    const identicalPlan = await client.planHistoryImport(exportedRaw);
    expect(identicalPlan.archive_format_version).toBe(1);
    expect(identicalPlan.new_boots).toBe(0);
    expect(identicalPlan.conflicting_boot_ids).toHaveLength(0);
    expect(identicalPlan.identical_boots).toBeGreaterThan(0);

    // 2. Construct an archive with 1 new boot + 1 modified conflicting boot
    const parsed = JSON.parse(exportedRaw);
    const targetBootId: string = parsed.boots[0].boot_id;
    const originalTotalMs: number = parsed.boots[0].phases.total_ms;
    const incomingTotalMs = originalTotalMs + 4321;
    parsed.boots[0].phases.total_ms = incomingTotalMs;

    const extraBoot = {
      ...parsed.boots[0],
      boot_id: 'boot-imported-extra-99',
      boot_start_utc: '2026-12-28T08:00:00.000Z',
      recorded_at_utc: '2026-12-28T08:01:00.000Z',
      phases: { ...parsed.boots[0].phases, total_ms: 19500 },
    };
    parsed.boots.push(extraBoot);
    const modifiedRaw = JSON.stringify(parsed);

    const conflictPlan = await client.planHistoryImport(modifiedRaw);
    expect(conflictPlan.new_boots).toBe(1);
    expect(conflictPlan.conflicting_boot_ids).toEqual([targetBootId]);

    // 3. keep_local inserts the new boot and preserves the local conflicting boot
    const keepReport = await client.applyHistoryImport(modifiedRaw, 'keep_local');
    expect(keepReport.policy).toBe('keep_local');
    expect(keepReport.boots_inserted).toBe(1);
    expect(keepReport.boots_overwritten).toBe(0);
    const afterKeepDetail = await client.getBootDetail({ bootId: targetBootId });
    expect(afterKeepDetail.boot.phases.total_ms).toBe(originalTotalMs);
    const importedExtra = await client.getBootDetail({ bootId: 'boot-imported-extra-99' });
    expect(importedExtra.boot.phases.total_ms).toBe(19500);

    // 4. overwrite_with_imported updates the conflicting boot
    const overwriteReport = await client.applyHistoryImport(modifiedRaw, 'overwrite_with_imported');
    expect(overwriteReport.policy).toBe('overwrite_with_imported');
    expect(overwriteReport.boots_overwritten).toBe(1);
    const afterOverwriteDetail = await client.getBootDetail({ bootId: targetBootId });
    expect(afterOverwriteDetail.boot.phases.total_ms).toBe(incomingTotalMs);

    // 5. Invalid JSON and unsupported archive versions fail closed
    await expect(client.planHistoryImport('{bad json')).rejects.toThrow(/invalid JSON/i);
    await expect(
      client.planHistoryImport(JSON.stringify({ format_version: 99, boots: [] })),
    ).rejects.toThrow(/unsupported archive format_version/i);
  });
});
