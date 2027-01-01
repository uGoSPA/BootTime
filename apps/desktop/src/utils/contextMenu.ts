const EDITABLE_INPUT_TYPES = new Set([
  '',
  'text',
  'search',
  'email',
  'url',
  'tel',
  'password',
  'number',
]);

interface ContextMenuTargetLike {
  tagName?: string;
  type?: string;
  isContentEditable?: boolean;
  closest?: (selector: string) => unknown;
}

/**
 * Returns true only when the right-click target is an editable text control
 * where native Cut/Copy/Paste remains helpful. Everywhere else in the desktop
 * UI suppresses the default browser/WebView2 context menu.
 */
export function shouldAllowContextMenu(target: EventTarget | null): boolean {
  if (!target || typeof target !== 'object') return false;
  const el = target as ContextMenuTargetLike;
  const tag = el.tagName?.toUpperCase();

  if (tag === 'TEXTAREA') return true;
  if (tag === 'INPUT') {
    const inputType = (el.type ?? 'text').toLowerCase();
    return EDITABLE_INPUT_TYPES.has(inputType);
  }
  if (el.isContentEditable) return true;
  if (typeof el.closest === 'function') {
    return Boolean(el.closest('textarea, [contenteditable="true"]'));
  }
  return false;
}

export function handleAppContextMenu(event: {
  target: EventTarget | null;
  preventDefault: () => void;
}): void {
  if (!shouldAllowContextMenu(event.target)) {
    event.preventDefault();
  }
}
