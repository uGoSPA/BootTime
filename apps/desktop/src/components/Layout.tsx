import React from 'react';
import {
  Activity,
  BarChart3,
  Layers,
  Monitor,
  Moon,
  RefreshCw,
  Settings2,
  Sun,
} from 'lucide-react';
import { t, type Lang } from '../i18n';
import type { ThemePreference } from '../utils/theme';

export type NavPage = 'overview' | 'waterfall' | 'startup' | 'settings';

interface LayoutProps {
  activePage: NavPage;
  onNavigate: (page: NavPage) => void;
  lang: Lang;
  onLangChange: (lang: Lang) => void;
  theme: ThemePreference;
  onThemeChange: (theme: ThemePreference) => void;
  isDemo: boolean;
  onRefresh?: () => void;
  refreshing?: boolean;
  children: React.ReactNode;
}

export function Layout({
  activePage,
  onNavigate,
  lang,
  onLangChange,
  theme,
  onThemeChange,
  isDemo,
  onRefresh,
  refreshing,
  children,
}: LayoutProps) {
  const navItems: Array<{
    id: NavPage;
    label: string;
    shortcut: string;
    icon: React.ComponentType<{ className?: string }>;
  }> = [
    { id: 'overview', label: t(lang, 'navOverview'), shortcut: 'Ctrl+1', icon: BarChart3 },
    { id: 'waterfall', label: t(lang, 'navWaterfall'), shortcut: 'Ctrl+2', icon: Activity },
    { id: 'startup', label: t(lang, 'navStartup'), shortcut: 'Ctrl+3', icon: Layers },
    { id: 'settings', label: t(lang, 'navSettings'), shortcut: 'Ctrl+4', icon: Settings2 },
  ];

  const themeOptions: Array<{
    value: ThemePreference;
    icon: React.ComponentType<{ className?: string }>;
    label: string;
  }> = [
    { value: 'system', icon: Monitor, label: t(lang, 'themeSystem') },
    { value: 'light', icon: Sun, label: t(lang, 'themeLight') },
    { value: 'dark', icon: Moon, label: t(lang, 'themeDark') },
  ];

  return (
    <div className="flex min-h-screen flex-col bg-[var(--win-mica)] text-[var(--win-ink)] md:flex-row">
      {/* Windows 11 NavigationView Rail */}
      <aside className="flex w-full shrink-0 flex-col bg-[var(--win-mica)] md:sticky md:top-0 md:h-screen md:w-[228px]">
        <div className="flex items-center justify-between px-4 pt-4 pb-3 md:block">
          <div className="flex items-center gap-2.5">
            <img
              src="/boottime.svg"
              alt="BootTime"
              className="h-7 w-7 shrink-0 select-none"
            />
            <div className="min-w-0">
              <div className="flex items-center gap-1.5">
                <span className="text-[13.5px] font-semibold tracking-tight text-[var(--win-ink)]">
                  {t(lang, 'appTitle')}
                </span>
                <span className="rounded-[4px] border border-[var(--win-stroke)] bg-[var(--win-control)] px-1.5 py-0.5 text-[10px] leading-none font-medium text-[var(--win-ink-2)]">
                  v3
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

        <nav className="flex gap-1 overflow-x-auto px-2.5 pb-2.5 md:flex-1 md:flex-col md:overflow-visible md:pb-0">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = activePage === item.id;
            return (
              <button
                key={item.id}
                type="button"
                title={`${item.label} (${item.shortcut})`}
                onClick={() => onNavigate(item.id)}
                aria-current={active ? 'page' : undefined}
                className={`win-nav-item flex shrink-0 items-center gap-2.5 px-3 py-[7px] text-left text-[13px] ${
                  active ? 'win-nav-active font-medium' : 'font-normal'
                }`}
              >
                {/* Signature Windows 11 3px active vertical pill indicator */}
                {active && (
                  <span
                    aria-hidden="true"
                    className="hidden h-4 w-[3px] rounded-full bg-[var(--win-accent)] md:block md:absolute md:left-0.5 md:top-1/2 md:-translate-y-1/2"
                  />
                )}
                <Icon
                  className={`h-4 w-4 shrink-0 ${
                    active ? 'text-[var(--win-accent)]' : 'text-[var(--win-ink-2)]'
                  }`}
                />
                <span className="truncate">{item.label}</span>
              </button>
            );
          })}
        </nav>

        <div className="hidden space-y-2 border-t border-[var(--win-stroke)] p-2.5 md:block">
          <div className="flex items-center justify-between gap-2">
            <div className="win-segmented inline-flex">
              {themeOptions.map((opt) => {
                const Icon = opt.icon;
                const selected = theme === opt.value;
                return (
                  <button
                    key={opt.value}
                    type="button"
                    onClick={() => onThemeChange(opt.value)}
                    title={opt.label}
                    aria-label={opt.label}
                    className={`rounded-[4px] p-1.5 transition ${
                      selected
                        ? 'win-segmented-active'
                        : 'text-[var(--win-ink-2)] hover:text-[var(--win-ink)]'
                    }`}
                  >
                    <Icon className="h-3.5 w-3.5" />
                  </button>
                );
              })}
            </div>

            <button
              type="button"
              onClick={() => onLangChange(lang === 'zh-CN' ? 'en-US' : 'zh-CN')}
              className="win-control px-2.5 py-1 text-[12px] font-medium"
            >
              {lang === 'zh-CN' ? 'EN' : '中文'}
            </button>
          </div>

          {onRefresh && (
            <button
              type="button"
              onClick={onRefresh}
              disabled={refreshing}
              className="win-control flex w-full items-center justify-center gap-1.5 px-3 py-1.5 text-[12px] font-medium disabled:opacity-60"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${refreshing ? 'animate-spin' : ''}`} />
              {t(lang, 'refresh')}
            </button>
          )}
        </div>
      </aside>

      {/* Windows 11 Layered Page Surface */}
      <main className="min-w-0 flex-1 border-t border-[var(--win-stroke)] bg-[var(--win-surface)] px-5 py-6 sm:px-7 lg:px-8 md:mt-2 md:rounded-tl-lg md:border-l">
        <div className="mx-auto max-w-[1160px] space-y-5">{children}</div>
      </main>
    </div>
  );
}
