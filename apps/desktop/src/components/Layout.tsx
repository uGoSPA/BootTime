import React, { useEffect, useLayoutEffect, useRef, useState } from 'react';
import {
  Activity,
  BarChart3,
  Info,
  Layers,
  RefreshCw,
  Settings2,
} from 'lucide-react';
import logoUrl from '../assets/boottime.svg?inline';
import { APP_VERSION } from '../data/whatsNew';
import { t, type Lang } from '../i18n';
import { formatDateTime, formatRefreshTime } from '../utils/format';
import { handleIconPointerOver, type IconMotionKind } from '../utils/iconMotion';

const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

export type NavPage = 'overview' | 'waterfall' | 'startup' | 'settings' | 'about';

const PAGE_ORDER: readonly NavPage[] = ['overview', 'waterfall', 'startup', 'settings', 'about'];

interface LayoutProps {
  activePage: NavPage;
  onNavigate: (page: NavPage) => void;
  lang: Lang;
  isDemo: boolean;
  appVersion?: string;
  onRefresh?: () => void;
  refreshing?: boolean;
  refreshSpinning?: boolean;
  lastRefreshedAt?: string | null;
  updateAvailableDot?: boolean;
  children: React.ReactNode;
}

export function Layout({
  activePage,
  onNavigate,
  lang,
  isDemo,
  appVersion = APP_VERSION,
  onRefresh,
  refreshing,
  refreshSpinning,
  lastRefreshedAt = null,
  updateAvailableDot = false,
  children,
}: LayoutProps) {
  const isSpinning = Boolean(refreshSpinning ?? refreshing);
  const asideRef = useRef<HTMLElement>(null);
  const mainRef = useRef<HTMLElement>(null);
  const desktopNavRefs = useRef<Partial<Record<NavPage, HTMLButtonElement | null>>>({});
  const indicatorMeasuredOnceRef = useRef(false);
  const [navIndicator, setNavIndicator] = useState<{ top: number; moving: boolean } | null>(null);

  useEffect(() => {
    if (mainRef.current) {
      mainRef.current.scrollTop = 0;
    }
  }, [activePage]);

  // Track vertical navigation direction for subtle directional page entrance (#10)
  const [navTransition, setNavTransition] = useState<{ page: NavPage; dir: 'up' | 'down' }>({
    page: activePage,
    dir: 'up',
  });
  if (navTransition.page !== activePage) {
    const prevIdx = PAGE_ORDER.indexOf(navTransition.page);
    const nextIdx = PAGE_ORDER.indexOf(activePage);
    setNavTransition({
      page: activePage,
      dir: nextIdx < prevIdx ? 'down' : 'up',
    });
  }
  const pageDir = navTransition.dir;

  useIsoLayoutEffect(() => {
    const aside = asideRef.current;
    if (!aside) return;

    const measure = (moving: boolean) => {
      const btn = desktopNavRefs.current[activePage];
      if (!btn || btn.offsetHeight <= 0) return;
      const asideRect = aside.getBoundingClientRect();
      const btnRect = btn.getBoundingClientRect();
      if (asideRect.height <= 0 || btnRect.height <= 0) return;
      const top = Math.round(btnRect.top - asideRect.top + (btnRect.height - 16) / 2);
      setNavIndicator((prev) =>
        prev && prev.top === top ? prev : { top, moving },
      );
    };

    measure(indicatorMeasuredOnceRef.current);
    indicatorMeasuredOnceRef.current = true;

    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(() => measure(false));
    observer.observe(aside);
    return () => observer.disconnect();
  }, [activePage, lang, isDemo, Boolean(onRefresh)]);

  const mainNavItems: Array<{
    id: NavPage;
    label: string;
    shortcut: string;
    icon: React.ComponentType<{ className?: string; 'data-icon-motion'?: IconMotionKind }>;
    motion: IconMotionKind;
  }> = [
    { id: 'overview', label: t(lang, 'navOverview'), shortcut: 'Ctrl+1', icon: BarChart3, motion: 'pop' },
    { id: 'waterfall', label: t(lang, 'navWaterfall'), shortcut: 'Ctrl+2', icon: Activity, motion: 'pop' },
    { id: 'startup', label: t(lang, 'navStartup'), shortcut: 'Ctrl+3', icon: Layers, motion: 'pop' },
  ];

  const footerNavItems: Array<{
    id: NavPage;
    label: string;
    shortcut: string;
    icon: React.ComponentType<{ className?: string; 'data-icon-motion'?: IconMotionKind }>;
    motion: IconMotionKind;
  }> = [
    { id: 'settings', label: t(lang, 'navSettings'), shortcut: 'Ctrl+4', icon: Settings2, motion: 'settings' },
    { id: 'about', label: t(lang, 'navAbout'), shortcut: 'Ctrl+5', icon: Info, motion: 'pop' },
  ];

  const renderNavButton = (
    item: {
      id: NavPage;
      label: string;
      shortcut: string;
      icon: React.ComponentType<{ className?: string; 'data-icon-motion'?: IconMotionKind }>;
      motion: IconMotionKind;
    },
    options: { extraClassName?: string; trackDesktopRef?: boolean } = {},
  ) => {
    const { extraClassName = '', trackDesktopRef = false } = options;
    const Icon = item.icon;
    const active = activePage === item.id;
    return (
      <button
        key={item.id}
        ref={
          trackDesktopRef
            ? (el) => {
                desktopNavRefs.current[item.id] = el;
              }
            : undefined
        }
        type="button"
        title={`${item.label} (${item.shortcut})`}
        onClick={() => onNavigate(item.id)}
        aria-current={active ? 'page' : undefined}
        className={`win-nav-item flex w-full shrink-0 items-center gap-2.5 px-3 py-[7px] text-left text-[13px] md:w-full ${
          active ? 'win-nav-active font-medium' : 'font-normal'
        } ${extraClassName}`}
      >
        {active && (
          <span
            aria-hidden="true"
            className="win-nav-indicator-fallback hidden h-4 w-[3px] rounded-full bg-[var(--win-accent)] md:block md:absolute md:left-0.5 md:top-1/2 md:-translate-y-1/2"
          />
        )}
        <Icon
          data-icon-motion={item.motion}
          className={`h-4 w-4 shrink-0 ${
            active ? 'text-[var(--win-accent)]' : 'text-[var(--win-ink-2)]'
          }`}
        />
        <span className="truncate">{item.label}</span>
        {item.id === 'about' && updateAvailableDot && (
          <span
            aria-label={t(lang, 'updateBadgeAvailable')}
            className="ml-auto h-2 w-2 shrink-0 rounded-full bg-[var(--win-accent)]"
          />
        )}
      </button>
    );
  };

  const refreshSubtitle = isSpinning
    ? t(lang, 'refreshingNow')
    : lastRefreshedAt
      ? t(lang, 'lastRefreshedAt', { time: formatRefreshTime(lastRefreshedAt, lang) })
      : t(lang, 'lastRefreshedNever');

  const refreshTooltip = lastRefreshedAt
    ? t(lang, 'lastRefreshedTooltip', { time: formatDateTime(lastRefreshedAt, lang) })
    : t(lang, 'refresh');

  return (
    <div
      onPointerOver={handleIconPointerOver}
      className="win-mica-shell flex h-screen flex-col overflow-hidden bg-[var(--win-mica)] text-[var(--win-ink)] md:flex-row"
    >
      {/* Windows 11 NavigationView Rail */}
      <aside
        ref={asideRef}
        data-nav-ready={navIndicator ? 'true' : undefined}
        className="win-mica-sidebar relative flex w-full shrink-0 flex-col bg-[var(--win-mica)] md:h-full md:w-[228px] md:overflow-y-auto"
      >
        {/* Gliding Argus/WinUI 3 active page indicator across primary & footer nav items */}
        {navIndicator && (
          <span
            aria-hidden="true"
            className={`win-nav-indicator hidden md:block ${navIndicator.moving ? 'is-moving' : ''}`}
            style={{ transform: `translateY(${navIndicator.top}px)` }}
          />
        )}

        <div className="flex items-center justify-between px-4 pt-4 pb-3 md:block">
          <div className="flex items-center gap-2.5">
            <img
              src={logoUrl}
              alt="BootTime"
              className="h-7 w-7 shrink-0 select-none"
            />
            <div className="min-w-0">
              <div className="flex items-center gap-1.5">
                <span className="text-[13.5px] font-semibold tracking-tight text-[var(--win-ink)]">
                  {t(lang, 'appTitle')}
                </span>
                <span className="shrink-0 rounded-[4px] border border-[var(--win-stroke)] bg-[var(--win-control)] px-1.5 py-0.5 font-mono text-[10px] leading-none font-medium tabular-nums text-[var(--win-ink-2)]">
                  v{appVersion}
                </span>
              </div>
              <p className="hidden truncate text-[11px] text-[var(--win-ink-2)] md:block">
                {t(lang, 'appSubtitle')}
              </p>
            </div>
          </div>

          {isDemo && (
            <span
              title={t(lang, 'demoModeHint')}
              className="inline-flex items-center gap-1.5 rounded-[4px] border border-[var(--win-warning-stroke)] bg-[var(--win-warning-bg)] px-2 py-0.5 text-[11px] font-medium text-[var(--win-warning)] md:mt-3"
            >
              <span className="h-1.5 w-1.5 rounded-full bg-[var(--win-warning)]" />
              {t(lang, 'demoMode')}
            </span>
          )}
        </div>

        {/* Primary Navigation */}
        <nav className="flex gap-1 overflow-x-auto px-2.5 pb-2.5 md:flex-1 md:flex-col md:overflow-visible md:pb-0">
          {mainNavItems.map((item) =>
            renderNavButton(item, { extraClassName: 'w-auto', trackDesktopRef: true }),
          )}
          {/* On narrow screens (< md), expose Settings and About in the horizontal nav */}
          {footerNavItems.map((item) =>
            renderNavButton(item, { extraClassName: 'w-auto md:hidden' }),
          )}
        </nav>

        {/* Bottom-left Sidebar Footer: Refresh, Settings, and About ONLY */}
        <div className="hidden space-y-1 border-t border-[var(--win-stroke)] px-2.5 py-2.5 md:block">
          {onRefresh && (
            <button
              type="button"
              onClick={onRefresh}
              disabled={refreshing}
              title={refreshTooltip}
              className="win-nav-item flex w-full items-center gap-2.5 px-3 py-[7px] text-left text-[13px] font-normal disabled:opacity-70"
            >
              <RefreshCw
                data-icon-motion="refresh"
                className={`h-4 w-4 shrink-0 ${
                  isSpinning
                    ? 'animate-spin text-[var(--win-accent)]'
                    : 'text-[var(--win-ink-2)]'
                }`}
              />
              <span className="min-w-0 flex-1">
                <span className="block truncate leading-tight">{t(lang, 'refresh')}</span>
                <span className="mt-0.5 block truncate text-[9.5px] leading-tight tabular-nums text-[var(--win-ink-3)] opacity-85">
                  {refreshSubtitle}
                </span>
              </span>
            </button>
          )}
          {footerNavItems.map((item) =>
            renderNavButton(item, { trackDesktopRef: true }),
          )}
        </div>
      </aside>

      {/* Windows 11 Layered Page Surface */}
      <main
        ref={mainRef}
        data-scroll-container="main"
        className="win-mica-main min-h-0 min-w-0 flex-1 overflow-y-auto overscroll-y-contain border-t border-[var(--win-stroke)] bg-[var(--win-surface)] px-5 py-6 sm:px-7 lg:px-8 md:mt-2 md:rounded-tl-lg md:border-l"
      >
        <div
          key={activePage}
          className={`${
            pageDir === 'down' ? 'win-motion-page-down' : 'win-motion-page'
          } mx-auto max-w-[1160px] space-y-5`}
        >
          {children}
        </div>
      </main>
    </div>
  );
}
