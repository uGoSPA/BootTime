import { describe, expect, it, vi } from 'vitest';
import { handleAppContextMenu, shouldAllowContextMenu } from '../utils/contextMenu';

describe('desktop context menu suppression (#12)', () => {
  it('suppresses right-click on regular UI elements and non-text inputs', () => {
    const blockedTargets: Array<EventTarget | null> = [
      null,
      { tagName: 'DIV' } as unknown as EventTarget,
      { tagName: 'BUTTON' } as unknown as EventTarget,
      { tagName: 'SVG' } as unknown as EventTarget,
      { tagName: 'TD' } as unknown as EventTarget,
      { tagName: 'INPUT', type: 'checkbox' } as unknown as EventTarget,
      { tagName: 'INPUT', type: 'button' } as unknown as EventTarget,
      { tagName: 'INPUT', type: 'range' } as unknown as EventTarget,
    ];

    for (const target of blockedTargets) {
      expect(shouldAllowContextMenu(target)).toBe(false);
      const preventDefault = vi.fn();
      handleAppContextMenu({ target, preventDefault });
      expect(preventDefault).toHaveBeenCalledTimes(1);
    }
  });

  it('preserves native edit menu inside text inputs, textareas, and contenteditable nodes', () => {
    const allowedTargets: EventTarget[] = [
      { tagName: 'INPUT', type: 'text' } as unknown as EventTarget,
      { tagName: 'INPUT', type: 'search' } as unknown as EventTarget,
      { tagName: 'INPUT' } as unknown as EventTarget,
      { tagName: 'TEXTAREA' } as unknown as EventTarget,
      { tagName: 'DIV', isContentEditable: true } as unknown as EventTarget,
      {
        tagName: 'SPAN',
        closest: (selector: string) =>
          selector.includes('[contenteditable="true"]') ? {} : null,
      } as unknown as EventTarget,
    ];

    for (const target of allowedTargets) {
      expect(shouldAllowContextMenu(target)).toBe(true);
      const preventDefault = vi.fn();
      handleAppContextMenu({ target, preventDefault });
      expect(preventDefault).not.toHaveBeenCalled();
    }
  });
});
