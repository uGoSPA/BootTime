import { describe, expect, it } from 'vitest';
import {
  canGoBack,
  canGoForward,
  classifyKeyboardShortcut,
  classifyMouseNavButton,
  createNavHistory,
  goBackNavHistory,
  goForwardNavHistory,
  isEditableEventTarget,
  pushNavHistory,
} from '../utils/navigation';

describe('navigation history stack (#5)', () => {
  it('pushes entries, deduplicates identical frames, and walks back/forward', () => {
    let history = createNavHistory({ page: 'overview' });
    expect(canGoBack(history)).toBe(false);
    expect(canGoForward(history)).toBe(false);

    // Duplicate page push is a no-op
    history = pushNavHistory(history, { page: 'overview' });
    expect(history.entries).toHaveLength(1);

    // Navigate overview -> waterfall(single, boot-1) -> startup(item-clip)
    history = pushNavHistory(history, {
      page: 'waterfall',
      waterfallMode: 'single',
      selectedBootId: 'boot-1',
    });
    history = pushNavHistory(history, {
      page: 'startup',
      highlightedItemId: 'task:cliprenew',
    });
    expect(history.entries).toHaveLength(3);
    expect(history.index).toBe(2);
    expect(canGoBack(history)).toBe(true);
    expect(canGoForward(history)).toBe(false);

    // Clicking Startup tab while already on startup does not duplicate stack
    history = pushNavHistory(history, { page: 'startup' });
    expect(history.entries).toHaveLength(3);

    // Back twice -> waterfall -> overview
    const back1 = goBackNavHistory(history)!;
    expect(back1.entry).toEqual({
      page: 'waterfall',
      waterfallMode: 'single',
      selectedBootId: 'boot-1',
    });
    const back2 = goBackNavHistory(back1.state)!;
    expect(back2.entry).toEqual({ page: 'overview' });
    expect(goBackNavHistory(back2.state)).toBeNull();

    // Forward once -> waterfall
    const fwd1 = goForwardNavHistory(back2.state)!;
    expect(fwd1.entry.page).toBe('waterfall');
    expect(canGoForward(fwd1.state)).toBe(true);

    // Pushing a new branch truncates old forward entries
    const branched = pushNavHistory(fwd1.state, { page: 'settings' });
    expect(branched.entries.map((e) => e.page)).toEqual(['overview', 'waterfall', 'settings']);
    expect(canGoForward(branched)).toBe(false);
  });

  it('caps history length cleanly', () => {
    let history = createNavHistory({ page: 'overview' });
    const pages = ['waterfall', 'startup', 'settings', 'about', 'overview'] as const;
    for (let i = 0; i < 12; i++) {
      history = pushNavHistory(history, { page: pages[i % pages.length] }, 5);
    }
    expect(history.entries).toHaveLength(5);
    expect(history.index).toBe(4);
  });
});

describe('keyboard & mouse shortcut classification (#5)', () => {
  const idle = { modalOpen: false, modalApplying: false, isEditableTarget: false };

  it('classifies Ctrl+1..5 page navigation', () => {
    expect(
      classifyKeyboardShortcut(
        { key: '1', ctrlKey: true, altKey: false, metaKey: false, shiftKey: false },
        idle,
      ),
    ).toEqual({ kind: 'navigate_page', page: 'overview' });
    expect(
      classifyKeyboardShortcut(
        { key: '5', ctrlKey: true, altKey: false, metaKey: false, shiftKey: false },
        idle,
      ),
    ).toEqual({ kind: 'navigate_page', page: 'about' });
    expect(
      classifyKeyboardShortcut(
        { key: '3', ctrlKey: true, altKey: false, metaKey: false, shiftKey: false },
        { ...idle, isEditableTarget: true },
      ),
    ).toBeNull();
  });

  it('classifies Ctrl+W window close (blocked while update is applying)', () => {
    expect(
      classifyKeyboardShortcut(
        { key: 'w', ctrlKey: true, altKey: false, metaKey: false, shiftKey: false },
        idle,
      ),
    ).toEqual({ kind: 'close_window' });
    expect(
      classifyKeyboardShortcut(
        { key: 'W', ctrlKey: true, altKey: false, metaKey: false, shiftKey: false },
        { ...idle, isEditableTarget: true },
      ),
    ).toEqual({ kind: 'close_window' });
    expect(
      classifyKeyboardShortcut(
        { key: 'w', ctrlKey: true, altKey: false, metaKey: false, shiftKey: false },
        { modalOpen: true, modalApplying: true, isEditableTarget: false },
      ),
    ).toEqual({ kind: 'ignore' });
  });

  it('classifies Esc with modal / editable / window-minimize precedence', () => {
    const esc = { key: 'Escape', ctrlKey: false, altKey: false, metaKey: false, shiftKey: false };
    expect(classifyKeyboardShortcut(esc, idle)).toEqual({ kind: 'minimize_window' });
    expect(classifyKeyboardShortcut(esc, { ...idle, isEditableTarget: true })).toEqual({
      kind: 'blur_editable',
    });
    expect(classifyKeyboardShortcut(esc, { ...idle, modalOpen: true })).toEqual({
      kind: 'close_modal',
    });
    expect(
      classifyKeyboardShortcut(esc, { modalOpen: true, modalApplying: true, isEditableTarget: false }),
    ).toEqual({ kind: 'ignore' });
  });

  it('classifies Alt+ArrowLeft/Right and mouse side buttons 3/4', () => {
    expect(
      classifyKeyboardShortcut(
        { key: 'ArrowLeft', ctrlKey: false, altKey: true, metaKey: false, shiftKey: false },
        idle,
      ),
    ).toEqual({ kind: 'nav_back' });
    expect(
      classifyKeyboardShortcut(
        { key: 'ArrowRight', ctrlKey: false, altKey: true, metaKey: false, shiftKey: false },
        idle,
      ),
    ).toEqual({ kind: 'nav_forward' });
    expect(classifyMouseNavButton(3)).toBe('nav_back');
    expect(classifyMouseNavButton(4)).toBe('nav_forward');
    expect(classifyMouseNavButton(0)).toBeNull();
    expect(classifyMouseNavButton(2)).toBeNull();
  });

  it('detects editable targets safely', () => {
    expect(isEditableEventTarget({ tagName: 'INPUT' } as unknown as EventTarget)).toBe(true);
    expect(isEditableEventTarget({ tagName: 'TEXTAREA' } as unknown as EventTarget)).toBe(true);
    expect(isEditableEventTarget({ tagName: 'SELECT' } as unknown as EventTarget)).toBe(true);
    expect(
      isEditableEventTarget({ tagName: 'DIV', isContentEditable: true } as unknown as EventTarget),
    ).toBe(true);
    expect(isEditableEventTarget({ tagName: 'BUTTON' } as unknown as EventTarget)).toBe(false);
    expect(isEditableEventTarget(null)).toBe(false);
  });
});
