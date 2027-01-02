import { useCallback, useEffect, useRef, useState } from 'react';
import type { NavPage } from '../components/Layout';
import type { ToastMessage } from '../components/ui/Badges';
import { applyLocaleToDocument, detectInitialLang, persistLang, t, type Lang } from '../i18n';
import type { BootTimeClient, SystemAppearance } from '../types/boottime';
import { applyAccent, getInitialAccent, type AccentPreference } from '../utils/accent';
import { handleAppContextMenu } from '../utils/contextMenu';
import {
  classifyKeyboardShortcut,
  classifyMouseNavButton,
  createNavHistory,
  goBackNavHistory,
  goForwardNavHistory,
  isEditableEventTarget,
  pushNavHistory,
  type NavEntry,
  type NavHistoryState,
} from '../utils/navigation';
import { applyMotion, getInitialMotion, type MotionPreference } from '../utils/motion';
import { applyTheme, getInitialTheme, resolveDarkMode, type ThemePreference } from '../utils/theme';
import {
  applyScrollbars,
  applyTransparency,
  getInitialScrollbars,
  getInitialTransparency,
  resolveTransparencyEnabled,
  type VisualEffectPreference,
} from '../utils/visualEffects';
import { closeMainWindow, minimizeMainWindow } from '../utils/windowControl';

export type PushToastFn = (kind: ToastMessage['kind'], text: string) => void;

export interface AppShellBridge {
  onApplyWaterfallNav?: (entry: NavEntry) => void;
  updateModalOpen: boolean;
  applyingUpdate: boolean;
  onCloseUpdateModal?: () => void;
}

/**
 * Owns application shell concerns: navigation history, global keyboard/mouse shortcuts (#5),
 * context-menu suppression (#12), deep-link activation (`boottime://`), locale/theme/accent
 * synchronization, and toast notifications.
 */
