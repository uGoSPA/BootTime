import type { NavPage } from '../components/Layout';
import type { CompareSubMode, WaterfallMode } from '../pages/WaterfallComparePage';

export interface NavEntry {
  page: NavPage;
  waterfallMode?: WaterfallMode;
  selectedBootId?: string;
  compareSubMode?: CompareSubMode;
  selectedBaselineId?: string;
  highlightedItemId?: string | null;
}

export interface NavHistoryState {
  entries: NavEntry[];
  index: number;
}

export const NAV_PAGE_ORDER: readonly NavPage[] = [
  'overview',
  'waterfall',
  'startup',
  'settings',
  'about',
];

const DEFAULT_MAX_HISTORY = 50;

export function createNavHistory(initial: NavEntry = { page: 'overview' }): NavHistoryState {
  return {
    entries: [initial],
    index: 0,
  };
}

export function navEntriesEqual(current: NavEntry, next: NavEntry): boolean {
  if (current.page !== next.page) return false;
  if (current.page === 'waterfall') {
    const curMode = current.waterfallMode ?? 'single';
    const nextMode = next.waterfallMode ?? curMode;
    if (curMode !== nextMode) return false;
    if (nextMode === 'single') {
      return (
        next.selectedBootId === undefined ||
        (current.selectedBootId ?? '') === next.selectedBootId
      );
    }
    const curSub = current.compareSubMode ?? 'baseline';
    const nextSub = next.compareSubMode ?? curSub;
    if (curSub !== nextSub) return false;
    if (nextSub === 'baseline') {
      return (
        next.selectedBaselineId === undefined ||
        (current.selectedBaselineId ?? '') === next.selectedBaselineId
      );
    }
    return true;
  }
  if (current.page === 'startup') {
    if (next.highlightedItemId === undefined) return true;
    return (current.highlightedItemId ?? null) === (next.highlightedItemId ?? null);
  }
  return true;
}

export function pushNavHistory(
  state: NavHistoryState,
  next: NavEntry,
  maxEntries: number = DEFAULT_MAX_HISTORY,
): NavHistoryState {
  const current = state.entries[state.index];
  if (current && navEntriesEqual(current, next)) {
    return state;
  }
  const truncated = state.entries.slice(0, state.index + 1);
  truncated.push(next);
  const capped =
    truncated.length > maxEntries
      ? truncated.slice(truncated.length - maxEntries)
      : truncated;
  return {
    entries: capped,
    index: capped.length - 1,
  };
}

export function canGoBack(state: NavHistoryState): boolean {
  return state.index > 0;
}

export function canGoForward(state: NavHistoryState): boolean {
  return state.index < state.entries.length - 1;
}

export function goBackNavHistory(
  state: NavHistoryState,
): { state: NavHistoryState; entry: NavEntry } | null {
  if (!canGoBack(state)) return null;
  const nextIndex = state.index - 1;
  return {
    state: { entries: state.entries, index: nextIndex },
    entry: state.entries[nextIndex],
  };
}

export function goForwardNavHistory(
  state: NavHistoryState,
): { state: NavHistoryState; entry: NavEntry } | null {
  if (!canGoForward(state)) return null;
  const nextIndex = state.index + 1;
  return {
    state: { entries: state.entries, index: nextIndex },
    entry: state.entries[nextIndex],
  };
}

export interface KeyboardEventLike {
  key: string;
  ctrlKey: boolean;
  altKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
}

export interface ShortcutContext {
  modalOpen: boolean;
  modalApplying: boolean;
  isEditableTarget: boolean;
}

export type AppShortcutAction =
  | { kind: 'navigate_page'; page: NavPage }
  | { kind: 'close_window' }
  | { kind: 'minimize_window' }
  | { kind: 'close_modal' }
  | { kind: 'blur_editable' }
  | { kind: 'nav_back' }
  | { kind: 'nav_forward' }
  | { kind: 'ignore' };

export function isEditableEventTarget(target: EventTarget | null): boolean {
  if (!target || typeof target !== 'object') return false;
  const el = target as { tagName?: string; isContentEditable?: boolean };
  const tag = el.tagName?.toUpperCase();
  return (
    tag === 'INPUT' ||
    tag === 'TEXTAREA' ||
    tag === 'SELECT' ||
    Boolean(el.isContentEditable)
  );
}

/**
 * Maps global window keyboard events to BootTime shortcut actions (#5).
 */
export function classifyKeyboardShortcut(
  event: KeyboardEventLike,
  ctx: ShortcutContext,
): AppShortcutAction | null {
  const noModifiers = !event.ctrlKey && !event.altKey && !event.metaKey && !event.shiftKey;

  if (event.key === 'Escape' && noModifiers) {
    if (ctx.modalOpen) {
      return ctx.modalApplying ? { kind: 'ignore' } : { kind: 'close_modal' };
    }
    if (ctx.isEditableTarget) {
      return { kind: 'blur_editable' };
    }
    return { kind: 'minimize_window' };
  }

  if (event.ctrlKey && !event.altKey && !event.metaKey && !event.shiftKey) {
    if (event.key.toLowerCase() === 'w') {
      return ctx.modalApplying ? { kind: 'ignore' } : { kind: 'close_window' };
    }
    if (!ctx.isEditableTarget && !ctx.modalOpen) {
      const idx = Number(event.key) - 1;
      if (Number.isInteger(idx) && idx >= 0 && idx < NAV_PAGE_ORDER.length) {
        return { kind: 'navigate_page', page: NAV_PAGE_ORDER[idx] };
      }
    }
  }

  if (event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey) {
    if (!ctx.isEditableTarget && !ctx.modalOpen) {
      if (event.key === 'ArrowLeft') return { kind: 'nav_back' };
      if (event.key === 'ArrowRight') return { kind: 'nav_forward' };
    }
  }

  return null;
}

/**
 * Classifies Windows mouse back/forward side buttons (XBUTTON1 = 3, XBUTTON2 = 4).
 */
export function classifyMouseNavButton(button: number): 'nav_back' | 'nav_forward' | null {
  if (button === 3) return 'nav_back';
  if (button === 4) return 'nav_forward';
  return null;
}
