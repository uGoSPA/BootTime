import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { createMockClient } from '../api/mockClient';
import { HistoryImportModal } from '../components/HistoryImportModal';
import { DialogSurface } from '../components/ui/DialogSurface';
import { reconcileWaterfallSelections } from '../hooks/useWaterfallCompare';

describe('reconcileWaterfallSelections & DialogSurface primitive', () => {
  it('picks sensible defaults and preserves valid user selections across refreshes', async () => {
    const client = createMockClient();
    const [boots, baselines] = await Promise.all([
      client.listBoots(),
      client.listChangeHistory(),
    ]);

    const initial = reconcileWaterfallSelections(
      { selectedBootId: '', beforeBootId: '', afterBootId: '', selectedBaselineId: '' },
      boots,
      baselines,
    );
    expect(initial.selectedBootId).toBe(boots[0].boot_id);
    expect(initial.afterBootId).toBe(boots[0].boot_id);
    expect(initial.beforeBootId).toBe(boots[Math.min(boots.length - 1, 8)].boot_id);
    expect(initial.selectedBaselineId).toBe(baselines[0].id);

    // Preserves explicit user choices when still present
    const custom = reconcileWaterfallSelections(
      {
        selectedBootId: boots[2].boot_id,
        beforeBootId: boots[4].boot_id,
        afterBootId: boots[1].boot_id,
        selectedBaselineId: baselines[1].id,
      },
      boots,
      baselines,
    );
    expect(custom).toEqual({
      selectedBootId: boots[2].boot_id,
      beforeBootId: boots[4].boot_id,
      afterBootId: boots[1].boot_id,
      selectedBaselineId: baselines[1].id,
    });

    // Recovers cleanly when previously selected IDs vanish
    const recovered = reconcileWaterfallSelections(
      {
        selectedBootId: 'missing-boot',
        beforeBootId: 'missing-before',
        afterBootId: 'missing-after',
        selectedBaselineId: 'missing-baseline',
      },
      boots,
      baselines,
    );
    expect(recovered).toEqual(initial);
  });

  it('renders DialogSurface with Fluent motion classes and ARIA semantics when open, and nothing when closed', () => {
    const closedHtml = renderToStaticMarkup(
      <DialogSurface open={false} onClose={() => {}}>
        <span>Hidden body</span>
      </DialogSurface>,
    );
    expect(closedHtml).toBe('');

    const openHtml = renderToStaticMarkup(
      <DialogSurface open={true} onClose={() => {}} labelledBy="demo-dialog-title">
        <h2 id="demo-dialog-title">Conflict Resolution</h2>
      </DialogSurface>,
    );
    expect(openHtml).toContain('role="dialog"');
    expect(openHtml).toContain('aria-modal="true"');
    expect(openHtml).toContain('aria-labelledby="demo-dialog-title"');
    expect(openHtml).toContain('win-motion-backdrop');
    expect(openHtml).toContain('win-motion-dialog');
    expect(openHtml).toContain('Conflict Resolution');
  });

  it('renders HistoryImportModal conflict summary and both resolution actions in en-US and zh-CN', () => {
    const plan = {
      archive_format_version: 1,
      new_boots: 3,
      identical_boots: 2,
      conflicting_boot_ids: ['boot-2026-12-20', 'boot-2026-12-21'],
      new_baselines: 1,
      identical_baselines: 0,
      conflicting_baseline_ids: ['bl-1'],
      new_snapshots: 2,
      identical_snapshots: 1,
      conflicting_snapshots: [],
    };

    const enHtml = renderToStaticMarkup(
      <HistoryImportModal
        open={true}
        fileName="backup-2026.json"
        plan={plan}
        applying={false}
        lang="en-US"
        onChoosePolicy={() => {}}
        onCancel={() => {}}
      />,
    );
    expect(enHtml).toContain('Resolve History Import Conflicts');
    expect(enHtml).toContain('backup-2026.json');
    expect(enHtml).toContain('Keep Local Data');
    expect(enHtml).toContain('Overwrite Local');
    expect(enHtml).toContain('boot-2026-12-20');
    expect(enHtml).toContain('Archive v1');

    const zhHtml = renderToStaticMarkup(
      <HistoryImportModal
        open={true}
        fileName="backup-2026.json"
        plan={{ ...plan, archive_format_version: 0 }}
        applying={false}
        lang="zh-CN"
        onChoosePolicy={() => {}}
        onCancel={() => {}}
      />,
    );
    expect(zhHtml).toContain('处理历史数据导入冲突');
    expect(zhHtml).toContain('保留本地数据');
    expect(zhHtml).toContain('导入覆盖本地');
    expect(zhHtml).toContain('旧版 v0 存档');
  });
});