export function useAppShell(
  client: BootTimeClient,
  bridgeRef: { readonly current: AppShellBridge },
) {
  const [activePage, setActivePage] = useState<NavPage>('overview');
  const [lang, setLang] = useState<Lang>(() => detectInitialLang());
  const [theme, setTheme] = useState<ThemePreference>(() => getInitialTheme());
  const [motion, setMotion] = useState<MotionPreference>(() => getInitialMotion());
  const [transparency, setTransparency] = useState<VisualEffectPreference>(() =>
    getInitialTransparency(),
  );
  const [scrollbars, setScrollbars] = useState<VisualEffectPreference>(() =>
    getInitialScrollbars(),
  );
  const [accent, setAccent] = useState<AccentPreference>(() => getInitialAccent());
  const [systemAppearance, setSystemAppearance] = useState<SystemAppearance | null>(null);
  const micaAppliedRef = useRef(false);

  const [highlightedItemId, setHighlightedItemId] = useState<string | null>(null);
  const [highlightNonce, setHighlightNonce] = useState(0);
  const highlightTimerRef = useRef<number | null>(null);

  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const toastIdRef = useRef(1);

  const navHistoryRef = useRef<NavHistoryState>(createNavHistory({ page: 'overview' }));

  const pushToast = useCallback<PushToastFn>((kind, text) => {
    const id = toastIdRef.current++;
    setToasts((prev) => [...prev, { id, kind, text }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((item) => item.id !== id));
    }, 4200);
  }, []);

  const dismissToast = useCallback((id: number) => {
    setToasts((prev) => prev.filter((item) => item.id !== id));
  }, []);

  const handleCopyText = useCallback(
    async (text: string) => {
      try {
        await navigator.clipboard.writeText(text);
        pushToast('success', t(lang, 'copied'));
      } catch {
        pushToast('error', t(lang, 'copyFailed'));
      }
    },
    [lang, pushToast],
  );

  const scheduleHighlightItem = useCallback((itemId: string | null) => {
    if (highlightTimerRef.current !== null) {
      window.clearTimeout(highlightTimerRef.current);
      highlightTimerRef.current = null;
    }
    setHighlightedItemId(itemId);
    if (itemId) {
      setHighlightNonce((n) => n + 1);
      highlightTimerRef.current = window.setTimeout(() => {
        setHighlightedItemId(null);
        highlightTimerRef.current = null;
      }, 6000);
    }
  }, []);

  useEffect(() => {
    return () => {
      if (highlightTimerRef.current !== null) {
        window.clearTimeout(highlightTimerRef.current);
      }
    };
  }, []);

  const applyNavEntry = useCallback(
    (entry: NavEntry) => {
      if (entry.page === 'waterfall') {
        bridgeRef.current.onApplyWaterfallNav?.(entry);
      }
      if (entry.page === 'startup') {
        if (entry.highlightedItemId) {
          scheduleHighlightItem(entry.highlightedItemId);
        } else if (entry.highlightedItemId === null) {
          scheduleHighlightItem(null);
        }
      }
      setActivePage(entry.page);
    },
    [scheduleHighlightItem],
  );

  const navigateTo = useCallback(
    (entry: NavEntry) => {
      navHistoryRef.current = pushNavHistory(navHistoryRef.current, entry);
      applyNavEntry(entry);
    },
    [applyNavEntry],
  );

  const handleNavigatePage = useCallback(
    (page: NavPage) => {
      navigateTo({ page });
    },
    [navigateTo],
  );

  const handleNavBack = useCallback(() => {
    const res = goBackNavHistory(navHistoryRef.current);
    if (!res) return;
    navHistoryRef.current = res.state;
    applyNavEntry(res.entry);
  }, [applyNavEntry]);

  const handleNavForward = useCallback(() => {
    const res = goForwardNavHistory(navHistoryRef.current);
    if (!res) return;
    navHistoryRef.current = res.state;
    applyNavEntry(res.entry);
  }, [applyNavEntry]);

  // Apply <html lang dir> metadata whenever locale changes
  useEffect(() => {
    applyLocaleToDocument(lang);
  }, [lang]);

  // Theme & accent application + OS preference listener
  useEffect(() => {
    applyTheme(theme);
    applyAccent(accent, resolveDarkMode(theme), systemAppearance);
    if (theme !== 'system' || typeof window === 'undefined' || !window.matchMedia) return;
    const media = window.matchMedia('(prefers-color-scheme: dark)');
    const handler = () => {
      applyTheme('system');
      applyAccent(accent, resolveDarkMode('system'), systemAppearance, false);
    };
    media.addEventListener?.('change', handler);
    return () => media.removeEventListener?.('change', handler);
  }, [theme, accent, systemAppearance]);

  // Interface animation preference + OS reduced-motion listener (#10)
  useEffect(() => {
    applyMotion(motion);
    if (motion !== 'system' || typeof window === 'undefined' || !window.matchMedia) return;
    const media = window.matchMedia('(prefers-reduced-motion: reduce)');
    const handler = () => applyMotion('system', false);
    media.addEventListener?.('change', handler);
    return () => media.removeEventListener?.('change', handler);
  }, [motion]);

  // Transparency effects (native Win11 22H2+ Mica + translucent layers) (#21)
  useEffect(() => {
    let cancelled = false;
    const isDark = resolveDarkMode(theme);
    const enabled = resolveTransparencyEnabled(transparency, systemAppearance);
    applyTransparency(transparency, systemAppearance, micaAppliedRef.current);
    if (client.setWindowVisualEffects) {
      void client
        .setWindowVisualEffects(enabled, isDark)
        .then((res) => {
          if (cancelled) return;
          micaAppliedRef.current = Boolean(res.mica_applied);
          applyTransparency(transparency, systemAppearance, micaAppliedRef.current, false);
        })
        .catch(() => {
          if (cancelled) return;
          micaAppliedRef.current = false;
          applyTransparency(transparency, systemAppearance, false, false);
        });
    }
    return () => {
      cancelled = true;
    };
  }, [client, theme, transparency, systemAppearance]);

  // Scrollbar visibility mode aligned with Windows Accessibility > Visual effects (#21)
  useEffect(() => {
    const always = applyScrollbars(scrollbars, systemAppearance);
    if (always || typeof window === 'undefined' || typeof document === 'undefined') {
      document.documentElement?.removeAttribute('data-scrolling');
      return;
    }
    let timer: number | null = null;
    const onScroll = () => {
      document.documentElement.setAttribute('data-scrolling', 'true');
      if (timer !== null) window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        document.documentElement.removeAttribute('data-scrolling');
        timer = null;
      }, 750);
    };
    window.addEventListener('scroll', onScroll, { capture: true, passive: true });
    return () => {
      window.removeEventListener('scroll', onScroll, { capture: true });
      if (timer !== null) window.clearTimeout(timer);
      document.documentElement.removeAttribute('data-scrolling');
    };
  }, [scrollbars, systemAppearance]);

  // Disable default browser/WebView2 right-click context menu outside editable inputs (#12)
  useEffect(() => {
    if (typeof window === 'undefined') return;
    window.addEventListener('contextmenu', handleAppContextMenu);
    return () => window.removeEventListener('contextmenu', handleAppContextMenu);
  }, []);

  // Keyboard shortcuts (Ctrl+1..5, Ctrl+W, Esc, Alt+Left/Right) & mouse back/forward navigation (#5)
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const action = classifyKeyboardShortcut(event, {
        modalOpen: bridgeRef.current.updateModalOpen,
        modalApplying: bridgeRef.current.applyingUpdate,
        isEditableTarget: isEditableEventTarget(event.target),
      });
      if (!action) return;

      switch (action.kind) {
        case 'navigate_page':
          event.preventDefault();
          handleNavigatePage(action.page);
          break;
        case 'close_window':
          event.preventDefault();
          void closeMainWindow().catch(() => {});
          break;
        case 'minimize_window':
          event.preventDefault();
          void minimizeMainWindow().catch(() => {});
          break;
        case 'close_modal':
          event.preventDefault();
          bridgeRef.current.onCloseUpdateModal?.();
          break;
        case 'blur_editable':
          if (event.target instanceof HTMLElement) {
            event.target.blur();
          }
          break;
        case 'nav_back':
          event.preventDefault();
          handleNavBack();
          break;
        case 'nav_forward':
          event.preventDefault();
          handleNavForward();
          break;
        case 'ignore':
          event.preventDefault();
          break;
      }
    };

    const preventMouseNavDefault = (event: MouseEvent) => {
      if (classifyMouseNavButton(event.button) !== null) {
        event.preventDefault();
      }
    };

    const onMouseUp = (event: MouseEvent) => {
      const navDir = classifyMouseNavButton(event.button);
      if (!navDir) return;
      event.preventDefault();
      if (bridgeRef.current.updateModalOpen) return;
      if (navDir === 'nav_back') {
        handleNavBack();
      } else {
        handleNavForward();
      }
    };

    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('mousedown', preventMouseNavDefault);
    window.addEventListener('auxclick', preventMouseNavDefault);
    window.addEventListener('mouseup', onMouseUp);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('mousedown', preventMouseNavDefault);
      window.removeEventListener('auxclick', preventMouseNavDefault);
      window.removeEventListener('mouseup', onMouseUp);
    };
  }, [handleNavigatePage, handleNavBack, handleNavForward]);

  // Sync initial UI language and handle deep-link activation from `boottime://` Toast clicks
  useEffect(() => {
    void client.setPreferredLanguage(lang).catch(() => {});
    void client
      .getLaunchTarget()
      .then((target) => {
        if (!target) return;
        if (target.page === 'waterfall') {
          navigateTo({
            page: 'waterfall',
            waterfallMode: 'single',
            selectedBootId: target.boot_id ?? undefined,
          });
        } else if (target.page === 'settings') {
          navigateTo({ page: 'settings' });
        } else if (target.page === 'overview') {
          navigateTo({ page: 'overview' });
        }
      })
      .catch(() => {});
    // Only run once on initial mount.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [client]);

  const handleLangChange = useCallback(
    (next: Lang) => {
      setLang(next);
      persistLang(next);
      void client.setPreferredLanguage(next).catch(() => {});
    },
    [client],
  );

  const refreshSystemAppearance = useCallback(async () => {
    try {
      const next = await client.getSystemAppearance();
      if (next) setSystemAppearance(next);
    } catch {
      // ignore appearance probe failures
    }
  }, [client]);

  return {
    activePage,
    navigateTo,
    handleNavigatePage,
    highlightedItemId,
    highlightNonce,
    lang,
    handleLangChange,
    theme,
    setTheme,
    motion,
    setMotion,
    transparency,
    setTransparency,
    scrollbars,
    setScrollbars,
    accent,
    setAccent,
    systemAppearance,
    refreshSystemAppearance,
    toasts,
    pushToast,
    dismissToast,
    handleCopyText,
  };
}
