import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { createMockClient } from '../api/mockClient';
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
});
